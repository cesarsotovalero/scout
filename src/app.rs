//! Everything the interface and the command line ask for, over one loaded universe.

use std::collections::HashMap;
use std::path::Path;

use anyhow::Result;
use jiff::ZonedDateTime;
use jiff::civil::Date;
use rusqlite::Connection;
use serde::Serialize;

use crate::backtest::{self, Deal, Report};
use crate::rank::{MEASURES, Reason, Scorecard, Snapshot, snapshot};
use crate::screen::Screen;
use crate::sector::Sector;
use crate::universe::{self, Company, Year};
use crate::vectors::{self, similarity};

/// A company does what the thesis describes if it is at least this close, compared with the closest of all
/// companies in both countries. `tests/businesses.rs` measures what this finds.
pub const CLOSE: f32 = 0.85;
/// Longest list sent to the interface.
const LONGEST: usize = 200;
/// Companies shown as similar, and results of a search by name.
const SIMILAR: usize = 20;
/// An add-on has at most this share of the revenue of the platform company.
const ADD_ON_SHARE: f64 = 1.0 / 3.0;

pub struct App {
    pub as_of: Date,
    companies: Vec<Company>,
    /// Companies that can be ranked today, best score first.
    ranked: Vec<Ranked>,
    /// Position in `ranked` by company id.
    places: HashMap<String, usize>,
    /// The latest known sale of a company.
    deals: HashMap<String, Deal>,
    card: Scorecard,
    pub report: Report,
}

struct Ranked {
    /// Position in `companies`.
    company: usize,
    rank: usize,
    snapshot: Snapshot,
    vector: Option<Vec<f32>>,
}

#[derive(Debug, Serialize)]
pub struct Row<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub industry_name: &'a str,
    pub sector: Sector,
    pub municipality: Option<&'a str>,
    pub employees: Option<u32>,
    pub measures: [Option<f64>; MEASURES.len()],
    /// 1 is the best of all companies that can be ranked. Companies with the same score share a rank.
    pub rank: usize,
    /// How close it is to the thesis or to the other company. 1 is the same.
    pub fit: Option<f32>,
    /// The terms of the score, the one that matters most first.
    pub reasons: Vec<Reason>,
    /// Set if the company was sold lately, so it is probably not for sale.
    pub deal: Option<&'a Deal>,
}

#[derive(Debug, Serialize)]
pub struct Longlist<'a> {
    /// Places in the ranking of all companies that meet the conditions, also those that are not in `rows`.
    pub matches: Vec<usize>,
    pub rows: Vec<Row<'a>>,
}

#[derive(Debug, Serialize)]
pub struct Page<'a> {
    #[serde(flatten)]
    pub company: &'a Company,
    /// Newest first.
    pub years: Vec<&'a Year>,
    /// `None` if the company can't be ranked today.
    pub ranking: Option<Row<'a>>,
}

impl App {
    pub fn load(database: &Path, embedding_model: &str) -> Result<Self> {
        let companies = universe::load(database)?;
        let vectors = vectors::load(&Connection::open(database)?, embedding_model)?;
        Ok(Self::new(
            companies,
            vectors,
            &backtest::deals()?,
            ZonedDateTime::now().date(),
        ))
    }

    fn new(
        companies: Vec<Company>,
        mut vectors: HashMap<String, Vec<f32>>,
        deals: &[Deal],
        as_of: Date,
    ) -> Self {
        let card = backtest::scorecard(&companies, deals);
        let (scores, mut ranked): (Vec<f64>, Vec<Ranked>) = companies
            .iter()
            .enumerate()
            .filter_map(|(company, c)| {
                let snapshot = snapshot(c, as_of)?;
                let score = card.score(&snapshot);
                let vector = vectors.remove(&c.id);
                let ranked = Ranked {
                    company,
                    rank: 0,
                    snapshot,
                    vector,
                };
                Some((score, ranked))
            })
            .unzip();
        for (r, rank) in ranked.iter_mut().zip(backtest::ranks(&scores)) {
            r.rank = rank;
        }
        let revenue = |r: &Ranked| r.snapshot.measures[0].unwrap_or(0.0);
        ranked.sort_by(|a, b| a.rank.cmp(&b.rank).then(revenue(b).total_cmp(&revenue(a))));
        let places = ranked
            .iter()
            .enumerate()
            .map(|(at, r)| (companies[r.company].id.clone(), at))
            .collect();
        Self {
            as_of,
            report: backtest::run(&companies, deals),
            companies,
            ranked,
            places,
            deals: deals.iter().map(|d| (d.company_id.clone(), d.clone())).collect(),
            card,
        }
    }

    /// The sector of every company that can be ranked today, best first.
    pub fn sectors(&self) -> impl Iterator<Item = Sector> {
        self.ranked.iter().map(|r| r.snapshot.sector)
    }

    /// Companies with a vector, which the search by meaning can find.
    pub fn embedded(&self) -> usize {
        self.ranked.iter().filter(|r| r.vector.is_some()).count()
    }

    /// All companies that meet the conditions and do what the thesis describes, best ranked first.
    /// `about` is the vector of `screen.about`, if the thesis names a kind of business.
    pub fn longlist(&self, screen: &Screen, about: Option<&[f32]>) -> Longlist<'_> {
        // Texts in one language are closer to each other, so each country gets a search of its own.
        // Otherwise the closest are all Norwegian, and the Swedish companies that do the same fall behind.
        let country = |r: &Ranked| self.companies[r.company].country();
        let fits = about.map(|about| {
            let refined = ["NO", "SE"].map(|c| {
                let its_own = self.ranked.iter().filter(|r| country(r) == c);
                vectors::refine(about, its_own.filter_map(|r| r.vector.as_deref()))
            });
            self.fits(|r| &refined[usize::from(country(r) == "SE")], None)
        });
        let fit = |at: usize| fits.as_ref().and_then(|fits| fits[at]);
        let mut places: Vec<usize> = (0..self.ranked.len())
            .filter(|&at| {
                let r = &self.ranked[at];
                (fits.is_none() || fit(at).is_some())
                    && screen.admits(&self.companies[r.company], &r.snapshot)
            })
            .collect();
        let matches = places.iter().map(|at| at + 1).collect();
        // Those with the same rank are in the order of the fit.
        places.sort_by(|&a, &b| {
            let by_rank = self.ranked[a].rank.cmp(&self.ranked[b].rank);
            by_rank.then(fit(b).unwrap_or(0.0).total_cmp(&fit(a).unwrap_or(0.0)))
        });
        let rows = places
            .into_iter()
            .take(LONGEST)
            .map(|at| self.row(at, fit(at)))
            .collect();
        Longlist { matches, rows }
    }

    /// Companies of the same sector that do the same, closest first. As add-ons, only much smaller ones.
    /// `None` if there is no such company.
    pub fn similar(&self, id: &str, add_ons: bool) -> Option<Vec<Row<'_>>> {
        let own = *self.places.get(id)?;
        let Some(vector) = &self.ranked[own].vector else {
            return Some(Vec::new());
        };
        let revenue = |at: usize| self.ranked[at].snapshot.measures[0].unwrap_or(0.0);
        let limit = if add_ons {
            revenue(own) * ADD_ON_SHARE
        } else {
            f64::INFINITY
        };
        let sector = |at: usize| self.ranked[at].snapshot.sector;
        let mut others: Vec<(usize, f32)> = self
            .fits(|_| vector, Some(own))
            .into_iter()
            .enumerate()
            .filter_map(|(at, fit)| Some((at, fit?)))
            .filter(|&(at, _)| sector(at) == sector(own) && revenue(at) <= limit)
            .collect();
        others.sort_by(|(_, a), (_, b)| b.total_cmp(a));
        others.truncate(SIMILAR);
        Some(
            others
                .into_iter()
                .map(|(at, fit)| self.row(at, Some(fit)))
                .collect(),
        )
    }

    /// How close the business of each company is to the vector chosen for it. `None` if it does something else.
    /// `own` is a company that is not compared with itself.
    fn fits<'a>(&self, to: impl Fn(&Ranked) -> &'a [f32], own: Option<usize>) -> Vec<Option<f32>> {
        let fit = |(at, r): (usize, &Ranked)| {
            let vector = r.vector.as_ref().filter(|_| Some(at) != own)?;
            Some(similarity(to(r), vector))
        };
        let mut fits: Vec<Option<f32>> = self.ranked.iter().enumerate().map(fit).collect();
        let least = fits.iter().flatten().fold(0.0, |a: f32, &b| a.max(b)) * CLOSE;
        for fit in &mut fits {
            *fit = fit.filter(|&fit| fit >= least);
        }
        fits
    }

    pub fn company(&self, id: &str) -> Option<Page<'_>> {
        let company = self.companies.iter().find(|c| c.id == id)?;
        let ranking = self.places.get(id).map(|&at| self.row(at, None));
        Some(Page {
            company,
            years: company.known(self.as_of),
            ranking,
        })
    }

    /// Companies by part of a name or organisation number, largest first.
    pub fn search(&self, text: &str) -> Vec<Row<'_>> {
        let text = text.trim().to_lowercase();
        let mut places: Vec<usize> = (0..self.ranked.len())
            .filter(|&at| {
                let c = &self.companies[self.ranked[at].company];
                c.name.to_lowercase().contains(&text) || c.id.contains(&text)
            })
            .collect();
        let revenue = |at: &usize| self.ranked[*at].snapshot.measures[0].unwrap_or(0.0);
        places.sort_by(|a, b| revenue(b).total_cmp(&revenue(a)));
        places
            .into_iter()
            .take(SIMILAR)
            .map(|at| self.row(at, None))
            .collect()
    }

    fn row(&self, at: usize, fit: Option<f32>) -> Row<'_> {
        let r = &self.ranked[at];
        let c = &self.companies[r.company];
        Row {
            id: &c.id,
            name: &c.name,
            industry_name: &c.industry_name,
            sector: c.sector,
            municipality: c.municipality.as_deref(),
            employees: c.employees,
            measures: r.snapshot.measures,
            rank: r.rank,
            fit,
            reasons: self.card.reasons(&r.snapshot),
            deal: self.deals.get(&c.id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Range;

    fn app() -> App {
        let company = |id: &str, industry: &str, revenue: f64| {
            let year = Year {
                end: Date::constant(2025, 12, 31),
                known_on: Date::constant(2026, 6, 30),
                currency: "NOK".into(),
                revenue: Some(revenue * 1e6),
                ..Year::default()
            };
            Company::example(id, industry, vec![year])
        };
        let companies = vec![
            company("NO-1", "43.221", 900.0),
            company("NO-2", "43.221", 200.0),
            company("NO-3", "43.210", 400.0),
            company("NO-4", "56.110", 100.0),
            company("NO-5", "56.110", 50.0),
        ];
        let vectors = [
            ("NO-1", [1.0, 0.0]),
            ("NO-2", [0.9, 0.436]),
            ("NO-3", [0.96, 0.28]),
            ("NO-4", [0.0, 1.0]),
        ];
        let vectors = vectors.map(|(id, v)| (id.to_owned(), v.to_vec())).into();
        App::new(companies, vectors, &[], Date::constant(2026, 12, 31))
    }

    fn ids(rows: &[Row]) -> Vec<String> {
        rows.iter().map(|r| r.id.to_owned()).collect()
    }

    #[test]
    fn add_ons_are_similar_and_much_smaller() {
        let app = app();
        assert_eq!(ids(&app.similar("NO-1", false).unwrap()), ["NO-3", "NO-2"]);
        assert_eq!(ids(&app.similar("NO-1", true).unwrap()), ["NO-2"]);
        assert!(app.similar("NO-5", false).unwrap().is_empty(), "no vector yet");
        assert!(app.similar("NO-9", false).is_none());
    }

    #[test]
    fn a_longlist_meets_the_conditions_and_follows_the_ranking() {
        let app = app();
        let screen = Screen {
            ranges: [(
                "revenue".to_owned(),
                Range {
                    min: Some(90.0),
                    max: Some(500.0),
                },
            )]
            .into(),
            ..Screen::default()
        };
        let all = app.longlist(&screen, None);
        assert_eq!(all.matches.len(), 3);
        assert!(all.rows.is_sorted_by_key(|r| r.rank));
        let by_thesis = app.longlist(&screen, Some(&[1.0, 0.0]));
        assert_eq!(by_thesis.rows.len(), 2, "NO-4 does something else");
        assert!(by_thesis.rows.is_sorted_by_key(|r| r.rank) && by_thesis.rows[0].fit.is_some());
        let restaurants = Screen {
            sectors: vec![Sector::Hospitality],
            ..Screen::default()
        };
        assert!(app.longlist(&restaurants, Some(&[1.0, 0.0])).rows.is_empty());
    }

    #[test]
    fn a_swedish_company_is_compared_with_swedish_ones() {
        let year = |currency: &str| Year {
            end: Date::constant(2025, 12, 31),
            known_on: Date::constant(2026, 6, 30),
            currency: currency.into(),
            revenue: Some(1e6),
            ..Year::default()
        };
        let mut companies: Vec<Company> = (10..20)
            .map(|i| Company::example(&format!("NO-{i}"), "43.221", vec![year("NOK")]))
            .collect();
        companies.push(Company::example("SE-1", "43.221", vec![year("SEK")]));
        let mut vectors: HashMap<String, Vec<f32>> =
            companies.iter().map(|c| (c.id.clone(), vec![1.0, 0.0])).collect();
        // The same business in another language.
        vectors.insert("SE-1".into(), vec![0.8, 0.6]);
        let app = App::new(companies, vectors, &[], Date::constant(2026, 12, 31));
        assert_eq!(app.longlist(&Screen::default(), Some(&[1.0, 0.0])).rows.len(), 11);
    }

    #[test]
    fn finds_a_company_by_name_or_number() {
        let app = app();
        assert_eq!(
            ids(&app.search("company no-")),
            ["NO-1", "NO-3", "NO-2", "NO-4", "NO-5"]
        );
        assert_eq!(app.company("NO-4").unwrap().years.len(), 1);
        assert!(app.company("NO-9").is_none());
    }
}
