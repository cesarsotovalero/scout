//! Every company with its accounts, held in memory. The only way to the accounts is through a day:
//! `Company::known` returns what had been filed by then, so the ranking and its backtest can't look ahead.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use jiff::civil::Date;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::sector::Sector;

#[derive(Debug, Clone, Serialize)]
pub struct Company {
    pub id: String,
    pub name: String,
    pub industry: String,
    pub industry_name: String,
    pub sector: Sector,
    pub activity: String,
    pub municipality: Option<String>,
    /// Country and county, as in `NO-46` and `SE-O`.
    pub county: Option<String>,
    pub website: Option<String>,
    /// Today's number, so it is shown but never used to rank.
    pub employees: Option<u32>,
    pub founded: Option<Date>,
    /// Oldest first.
    #[serde(skip)]
    years: Vec<Year>,
}

/// The accounts of one year. Amounts are in whole units of the currency.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Year {
    pub start: Option<Date>,
    pub end: Date,
    pub known_on: Date,
    pub currency: String,
    /// Consolidated accounts of a group, not of a single company.
    pub group: bool,
    /// Total operating income. Some companies book their sales as other income, so sales alone would mislead.
    pub revenue: Option<f64>,
    pub operating_profit: Option<f64>,
    pub net_profit: Option<f64>,
    pub total_assets: Option<f64>,
    pub noncurrent_assets: Option<f64>,
    pub current_liabilities: Option<f64>,
    pub cash: Option<f64>,
    pub equity: Option<f64>,
    /// Accounting identities that do not hold, from nordfilings.
    pub failed_checks: u32,
    pub report_url: Option<String>,
}

impl Year {
    /// A year of 350 to 380 days. New companies and changes of the year end give longer and shorter ones.
    pub fn is_full(&self) -> bool {
        self.start
            .is_some_and(|s| (350..=380).contains(&(days_between(s, self.end) + 1)))
    }
}

pub fn days_between(from: Date, to: Date) -> i32 {
    (to - from).get_days()
}

impl Company {
    /// `NO` or `SE`.
    pub fn country(&self) -> &str {
        &self.id[..2]
    }

    /// The accounts that had been filed by this day, newest first.
    pub fn known(&self, as_of: Date) -> Vec<&Year> {
        let mut years: Vec<&Year> = self.years.iter().filter(|y| y.known_on <= as_of).collect();
        years.reverse();
        // A corrected filing replaces the first one from the day it was known.
        years.dedup_by_key(|y| y.end);
        years
    }

    #[cfg(test)]
    pub fn example(id: &str, industry: &str, years: Vec<Year>) -> Self {
        Self {
            id: id.into(),
            name: format!("Company {id}"),
            industry: industry.into(),
            industry_name: String::new(),
            sector: Sector::of(industry),
            activity: String::new(),
            municipality: None,
            county: None,
            website: None,
            employees: None,
            founded: Some(Date::constant(2010, 1, 1)),
            years,
        }
    }
}

pub fn load(database: &Path) -> Result<Vec<Company>> {
    let db = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("cannot open {}", database.display()))?;
    let mut years = load_years(&db)?;
    let mut query = db.prepare(
        "SELECT company_id, name, industry, industry_name, activity, municipality, county, website,
                employees, founded
         FROM profile ORDER BY company_id",
    )?;
    let companies = query.query_map([], |r| {
        let id: String = r.get(0)?;
        let country = id[..2].to_owned();
        let industry: String = r.get(2)?;
        Ok(Company {
            years: years.remove(&id).unwrap_or_default(),
            id,
            name: r.get(1)?,
            sector: Sector::of(&industry),
            industry,
            industry_name: r.get(3)?,
            activity: r.get(4)?,
            municipality: r.get(5)?,
            county: r.get::<_, Option<String>>(6)?.map(|c| format!("{country}-{c}")),
            website: r.get(7)?,
            employees: r.get(8)?,
            founded: r.get(9)?,
        })
    })?;
    Ok(companies.collect::<Result<_, _>>()?)
}

/// A Swedish report also has numbers of the years before. They count from the day of the report, and only
/// until the report of the year itself is there.
fn load_years(db: &Connection) -> Result<HashMap<String, Vec<Year>>> {
    let mut query = db.prepare(
        "SELECT f.company_id, MAX(v.period_start), v.period_end, f.known_on, f.currency, f.scope = 'group',
                MAX(v.amount) FILTER (WHERE v.item = 'operating_income'),
                MAX(v.amount) FILTER (WHERE v.item = 'operating_profit'),
                MAX(v.amount) FILTER (WHERE v.item = 'net_profit'),
                MAX(v.amount) FILTER (WHERE v.item = 'total_assets'),
                MAX(v.amount) FILTER (WHERE v.item = 'noncurrent_assets'),
                MAX(v.amount) FILTER (WHERE v.item = 'current_liabilities'),
                MAX(v.amount) FILTER (WHERE v.item = 'cash'),
                MAX(v.amount) FILTER (WHERE v.item = 'total_equity'),
                (SELECT COUNT(*) FROM check_result c
                 WHERE c.filing_id = f.id AND c.period_end = v.period_end AND NOT c.passed),
                f.report_url
         FROM filing f JOIN value v ON v.filing_id = f.id
         WHERE f.currency IS NOT NULL
         GROUP BY f.id, v.period_end
         ORDER BY v.period_end, v.period_end = f.period_end, f.known_on, f.id",
    )?;
    let mut rows = query.query([])?;
    let mut years: HashMap<String, Vec<Year>> = HashMap::new();
    while let Some(r) = rows.next()? {
        // nordfilings keeps exact decimal text. Ranking needs ratios, so floats are enough here.
        let amount = |column: usize| -> Result<Option<f64>> {
            Ok(r.get::<_, Option<String>>(column)?
                .map(|text| text.parse())
                .transpose()?)
        };
        years.entry(r.get(0)?).or_default().push(Year {
            start: r.get(1)?,
            end: r.get(2)?,
            known_on: r.get(3)?,
            currency: r.get(4)?,
            group: r.get(5)?,
            revenue: amount(6)?,
            operating_profit: amount(7)?,
            net_profit: amount(8)?,
            total_assets: amount(9)?,
            noncurrent_assets: amount(10)?,
            current_liabilities: amount(11)?,
            cash: amount(12)?,
            equity: amount(13)?,
            failed_checks: r.get(14)?,
            report_url: r.get(15)?,
        });
    }
    Ok(years)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn year(end: &str, known_on: &str, revenue: f64) -> Year {
        Year {
            end: end.parse().unwrap(),
            known_on: known_on.parse().unwrap(),
            revenue: Some(revenue),
            ..Year::default()
        }
    }

    #[test]
    fn accounts_appear_only_from_the_day_they_were_known() {
        let company = Company::example(
            "NO-1",
            "62.100",
            vec![
                year("2023-12-31", "2024-12-31", 1.0),
                year("2023-12-31", "2025-12-31", 2.0),
                year("2024-12-31", "2025-12-31", 3.0),
            ],
        );
        let revenue = |day: &str| -> Vec<f64> {
            company
                .known(day.parse().unwrap())
                .iter()
                .filter_map(|y| y.revenue)
                .collect()
        };
        assert!(revenue("2024-12-30").is_empty());
        assert_eq!(revenue("2024-12-31"), [1.0]);
        assert_eq!(
            revenue("2025-12-31"),
            [3.0, 2.0],
            "newest first, and the correction wins"
        );
    }
}
