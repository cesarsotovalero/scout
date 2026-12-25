//! Swedish limited companies, from the open files of Bolagsverket and Statistics Sweden.
//! Their site turns programs away, so a person downloads the files into one folder and Scout reads them there:
//! the two registers and as many weekly files of annual reports as wanted.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use nordfilings::mapping::Mapping;
use nordfilings::normalise::normalise;
use nordfilings::store::Store;
use nordfilings::sweden::Archive;
use rusqlite::{Connection, params};
use serde::Serialize;
use zip::ZipArchive;

use crate::sector::Sector;

/// Names, purposes, addresses and dates of all companies. From Bolagsverket.
const COMPANIES: &str = "bolagsverket_bulkfil.zip";
/// Their industries. From Statistics Sweden.
const INDUSTRIES: &str = "scb_bulkfil.zip";

const EMPLOYEES: &str = "se-gen-base:MedelantaletAnstallda";

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    /// Annual reports of limited companies in the weekly files.
    pub reports: usize,
    /// Reports with enough employees.
    pub kept: usize,
    /// The largest number of employees in any report.
    pub most_employees: u32,
    /// Companies with accounts, an industry and a purpose. The others can't be ranked.
    pub companies: usize,
    pub failed: Vec<String>,
}

pub fn sync(folder: &Path, min_employees: u32, store: &mut Store, db: &mut Connection) -> Result<Summary> {
    let mut summary = Summary::default();
    for name in [COMPANIES, INDUSTRIES] {
        ensure!(
            folder.join(name).exists(),
            "{name} is missing in {}",
            folder.display()
        );
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<_>>()?;
    files.retain(|f| {
        f.extension().is_some_and(|e| e == "zip") && !f.ends_with(COMPANIES) && !f.ends_with(INDUSTRIES)
    });
    files.sort();
    for file in &files {
        read_reports(file, min_employees, store, &mut summary)?;
        tracing::info!(
            reports = summary.reports,
            kept = summary.kept,
            "read {}",
            file.display()
        );
    }
    summary.companies = save_profiles(folder, db)?;
    Ok(summary)
}

/// Stores the accounts of the companies that are large enough. The text of a report names people,
/// so only its numbers are kept.
fn read_reports(file: &Path, min_employees: u32, store: &mut Store, summary: &mut Summary) -> Result<()> {
    let mapping = Mapping::bundled();
    let mut archive = Archive::open(File::open(file)?).with_context(|| file.display().to_string())?;
    for index in 0..archive.len() {
        let (name, package) = archive.package(index)?;
        let report = match package {
            Ok(Some(report)) => report,
            Ok(None) => continue,
            Err(error) => {
                tracing::warn!(package = name, "{error:#}");
                summary.failed.push(name);
                continue;
            }
        };
        summary.reports += 1;
        let employees = report
            .facts
            .iter()
            .filter(|f| f.concept == EMPLOYEES && f.end == report.listing.period_end)
            .filter_map(|f| f.value.to_string().parse::<f64>().ok())
            .fold(0.0, f64::max) as u32;
        summary.most_employees = summary.most_employees.max(employees);
        if employees < min_employees {
            continue;
        }
        summary.kept += 1;
        if store.register(&report.listing)?.is_none() {
            let derived = normalise(&report.facts, &mapping);
            store.save(&report.listing.id, "", &report.facts, &derived, &mapping.version)?;
        }
    }
    Ok(())
}

/// Writes a profile for every company with accounts, and forgets those that are gone or bankrupt.
fn save_profiles(folder: &Path, db: &mut Connection) -> Result<usize> {
    // The newest report comes last and wins.
    let mut employees: HashMap<String, Option<u32>> = db
        .prepare(
            "SELECT f.company_id, CAST(x.value AS INTEGER)
             FROM filing f LEFT JOIN fact x
                  ON x.filing_id = f.id AND x.concept = ?1 AND x.period_end = f.period_end
             WHERE f.company_id LIKE 'SE-%' ORDER BY f.period_end",
        )?
        .query_map([EMPLOYEES], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;

    let mut industries = HashMap::new();
    read_table(
        &folder.join(INDUSTRIES),
        b'\t',
        ["PeOrgNr", "Ng1"],
        |[number, industry]| {
            // The number starts with 16 for companies, and with a year of birth for people.
            if let Some(id) = number.strip_prefix("16").and_then(company_id)
                && employees.contains_key(&id)
                && let Some((division, rest)) = industry.split_at_checked(2)
            {
                industries.insert(id, format!("{division}.{rest}"));
            }
            Ok(())
        },
    )?;

    let tx = db.transaction()?;
    let mut saved = 0;
    {
        let mut insert =
            tx.prepare("INSERT OR REPLACE INTO profile VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)")?;
        let columns = [
            "organisationsidentitet",
            "organisationsnamn",
            "avregistreringsdatum",
            "pagandeAvvecklingsEllerOmstruktureringsforfarande",
            "registreringsdatum",
            "verksamhetsbeskrivning",
            "postadress",
        ];
        read_table(&folder.join(COMPANIES), b';', columns, |row| {
            let [number, names, left, proceedings, founded, purpose, address] = row;
            // $ separates the parts of a value, and | the entries of a list.
            let first = |text: &str| text.split(['$', '|']).next().unwrap_or_default().to_owned();
            // A company can be there more than once. The first row counts.
            let known = company_id(&first(number)).and_then(|id| employees.remove_entry(&id));
            let Some((id, employees)) = known else {
                return Ok(());
            };
            let is_ending = !left.is_empty() || ["KK-", "LI-"].iter().any(|code| proceedings.contains(code));
            let Some(industry) = industries.get(&id).filter(|_| !is_ending) else {
                tx.execute("DELETE FROM vector WHERE company_id = ?1", [&id])?;
                tx.execute("DELETE FROM profile WHERE company_id = ?1", [&id])?;
                return Ok(());
            };
            // Street, care of, town, postal code, country.
            let address: Vec<&str> = address.split('$').collect();
            insert.execute(params![
                id,
                first(names),
                industry,
                // The files have no names for the codes.
                Sector::of(industry).label(),
                purpose.split_whitespace().collect::<Vec<_>>().join(" "),
                address.get(2).filter(|town| !town.is_empty()),
                address.get(3).and_then(|code| county(code)),
                None::<String>,
                employees,
                Some(founded).filter(|f| !f.is_empty()),
            ])?;
            saved += 1;
            Ok(())
        })?;
    }
    tx.commit()?;
    Ok(saved)
}

/// The id of a limited company in nordfilings, `SE-556000-0000`. Their numbers start with 5.
fn company_id(number: &str) -> Option<String> {
    let is_company =
        number.len() == 10 && number.starts_with('5') && number.bytes().all(|b| b.is_ascii_digit());
    is_company.then(|| format!("SE-{}-{}", &number[..6], &number[6..]))
}

/// The letters of the county, from the postal code. A few codes cross a border, so this is right for nearly all.
fn county(postal_code: &str) -> Option<&'static str> {
    let area: u32 = postal_code.get(..3)?.parse().ok()?;
    Some(match area {
        285 | 287 => "G",
        293 | 294 => "K",
        361 | 572 | 577 | 579 | 593 | 594 | 598 => "H",
        432 | 434 | 439 => "N",
        611 | 613 | 619 => "D",
        662 | 666 | 668 => "O",
        814 | 815 | 819 => "C",
        841 => "Y",
        933 | 938 => "BD",
        100..200 | 760..770 => "AB",
        200..300 => "M",
        300..320 => "N",
        330..340 | 550..580 => "F",
        340..370 => "G",
        370..380 => "K",
        380..400 => "H",
        400..550 => "O",
        580..620 => "E",
        620..630 => "I",
        630..650 => "D",
        650..690 => "S",
        690..720 => "T",
        720..740 => "U",
        740..760 => "C",
        770..800 => "W",
        800..830 => "X",
        830..850 => "Z",
        850..900 => "Y",
        900..940 => "AC",
        940..990 => "BD",
        _ => return None,
    })
}

/// Reads some columns of a large text file in a zip file, row by row.
fn read_table<const N: usize>(
    path: &Path,
    delimiter: u8,
    names: [&str; N],
    mut each: impl FnMut([&str; N]) -> Result<()>,
) -> Result<()> {
    let mut archive = ZipArchive::new(File::open(path)?).with_context(|| path.display().to_string())?;
    let mut rows = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .quoting(delimiter == b';')
        .double_quote(false)
        .escape(Some(b'\\'))
        .flexible(true)
        .from_reader(archive.by_index(0)?);
    let header = rows.byte_headers()?.clone();
    let mut columns = [0; N];
    for (column, name) in columns.iter_mut().zip(names) {
        *column = header
            .iter()
            .position(|h| h == name.as_bytes())
            .with_context(|| format!("{} has no column {name}", path.display()))?;
    }
    let mut row = csv::ByteRecord::new();
    while rows.read_byte_record(&mut row)? {
        let cells = columns.map(|c| String::from_utf8_lossy(row.get(c).unwrap_or_default()));
        each(cells.each_ref().map(|c| c.as_ref()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use nordfilings::store::Listing;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn zipped(path: &Path, text: &str) {
        let mut file = zip::ZipWriter::new(File::create(path).unwrap());
        file.start_file("table.txt", SimpleFileOptions::default())
            .unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.finish().unwrap();
    }

    #[test]
    fn profiles_only_companies_that_have_accounts_and_go_on() {
        let folder = tempfile::tempdir().unwrap();
        zipped(
            &folder.path().join(INDUSTRIES),
            "Namn\tNg1\tPeOrgNr\t\nRör\t43221\t165560000001\t\nSlut\t43221\t165560000002\t\n\
             Utan\t62100\t165560000003\t\n",
        );
        let row = |number: &str, proceedings: &str| {
            format!(
                "\"{number}$ORGNR-IDORG\";\"Rör \\\"&\\\" Värme AB$FORETAGSNAMN-ORGNAM$2001-01-01\";\"\";\"{proceedings}\";\
                 \"2001-01-01\";\"Bolaget ska\ninstallera rör.\";\"Gatan 1$$VARBERG$43244$SE-LAND\"\n"
            )
        };
        let header = "organisationsidentitet;organisationsnamn;avregistreringsdatum;\
                      pagandeAvvecklingsEllerOmstruktureringsforfarande;registreringsdatum;verksamhetsbeskrivning;\
                      postadress\n";
        let companies = [
            row("5560000001", ""),
            row("5560000002", "|KK-AVOMFO$2026-01-01"),
            row("5560000003", ""),
        ];
        zipped(
            &folder.path().join(COMPANIES),
            &format!("{header}{}", companies.concat()),
        );

        let database = folder.path().join("test.sqlite");
        let store = Store::open(&database).unwrap();
        let mut db = Connection::open(&database).unwrap();
        crate::register::create_tables(&db).unwrap();
        for number in ["SE-556000-0001", "SE-556000-0002"] {
            let end = "2025-12-31".parse().unwrap();
            let listing = Listing {
                id: number.into(),
                company_id: number.into(),
                company: "Rör".into(),
                country: "SE".into(),
                source: "Bolagsverket",
                scope: "company",
                period_end: end,
                known_on: end,
                known_basis: "indexed",
                json_url: None,
                viewer_url: None,
                report_url: None,
                package_url: None,
            };
            store.register(&listing).unwrap();
        }
        assert_eq!(save_profiles(folder.path(), &mut db).unwrap(), 1);
        let companies = crate::universe::load(&database).unwrap();
        let [company] = companies.as_slice() else {
            panic!("one company has accounts and is not bankrupt");
        };
        assert_eq!(company.id, "SE-556000-0001");
        assert_eq!(company.name, "Rör \"&\" Värme AB");
        assert_eq!(company.activity, "Bolaget ska installera rör.");
        assert_eq!(company.sector, Sector::BuildingServices);
        assert_eq!(company.county.as_deref(), Some("SE-N"), "Varberg is in Halland");
    }
}
