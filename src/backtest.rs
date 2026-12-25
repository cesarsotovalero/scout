//! Would the ranking have found the deals of a year, given only what was known when the year began?

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::rank::{INPUTS, MEASURES, SECTOR, Scorecard, Snapshot, snapshot};
use crate::universe::Company;

/// Buyers must notify the competition authority only if the company they buy has a turnover above
/// NOK 100 million. Below that nobody can tell from the notices whether a company was bought.
pub const MIN_REVENUE: f64 = 100.0;

const DEALS: &str = include_str!("../deals/deals.csv");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deal {
    /// Day of the notice to the competition authority.
    pub notified: Date,
    /// `NO-` and the organisation number.
    pub company_id: String,
    pub company: String,
    pub buyer: String,
    /// The private equity firm behind the buyer. Empty for any other buyer.
    pub investor: String,
    pub source: String,
}

pub fn deals() -> Result<Vec<Deal>> {
    csv::Reader::from_reader(DEALS.as_bytes())
        .deserialize()
        .collect::<Result<_, _>>()
        .context("deals/deals.csv is not valid")
}

/// Rank on the last day of a year, then watch the deals of the next one.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Window {
    pub as_of: Date,
    pub until: Date,
}

pub const TRAINING: Window = Window {
    as_of: Date::constant(2024, 12, 31),
    until: Date::constant(2025, 12, 31),
};
pub const TEST: Window = Window {
    as_of: Date::constant(2025, 12, 31),
    until: Date::constant(2026, 12, 31),
};

/// The companies that could be ranked on a day, and whether each was bought by private equity afterwards.
pub struct Sample<'a> {
    pub companies: Vec<&'a Company>,
    pub snapshots: Vec<Snapshot>,
    pub bought: Vec<bool>,
}

impl<'a> Sample<'a> {
    pub fn new(companies: &'a [Company], deals: &[Deal], window: Window) -> Self {
        let targets: HashSet<&str> = in_window(deals, window).map(|d| d.company_id.as_str()).collect();
        let mut sample = Self {
            companies: Vec::new(),
            snapshots: Vec::new(),
            bought: Vec::new(),
        };
        // The deals are Norwegian, so a Swedish company that was bought would count as one that was not.
        for company in companies.iter().filter(|c| c.country() == "NO") {
            let Some(s) = snapshot(company, window.as_of) else {
                continue;
            };
            if s.measures[0].is_some_and(|revenue| revenue >= MIN_REVENUE) {
                sample.bought.push(targets.contains(company.id.as_str()));
                sample.companies.push(company);
                sample.snapshots.push(s);
            }
        }
        sample
    }

    fn examples(&self) -> impl Iterator<Item = (&Snapshot, bool)> {
        self.snapshots.iter().zip(self.bought.iter().copied())
    }
}

/// Deals of a private equity firm, or of a company it owns, that were notified in the window.
fn in_window(deals: &[Deal], w: Window) -> impl Iterator<Item = &Deal> {
    deals
        .iter()
        .filter(move |d| !d.investor.is_empty() && d.notified > w.as_of && d.notified <= w.until)
}

const FOLDS: usize = 5;
/// Odd numbers that spread the companies over the folds, each in its own way.
const SPREADS: [u64; 4] = [
    0x9e37_79b9_7f4a_7c15,
    0xc2b2_ae3d_27d4_eb4f,
    0x1656_67b1_9e37_79f9,
    0xd6e8_feb8_6659_fd93,
];
/// An input must raise the AUC by this much to be used.
const MIN_GAIN: f64 = 0.005;

/// How well a scorecard with these inputs ranks companies that were hidden when it was fitted.
fn cross_validate(examples: &[(&Snapshot, bool)], inputs: &[usize]) -> f64 {
    let mut results = Vec::new();
    for spread in SPREADS {
        let fold = |i: usize| (i as u64 + 1).wrapping_mul(spread) >> 32;
        for hidden in 0..FOLDS as u64 {
            let part = |inside: bool| -> Vec<(&Snapshot, bool)> {
                let chosen = examples.iter().enumerate();
                chosen
                    .filter(|&(i, _)| (fold(i) % FOLDS as u64 == hidden) == inside)
                    .map(|(_, &example)| example)
                    .collect()
            };
            let card = Scorecard::fit(&part(false), inputs);
            let (scores, bought): (Vec<f64>, Vec<bool>) =
                part(true).iter().map(|&(s, b)| (card.score(s), b)).unzip();
            results.push(auc(&scores, &bought).0);
        }
    }
    // A fold without any deal says nothing.
    results.retain(|auc| auc.is_finite());
    results.iter().sum::<f64>() / results.len().max(1) as f64
}

/// The inputs that earn their place: starting from none, always add the one that helps most, until
/// none helps enough. With few deals, a scorecard with every input learns more noise than pattern.
fn choose_inputs(examples: &[(&Snapshot, bool)]) -> Vec<usize> {
    let (mut chosen, mut best) = (Vec::new(), 0.5);
    loop {
        let candidates: Vec<usize> = (0..INPUTS).filter(|i| !chosen.contains(i)).collect();
        let results = std::thread::scope(|scope| {
            let runs: Vec<_> = candidates
                .iter()
                .map(|&i| {
                    let inputs = [chosen.as_slice(), &[i]].concat();
                    scope.spawn(move || (cross_validate(examples, &inputs), i))
                })
                .collect();
            runs.into_iter()
                .map(|r| r.join().expect("a fit panicked"))
                .collect::<Vec<_>>()
        });
        match results.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((auc, input)) if auc >= best + MIN_GAIN => {
                chosen.push(input);
                best = auc;
            }
            _ => return chosen,
        }
    }
}

/// The scorecard for today, fitted to the deals of every window.
pub fn scorecard(companies: &[Company], deals: &[Deal]) -> Scorecard {
    let samples = [TRAINING, TEST].map(|w| Sample::new(companies, deals, w));
    let examples: Vec<_> = samples.iter().flat_map(Sample::examples).collect();
    Scorecard::fit(&examples, &choose_inputs(&examples))
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub min_revenue: f64,
    pub training: Period,
    pub test: Period,
    /// Inputs of the scorecard, the most useful first. They are chosen with the training deals alone.
    pub inputs: Vec<&'static str>,
    /// The scorecard first, then others to compare with.
    pub rankings: Vec<Ranking>,
    /// Test deals by rank.
    pub deals: Vec<RankedDeal>,
    /// Test deals of companies that could not be ranked, such as those with fewer than 20 employees.
    pub missed: Vec<Deal>,
}

#[derive(Debug, Serialize)]
pub struct Period {
    pub window: Window,
    pub companies: usize,
    pub deals: usize,
}

#[derive(Debug, Serialize)]
pub struct Ranking {
    pub name: String,
    /// Chance that a bought company ranks above one that was not bought. 0.5 is a coin toss.
    pub auc: f64,
    /// Half the width of the 95% interval of `auc`.
    pub auc_margin: f64,
    /// Bought companies among the first 100, 500 and 1,000. Companies with the same score share the
    /// places they fill, so this can be a fraction.
    pub found: [f64; TOP.len()],
}

pub const TOP: [usize; 3] = [100, 500, 1000];

#[derive(Debug, Serialize)]
pub struct RankedDeal {
    #[serde(flatten)]
    pub deal: Deal,
    pub rank: usize,
}

pub fn run(companies: &[Company], deals: &[Deal]) -> Report {
    let training = Sample::new(companies, deals, TRAINING);
    let test = Sample::new(companies, deals, TEST);
    let examples: Vec<(&Snapshot, bool)> = training.examples().collect();
    let evaluate = |name: &str, score: &dyn Fn(&Snapshot) -> f64| {
        let scores: Vec<f64> = test.snapshots.iter().map(score).collect();
        ranking(name, &scores, &test.bought)
    };
    let fit = |inputs: &[usize]| Scorecard::fit(&examples, inputs);

    let inputs = choose_inputs(&examples);
    let card = fit(&inputs);
    let with = |name: &str, inputs: &[usize]| {
        let card = fit(inputs);
        evaluate(name, &|s| card.score(s))
    };
    let measure = |id: &str| {
        let m = MEASURES.iter().position(|m| m.id == id);
        move |s: &Snapshot| m.and_then(|m| s.measures[m]).unwrap_or(f64::NEG_INFINITY)
    };
    let everything: Vec<usize> = (0..INPUTS).collect();
    let rankings = vec![
        with("Scorecard", &inputs),
        with("All ten inputs", &everything),
        with("Sector only", &[SECTOR]),
        with("Accounts only", &everything[..SECTOR]),
        evaluate("Largest revenue first", &measure("revenue")),
        evaluate("Highest margin first", &measure("margin")),
    ];
    let label = |i: usize| MEASURES.get(i).map_or("Sector", |m| m.label);

    let scores: Vec<f64> = test.snapshots.iter().map(|s| card.score(s)).collect();
    let ids = test.companies.iter().map(|c| c.id.as_str());
    let rank: HashMap<&str, usize> = ids.zip(ranks(&scores)).collect();
    let (mut ranked, mut missed) = (Vec::new(), Vec::new());
    for deal in in_window(deals, TEST) {
        match rank.get(deal.company_id.as_str()) {
            Some(&rank) => ranked.push(RankedDeal {
                deal: deal.clone(),
                rank,
            }),
            None => missed.push(deal.clone()),
        }
    }
    ranked.sort_by_key(|d| d.rank);
    let period = |window, s: &Sample| Period {
        window,
        companies: s.companies.len(),
        deals: s.bought.iter().filter(|&&b| b).count(),
    };
    Report {
        min_revenue: MIN_REVENUE,
        training: period(TRAINING, &training),
        test: period(TEST, &test),
        inputs: inputs.iter().map(|&i| label(i)).collect(),
        rankings,
        deals: ranked,
        missed,
    }
}

/// Positions from the highest score to the lowest, with equal scores together.
fn by_score(scores: &[f64]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));
    order
        .chunk_by(|&a, &b| scores[a] == scores[b])
        .map(<[usize]>::to_vec)
        .collect()
}

/// The rank of each score. 1 is the highest, and equal scores share the middle of their ranks.
pub fn ranks(scores: &[f64]) -> Vec<usize> {
    let (mut ranks, mut above) = (vec![0; scores.len()], 0);
    for equal in by_score(scores) {
        for &i in &equal {
            ranks[i] = above + equal.len().div_ceil(2);
        }
        above += equal.len();
    }
    ranks
}

fn ranking(name: &str, scores: &[f64], bought: &[bool]) -> Ranking {
    let (mut found, mut above) = ([0.0; TOP.len()], 0);
    for equal in by_score(scores) {
        let deals = equal.iter().filter(|&&i| bought[i]).count();
        for (found, top) in found.iter_mut().zip(TOP) {
            let places = top.saturating_sub(above).min(equal.len());
            *found += (deals * places) as f64 / equal.len() as f64;
        }
        above += equal.len();
    }
    let (auc, auc_margin) = auc(scores, bought);
    Ranking {
        name: name.into(),
        auc,
        auc_margin,
        found,
    }
}

/// Area under the ROC curve and half its 95% interval, by the method of DeLong.
fn auc(scores: &[f64], bought: &[bool]) -> (f64, f64) {
    let split = |wanted: bool| {
        let mut part: Vec<f64> = scores
            .iter()
            .zip(bought)
            .filter(|&(_, &b)| b == wanted)
            .map(|(&s, _)| s)
            .collect();
        part.sort_by(f64::total_cmp);
        part
    };
    let (yes, no) = (split(true), split(false));
    // Share of the others below a score. A tie counts half.
    let below = |others: &[f64], score: f64| {
        let less = others.partition_point(|&o| o < score);
        let up_to = others.partition_point(|&o| o <= score);
        (less + up_to) as f64 / 2.0 / others.len() as f64
    };
    let wins: Vec<f64> = yes.iter().map(|&s| below(&no, s)).collect();
    let losses: Vec<f64> = no.iter().map(|&s| 1.0 - below(&yes, s)).collect();
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let auc = mean(&wins);
    let variance = |v: &[f64]| v.iter().map(|x| (x - auc).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0);
    let error = (variance(&wins) / wins.len() as f64 + variance(&losses) / losses.len() as f64).sqrt();
    (auc, 1.96 * error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::Year;

    #[test]
    fn auc_counts_pairs_in_the_right_order() {
        // Bought: 3 and 1. Others: 2, 1 and 0. Of six pairs, 3 wins three times, 1 wins once and ties once.
        let (auc, margin) = auc(&[3.0, 1.0, 2.0, 1.0, 0.0], &[true, true, false, false, false]);
        assert!((auc - 4.5 / 6.0).abs() < 1e-12);
        assert!(margin > 0.0);
    }

    #[test]
    fn equal_scores_share_their_places() {
        assert_eq!(ranks(&[1.0, 5.0, 5.0, 5.0, 0.0]), [4, 2, 2, 2, 5]);
        // 200 equal companies with 10 deals fill the top 100 with 5 of them.
        let bought: Vec<bool> = (0..200).map(|i| i < 10).collect();
        assert_eq!(ranking("", &[1.0; 200], &bought).found, [5.0, 10.0, 10.0]);
    }

    #[test]
    fn the_list_of_deals_is_valid() {
        let deals = deals().unwrap();
        for d in &deals {
            assert!(
                d.company_id.starts_with("NO-") && d.company_id.len() == 12,
                "{d:?}"
            );
            assert!(d.source.starts_with("https://"), "{d:?}");
        }
        let unique: HashSet<_> = deals.iter().map(|d| (&d.company_id, d.notified)).collect();
        assert_eq!(unique.len(), deals.len(), "a deal is listed twice");
        assert!(
            deals.is_sorted_by_key(|d| d.notified),
            "the latest sale of a company must come last"
        );
    }

    /// 600 companies, of which buyers pick one in four with a margin above 15%.
    fn market() -> (Vec<Company>, Vec<Deal>) {
        let mut deals = Vec::new();
        let companies = (0..600)
            .map(|i| {
                let id = format!("NO-{i:09}");
                let margin = f64::from(i % 20);
                let years = [2023, 2024].map(|y| Year {
                    start: Some(Date::constant(y, 1, 1)),
                    end: Date::constant(y, 12, 31),
                    known_on: Date::constant(y + 1, 12, 31),
                    currency: "NOK".into(),
                    revenue: Some(200e6),
                    operating_profit: Some(2e6 * margin),
                    ..Year::default()
                });
                if margin > 15.0 && i / 20 % 4 < 2 {
                    deals.push(Deal {
                        notified: Date::constant(if i / 20 % 4 == 0 { 2025 } else { 2026 }, 6, 1),
                        company_id: id.clone(),
                        company: String::new(),
                        buyer: "Buyer".into(),
                        investor: "Fund".into(),
                        source: String::new(),
                    });
                }
                Company::example(&id, "62.100", years.into())
            })
            .collect();
        (companies, deals)
    }

    #[test]
    fn finds_deals_that_follow_the_pattern_of_the_year_before() {
        let (companies, mut deals) = market();
        deals[0].investor.clear();
        deals.push(Deal {
            company_id: "NO-999999999".into(),
            notified: TEST.until,
            ..deals[1].clone()
        });
        let report = run(&companies, &deals);
        assert_eq!((report.training.companies, report.test.companies), (600, 600));
        assert_eq!(
            report.training.deals, 31,
            "a deal without an investor does not count"
        );
        assert_eq!(
            report.inputs,
            ["Operating margin"],
            "nothing else tells them apart"
        );
        assert!(report.rankings[0].auc > 0.85, "{:?}", report.rankings[0]);
        assert_eq!(report.rankings[0].found[1], report.test.deals as f64);
        assert_eq!(report.missed.len(), 1);
    }

    #[test]
    fn deals_of_the_test_year_do_not_change_the_ranking() {
        let (companies, deals) = market();
        let (first, later): (Vec<Deal>, Vec<Deal>) =
            deals.iter().cloned().partition(|d| d.notified <= TEST.as_of);
        let one_later: Vec<Deal> = first.into_iter().chain(later.last().cloned()).collect();
        let rank = |deals: &[Deal]| {
            let report = run(&companies, deals);
            report
                .deals
                .iter()
                .find(|d| Some(&d.deal) == later.last())
                .unwrap()
                .rank
        };
        assert_eq!(rank(&deals), rank(&one_later));
    }
}
