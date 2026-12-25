//! The ranking: a scorecard fitted to past deals.
//!
//! Each measure is cut into bands, and each band gets a weight by logistic regression. The score is the
//! sum of the weights, so the reasons shown to a user are the score itself and not a story about it.

use jiff::civil::Date;
use serde::Serialize;

use crate::sector::Sector;
use crate::universe::{Company, days_between};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// Amount in millions of kroner.
    Millions,
    Percent,
    Years,
}

#[derive(Debug, Serialize)]
pub struct Measure {
    pub id: &'static str,
    pub label: &'static str,
    pub unit: Unit,
    pub definition: &'static str,
}

pub const MEASURES: [Measure; 9] = [
    Measure {
        id: "revenue",
        label: "Revenue",
        unit: Unit::Millions,
        definition: "Total operating income of the latest year",
    },
    Measure {
        id: "margin",
        label: "Operating margin",
        unit: Unit::Percent,
        definition: "Operating profit divided by revenue",
    },
    Measure {
        id: "growth",
        label: "Growth",
        unit: Unit::Percent,
        definition: "Change of revenue from the year before",
    },
    Measure {
        id: "margin_change",
        label: "Change of margin",
        unit: Unit::Percent,
        definition: "Operating margin less the margin of the year before, in percentage points",
    },
    Measure {
        id: "return_on_capital",
        label: "Return on capital",
        unit: Unit::Percent,
        definition: "Operating profit divided by total assets less current liabilities",
    },
    Measure {
        id: "asset_intensity",
        label: "Fixed assets to revenue",
        unit: Unit::Percent,
        definition: "Non-current assets divided by revenue",
    },
    Measure {
        id: "equity_ratio",
        label: "Equity ratio",
        unit: Unit::Percent,
        definition: "Equity divided by total assets",
    },
    Measure {
        id: "cash_share",
        label: "Cash share",
        unit: Unit::Percent,
        definition: "Bank deposits and cash divided by total assets",
    },
    Measure {
        id: "age",
        label: "Age",
        unit: Unit::Years,
        definition: "Years since the company was founded",
    },
];

/// What a company looked like on a day.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub sector: Sector,
    /// In the order of `MEASURES`. `None` if the accounts lack an input.
    pub measures: [Option<f64>; MEASURES.len()],
}

/// `None` if the company can't be ranked: no accounts from the last two years, no revenue, or accounts
/// in another currency than kroner.
pub fn snapshot(company: &Company, as_of: Date) -> Option<Snapshot> {
    let years = company.known(as_of);
    let latest = years.first()?;
    let revenue = latest.revenue.filter(|&r| r > 0.0)?;
    if !["NOK", "SEK"].contains(&latest.currency.as_str()) || days_between(latest.end, as_of) > 2 * 366 {
        return None;
    }
    let share = |part: Option<f64>, whole: Option<f64>| {
        let whole = whole.filter(|&w| w > 0.0)?;
        Some(part? / whole * 100.0)
    };
    let margin = share(latest.operating_profit, Some(revenue));
    // Years of different length, currency or scope don't compare.
    let before = years.get(1).filter(|b| {
        latest.is_full()
            && b.is_full()
            && b.currency == latest.currency
            && b.group == latest.group
            && days_between(b.end, latest.end) <= 380
    });
    let capital = latest
        .total_assets
        .zip(latest.current_liabilities)
        .map(|(a, l)| a - l);
    Some(Snapshot {
        sector: company.sector,
        measures: [
            Some(revenue / 1e6),
            margin,
            before.and_then(|b| Some(share(Some(revenue), b.revenue)? - 100.0)),
            before.and_then(|b| Some(margin? - share(b.operating_profit, b.revenue)?)),
            share(latest.operating_profit, capital),
            share(latest.noncurrent_assets, Some(revenue)),
            share(latest.equity, latest.total_assets),
            share(latest.cash, latest.total_assets),
            company
                .founded
                .map(|f| f64::from(days_between(f, as_of)) / 365.25),
        ],
    })
}

/// How strongly the weights are pulled to zero, so that a handful of deals can't move them far.
const RIDGE: f64 = 3.0;
const BANDS: usize = 6;
/// The sector comes after the measures in every list of inputs.
pub const SECTOR: usize = MEASURES.len();
pub const INPUTS: usize = MEASURES.len() + 1;

#[derive(Debug)]
pub struct Scorecard {
    /// Inner limits of the bands of each measure, in rising order.
    limits: Vec<Vec<f64>>,
    /// One weight per band of each input. A measure has one more band for a missing value.
    /// The average company gets zero from every input.
    weights: Vec<Vec<f64>>,
}

/// One term of a score.
#[derive(Debug, Clone, Serialize)]
pub struct Reason {
    /// Id of the measure, or `sector`.
    pub input: &'static str,
    pub value: Option<f64>,
    /// Limits of the band the value is in. `None` is open.
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// Weight of the band, as a change of the log odds. Positive speaks for the company.
    pub points: f64,
}

impl Scorecard {
    /// Fits the weights to companies that were bought (`true`) and all others (`false`).
    /// Only `inputs` get weights, all others have none.
    pub fn fit(examples: &[(&Snapshot, bool)], inputs: &[usize]) -> Self {
        let limits: Vec<Vec<f64>> = (0..MEASURES.len())
            .map(|m| {
                let mut values: Vec<f64> = examples.iter().filter_map(|(s, _)| s.measures[m]).collect();
                values.sort_by(f64::total_cmp);
                let mut limits: Vec<f64> = (1..BANDS)
                    .filter_map(|b| values.get(values.len() * b / BANDS))
                    .map(|&v| two_digits(v))
                    .collect();
                limits.dedup();
                limits
            })
            .collect();
        let sizes: Vec<usize> = limits
            .iter()
            .map(|l| l.len() + 2)
            .chain([Sector::ALL.len()])
            .collect();
        let bands: Vec<[usize; INPUTS]> = examples.iter().map(|(s, _)| bands(&limits, s)).collect();

        let starts: Vec<usize> = sizes
            .iter()
            .scan(0, |at, n| Some(std::mem::replace(at, *at + n)))
            .collect();
        let rows: Vec<Vec<usize>> = bands
            .iter()
            .map(|b| inputs.iter().map(|&i| starts[i] + b[i]).collect())
            .collect();
        let bought: Vec<bool> = examples.iter().map(|&(_, bought)| bought).collect();
        let fitted = logistic(&rows, &bought, sizes.iter().sum());

        let weights = (0..INPUTS)
            .map(|i| {
                let weights = &fitted[starts[i]..starts[i] + sizes[i]];
                let mean = bands.iter().map(|b| weights[b[i]]).sum::<f64>() / bands.len().max(1) as f64;
                weights.iter().map(|w| w - mean).collect()
            })
            .collect();
        Self { limits, weights }
    }

    pub fn score(&self, s: &Snapshot) -> f64 {
        bands(&self.limits, s)
            .iter()
            .zip(&self.weights)
            .map(|(&band, weights)| weights[band])
            .sum()
    }

    /// The terms of the score, the one that matters most first. They add up to `score`.
    pub fn reasons(&self, s: &Snapshot) -> Vec<Reason> {
        let bands = bands(&self.limits, s);
        let mut reasons: Vec<Reason> = (0..INPUTS)
            .map(|i| {
                let points = self.weights[i][bands[i]];
                if i == SECTOR {
                    return Reason {
                        input: "sector",
                        value: None,
                        from: None,
                        to: None,
                        points,
                    };
                }
                let (limits, value) = (&self.limits[i], s.measures[i]);
                let limit = |at: Option<usize>| value.and(limits.get(at?).copied());
                let (from, to) = (limit(bands[i].checked_sub(1)), limit(Some(bands[i])));
                Reason {
                    input: MEASURES[i].id,
                    value,
                    from,
                    to,
                    points,
                }
            })
            .collect();
        reasons.sort_by(|a, b| b.points.abs().total_cmp(&a.points.abs()));
        reasons
    }
}

/// The band of each input. A missing value has the last band of its measure.
fn bands(limits: &[Vec<f64>], s: &Snapshot) -> [usize; INPUTS] {
    std::array::from_fn(|i| match limits.get(i) {
        None => s.sector as usize,
        Some(limits) => match s.measures[i] {
            Some(value) => limits.partition_point(|&limit| limit <= value),
            None => limits.len() + 1,
        },
    })
}

/// Limits are shown to people, so 48.37 becomes 48.
fn two_digits(v: f64) -> f64 {
    if v == 0.0 {
        return 0.0;
    }
    let unit = 10f64.powf(v.abs().log10().floor() - 1.0);
    // Dividing by a whole number keeps 0.48 from turning into 0.48000000000000004.
    if unit < 1.0 {
        (v / unit).round() / (1.0 / unit).round()
    } else {
        (v / unit).round() * unit
    }
}

/// Logistic regression by Newton's method. Each row lists its columns with a 1, all others are 0.
/// Returns the weights without the intercept, which has no effect on a ranking.
fn logistic(rows: &[Vec<usize>], bought: &[bool], width: usize) -> Vec<f64> {
    let n = width + 1;
    let mut weights = vec![0.0; n];
    for _ in 0..50 {
        let mut gradient: Vec<f64> = weights.iter().map(|w| -RIDGE * w).collect();
        let mut hessian = vec![vec![0.0; n]; n];
        for (i, row) in hessian.iter_mut().enumerate() {
            row[i] = RIDGE;
        }
        // The intercept is free, apart from a trace that keeps the system solvable without any deals.
        gradient[width] = -1e-6 * weights[width];
        hessian[width][width] = 1e-6;
        for (row, &bought) in rows.iter().zip(bought) {
            let columns = || row.iter().copied().chain([width]);
            let p = 1.0 / (1.0 + (-columns().map(|c| weights[c]).sum::<f64>()).exp());
            for a in columns() {
                gradient[a] += f64::from(u8::from(bought)) - p;
                for b in columns() {
                    hessian[a][b] += p * (1.0 - p);
                }
            }
        }
        let step = solve(hessian, gradient);
        weights.iter_mut().zip(&step).for_each(|(w, s)| *w += s);
        if step.iter().all(|s| s.abs() < 1e-9) {
            break;
        }
    }
    weights.truncate(width);
    weights
}

/// Solves a symmetric, positive definite system with a Cholesky decomposition.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for i in 0..n {
        for j in 0..=i {
            let sum: f64 = (0..j).map(|k| a[i][k] * a[j][k]).sum();
            a[i][j] = if i == j {
                (a[i][i] - sum).sqrt()
            } else {
                (a[i][j] - sum) / a[j][j]
            };
        }
    }
    for i in 0..n {
        let sum: f64 = (0..i).map(|k| a[i][k] * b[k]).sum();
        b[i] = (b[i] - sum) / a[i][i];
    }
    for i in (0..n).rev() {
        let sum: f64 = (i + 1..n).map(|k| a[k][i] * b[k]).sum();
        b[i] = (b[i] - sum) / a[i][i];
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::Year;

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn accounts(year: i16, revenue: f64, profit: f64) -> Year {
        Year {
            start: Some(Date::constant(year, 1, 1)),
            end: Date::constant(year, 12, 31),
            known_on: Date::constant(year + 1, 12, 31),
            currency: "NOK".into(),
            revenue: Some(revenue),
            operating_profit: Some(profit),
            total_assets: Some(100e6),
            current_liabilities: Some(20e6),
            equity: Some(40e6),
            ..Year::default()
        }
    }

    #[test]
    fn measures_use_only_accounts_known_on_the_day() {
        let company = Company::example(
            "NO-1",
            "62.100",
            vec![accounts(2023, 100e6, 10e6), accounts(2024, 150e6, 30e6)],
        );
        let first = snapshot(&company, day("2024-12-31")).unwrap();
        assert_eq!(
            first.measures[..3],
            [Some(100.0), Some(10.0), None],
            "growth needs two years"
        );
        let second = snapshot(&company, day("2025-12-31")).unwrap();
        assert_eq!(second.measures[..3], [Some(150.0), Some(20.0), Some(50.0)]);
        assert_eq!(second.measures[3], Some(10.0));
        assert_eq!(second.measures[4], Some(37.5));
        assert_eq!(second.measures[6], Some(40.0));
        assert_eq!(second.measures[7], None, "no cash was reported");
        assert!(
            snapshot(&company, day("2024-12-30")).is_none(),
            "nothing filed yet"
        );
        assert!(
            snapshot(&company, day("2027-06-30")).is_none(),
            "accounts too old"
        );
    }

    #[test]
    fn a_group_is_not_compared_with_a_single_company() {
        let group = Year {
            group: true,
            ..accounts(2024, 900e6, 30e6)
        };
        let company = Company::example("NO-1", "62.100", vec![accounts(2023, 100e6, 10e6), group]);
        assert_eq!(snapshot(&company, day("2025-12-31")).unwrap().measures[2], None);
    }

    fn example(margin: f64, industry: &str) -> Snapshot {
        let mut measures = [None; MEASURES.len()];
        measures[1] = Some(margin);
        Snapshot {
            sector: Sector::of(industry),
            measures,
        }
    }

    #[test]
    fn learns_what_buyers_picked_and_explains_it() {
        // Buyers pick one in five companies with a margin of 10% or more, and one in fifty of the others.
        let snapshots: Vec<Snapshot> = (0..2000).map(|i| example(f64::from(i % 20), "62.100")).collect();
        let examples: Vec<(&Snapshot, bool)> = snapshots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    s,
                    if i % 20 >= 10 {
                        i / 20 % 5 == 0
                    } else {
                        i / 20 % 50 == 0
                    },
                )
            })
            .collect();
        let card = Scorecard::fit(&examples, &[1, SECTOR]);
        let (good, bad) = (example(15.0, "62.100"), example(2.0, "62.100"));
        // The true difference in log odds is ln(0.25) - ln(1/49) = 2.5. The ridge pulls it down a little.
        let difference = card.score(&good) - card.score(&bad);
        assert!((2.0..2.6).contains(&difference), "{difference}");

        let reasons = card.reasons(&good);
        assert_eq!(reasons[0].input, "margin");
        assert!(reasons[0].from.unwrap() <= 15.0 && reasons[0].to.is_none_or(|to| to > 15.0));
        let total: f64 = reasons.iter().map(|r| r.points).sum();
        assert!(
            (total - card.score(&good)).abs() < 1e-12,
            "the reasons are the score"
        );

        let without = Scorecard::fit(&examples, &[SECTOR]);
        assert!((without.score(&good) - without.score(&bad)).abs() < 1e-9);
    }

    #[test]
    fn limits_are_easy_to_read() {
        assert_eq!(
            [48.37, 1234.0, 0.4837, -7.46, 0.0].map(two_digits),
            [48.0, 1200.0, 0.48, -7.5, 0.0]
        );
    }
}
