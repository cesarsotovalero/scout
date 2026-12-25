//! The universe: Norwegian limited companies from Enhetsregisteret, with what they say they do.
//! Their accounts are read by nordfilings into the same database.

use anyhow::Result;
use nordfilings::http::Http;
use nordfilings::norway::{BASE_URL, Unit};
use rusqlite::{Connection, params};
use serde::Deserialize;

/// The register serves at most 10,000 companies per search, so the universe is read in slices by size.
/// Each slice must stay below that. The last one is open.
const SLICES: [u32; 9] = [5, 7, 10, 15, 20, 30, 50, 100, 250];
const PAGE: usize = 500;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS profile (
    company_id TEXT PRIMARY KEY,      -- country and organisation number, as in nordfilings
    name TEXT NOT NULL,
    industry TEXT NOT NULL,           -- SN 2025 or SNI 2025 code, such as 62.100
    industry_name TEXT NOT NULL,
    activity TEXT NOT NULL,           -- what the company says it does, usually in its own language
    municipality TEXT,
    county TEXT,                      -- number in Norway, letters in Sweden
    website TEXT,
    employees INTEGER,                -- today, not on a past day
    founded TEXT
);
CREATE TABLE IF NOT EXISTS vector (
    company_id TEXT PRIMARY KEY REFERENCES profile(company_id),
    text_hash TEXT NOT NULL,
    model TEXT NOT NULL,
    vector BLOB NOT NULL              -- 32-bit floats, little endian, length 1
);
";

pub fn create_tables(db: &Connection) -> Result<()> {
    Ok(db.execute_batch(SCHEMA)?)
}

#[derive(Debug, Deserialize)]
struct Entry {
    #[serde(flatten)]
    unit: Unit,
    #[serde(rename = "naeringskode1")]
    industry: Option<Code>,
    #[serde(rename = "aktivitet", default)]
    activity: Vec<String>,
    #[serde(rename = "vedtektsfestetFormaal", default)]
    purpose: Vec<String>,
    #[serde(rename = "forretningsadresse")]
    address: Option<Address>,
    #[serde(rename = "hjemmeside")]
    website: Option<String>,
    #[serde(rename = "antallAnsatte")]
    employees: Option<u32>,
    #[serde(rename = "stiftelsesdato")]
    founded: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Code {
    #[serde(rename = "kode")]
    code: String,
    #[serde(rename = "beskrivelse")]
    name: String,
}

#[derive(Debug, Deserialize)]
struct Address {
    #[serde(rename = "kommune")]
    municipality: Option<String>,
    #[serde(rename = "kommunenummer")]
    number: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    #[serde(rename = "_embedded")]
    embedded: Option<Embedded>,
    page: PageInfo,
}

#[derive(Deserialize)]
struct Embedded {
    #[serde(rename = "enheter")]
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    total_pages: usize,
    total_elements: usize,
}

/// Reads every limited company with at least `min_employees` and stores its profile.
pub async fn sync(http: &Http, db: &mut Connection, min_employees: u32) -> Result<Vec<Unit>> {
    let mut bounds: Vec<u32> = SLICES.into_iter().filter(|&n| n > min_employees).collect();
    bounds.insert(0, min_employees);
    let mut units = Vec::new();
    for (i, from) in bounds.iter().enumerate() {
        let to = bounds
            .get(i + 1)
            .map_or(String::new(), |next| format!("&tilAntallAnsatte={}", next - 1));
        for number in 0.. {
            let url = format!(
                "{BASE_URL}/enhetsregisteret/api/enheter?organisasjonsform=AS,ASA&konkurs=false\
                 &fraAntallAnsatte={from}{to}&size={PAGE}&page={number}"
            );
            let page: Page = serde_json::from_slice(&http.download(&url).await?)?;
            anyhow::ensure!(
                page.page.total_elements <= 10_000,
                "{} companies have {from} employees or a few more, and the register serves only 10,000",
                page.page.total_elements
            );
            let entries = page.embedded.map(|e| e.entries).unwrap_or_default();
            save(db, &entries)?;
            units.extend(entries.into_iter().map(|e| e.unit));
            if number + 1 >= page.page.total_pages {
                break;
            }
        }
        tracing::info!(
            companies = units.len(),
            "read companies with {from} employees or more"
        );
    }
    Ok(units)
}

fn save(db: &mut Connection, entries: &[Entry]) -> Result<()> {
    let tx = db.transaction()?;
    {
        let mut insert =
            tx.prepare("INSERT OR REPLACE INTO profile VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)")?;
        for e in entries {
            let Some(industry) = &e.industry else { continue };
            let address = e.address.as_ref();
            insert.execute(params![
                format!("NO-{}", e.unit.number),
                e.unit.name,
                industry.code,
                industry.name,
                activity(e),
                address.and_then(|a| a.municipality.as_deref()),
                address.and_then(|a| a.number.as_deref()).and_then(|n| n.get(..2)),
                e.website,
                e.employees,
                e.founded,
            ])?;
        }
    }
    Ok(tx.commit()?)
}

/// The register breaks both texts into short lines. Many companies give the same text twice.
fn activity(entry: &Entry) -> String {
    let activity = entry.activity.join(" ");
    let purpose = entry.purpose.join(" ");
    if purpose.is_empty() || activity.contains(&purpose) {
        activity
    } else if purpose.contains(&activity) {
        purpose
    } else {
        format!("{activity} {purpose}")
    }
}
