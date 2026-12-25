//! A screen: the conditions of a thesis that can be checked against public data.

use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::model::Client;
use crate::rank::{MEASURES, Snapshot};
use crate::sector::Sector;
use crate::universe::Company;

/// County numbers since 2024, in the order they are shown.
pub const COUNTIES: [(&str, &str); 15] = [
    ("03", "Oslo"),
    ("32", "Akershus"),
    ("31", "Østfold"),
    ("33", "Buskerud"),
    ("34", "Innlandet"),
    ("39", "Vestfold"),
    ("40", "Telemark"),
    ("42", "Agder"),
    ("11", "Rogaland"),
    ("46", "Vestland"),
    ("15", "Møre og Romsdal"),
    ("50", "Trøndelag"),
    ("18", "Nordland"),
    ("55", "Troms"),
    ("56", "Finnmark"),
];

/// Range of today's number of employees. The measures of the ranking are the other ranges.
pub const EMPLOYEES: &str = "employees";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Screen {
    /// What the companies do, compared by meaning with what each company says it does. In any language.
    pub about: String,
    /// Any of these. Empty means all.
    pub sectors: Vec<Sector>,
    /// Any of these county numbers. Empty means all.
    pub counties: Vec<String>,
    /// By measure id, or `employees`.
    pub ranges: BTreeMap<String, Range>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Range {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl Range {
    fn holds(self, value: Option<f64>) -> bool {
        value.is_some_and(|v| self.min.is_none_or(|min| v >= min) && self.max.is_none_or(|max| v <= max))
    }

    fn is_open(self) -> bool {
        self.min.is_none() && self.max.is_none()
    }
}

impl Screen {
    /// Whether a company meets every condition except `about`. A missing number does not meet a range.
    pub fn admits(&self, company: &Company, snapshot: &Snapshot) -> bool {
        (self.sectors.is_empty() || self.sectors.contains(&company.sector))
            && (self.counties.is_empty()
                || company.county.as_ref().is_some_and(|c| self.counties.contains(c)))
            && self
                .ranges
                .iter()
                .filter(|(_, r)| !r.is_open())
                .all(|(id, range)| {
                    if id == EMPLOYEES {
                        return range.holds(company.employees.map(f64::from));
                    }
                    let measure = MEASURES.iter().position(|m| m.id == id);
                    range.holds(measure.and_then(|m| snapshot.measures[m]))
                })
    }
}

/// How a thesis was read.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Reading {
    pub screen: Screen,
    /// Words of the thesis that public accounts can't answer, such as who owns the company.
    pub not_covered: Vec<String>,
    /// Limits that the model gave but the thesis does not state. They are left out.
    pub dropped: Vec<String>,
}

const TASK: &str = "\
You turn the investment thesis of a private equity investor into a screen over Norwegian companies.

Fields:
- about: what the companies do, as a short plain phrase in the language of the thesis. Only the business itself, \
without size, place, quality or ownership. Empty if the thesis names no kind of business.
- sectors: every sector in which such companies can be registered, each once. Usually one or two. It is what the \
companies do themselves, not what their customers do: a maker of machines for farms is machinery, and one that sells them \
is wholesale. Empty if the thesis names no kind of business.
- counties: only if the thesis names a place. A region means all its counties. Western Norway is Rogaland, Vestland \
and Møre og Romsdal. Northern Norway is Nordland, Troms and Finnmark.
- limits: one entry for each size, growth, margin, age or other number that the thesis asks for. Empty if there is none. \
Never invent a number.
  - condition: the words of the thesis that state the limit, with the number, copied exactly.
  - measure: one of those below.
  - min: the number after \"more than\", \"at least\", \"above\" or \"from\". Otherwise null.
  - max: the number after \"less than\", \"at most\", \"below\" or \"to\". Otherwise null.
The measures are:
  - revenue: in millions of kroner. One billion is 1000.
  - margin: operating margin (EBIT margin) in percent. \"Profitable\" is a min of 0 and no max.
  - growth: yearly growth of revenue in percent. \"Growing\" is a min of 0 and no max.
  - margin_change: change of the operating margin in percentage points.
  - return_on_capital: in percent.
  - asset_intensity: fixed assets as a percentage of revenue.
  - equity_ratio: in percent.
  - cash_share: cash as a percentage of total assets.
  - age: in years since the company was founded.
  - employees: number of employees.
- not_covered: conditions of the thesis that no field above can hold, copied exactly from the thesis. Empty if there is \
none. Examples: family-owned, recurring revenue, EBITDA above 20 million, strong management, low customer concentration.

Example. Thesis: \"Family-owned hair salons in Innlandet, profitable, with sales above 40 million and fewer than 90 \
employees.\"
Answer: {\"about\": \"hair salons\", \"sectors\": [\"repair\"], \
\"counties\": [\"Innlandet\"], \"limits\": [{\"condition\": \"profitable\", \"measure\": \"margin\", \"min\": 0, \"max\": null}, \
{\"condition\": \"sales above 40 million\", \"measure\": \"revenue\", \"min\": 40, \"max\": null}, {\"condition\": \"fewer than \
90 employees\", \"measure\": \"employees\", \"min\": null, \"max\": 90}], \"not_covered\": [\"Family-owned\"]}";

/// The measures that can be negative, so that a limit of zero says something.
const BELOW_ZERO: [&str; 5] = [
    "margin",
    "growth",
    "margin_change",
    "return_on_capital",
    "equity_ratio",
];

/// Lets a model read a thesis, and keeps only the limits that the thesis states.
pub async fn read(client: &Client, thesis: &str) -> Result<Reading> {
    // Many servers force the answer into the schema without showing it to the model.
    let names: Vec<String> = Sector::ALL
        .iter()
        .map(|s| format!("{} ({})", json!(s).as_str().unwrap_or_default(), s.label()))
        .collect();
    let task = format!("{TASK}\n\nThe sectors are: {}.", names.join(", "));
    Ok(check(client.answer(&task, thesis, schema()).await?, thesis))
}

#[derive(Debug, Deserialize)]
struct Answer {
    about: String,
    sectors: Vec<Sector>,
    counties: Vec<String>,
    limits: Vec<Limit>,
    not_covered: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct Limit {
    condition: String,
    measure: String,
    min: Option<f64>,
    max: Option<f64>,
}

fn range_ids() -> impl Iterator<Item = &'static str> {
    MEASURES.iter().map(|m| m.id).chain([EMPLOYEES])
}

/// The limits on the length stop a small model that repeats itself.
fn schema() -> Value {
    let counties: Vec<&str> = COUNTIES.iter().map(|(_, name)| *name).collect();
    let one_of = |names: Value| json!({ "type": "string", "enum": names });
    json!({
        "type": "object",
        "required": ["about", "sectors", "counties", "limits", "not_covered"],
        "additionalProperties": false,
        "properties": {
            "about": { "type": "string" },
            "sectors": { "type": "array", "maxItems": 6, "items": one_of(json!(Sector::ALL)) },
            "counties": { "type": "array", "maxItems": COUNTIES.len(), "items": one_of(json!(counties)) },
            "limits": { "type": "array", "maxItems": 8, "items": {
                "type": "object",
                "required": ["condition", "measure", "min", "max"],
                "additionalProperties": false,
                "properties": {
                    "condition": { "type": "string" },
                    "measure": one_of(json!(range_ids().collect::<Vec<_>>())),
                    "min": { "type": ["number", "null"] },
                    "max": { "type": ["number", "null"] },
                },
            } },
            "not_covered": { "type": "array", "maxItems": 6, "items": { "type": "string" } },
        },
    })
}

fn check(answer: Answer, thesis: &str) -> Reading {
    let quotes = |words: &str| plain(thesis).contains(&plain(words));
    let mut not_covered = answer.not_covered;
    not_covered.retain(|words| quotes(words));
    let mut reading = Reading {
        not_covered,
        ..Reading::default()
    };
    reading.screen.about = answer.about.trim().to_owned();
    reading.screen.sectors = answer.sectors;
    reading.screen.sectors.sort();
    reading.screen.sectors.dedup();
    reading.screen.counties = COUNTIES
        .iter()
        .filter(|(_, name)| answer.counties.iter().any(|c| c == name))
        .map(|(number, _)| (*number).to_owned())
        .collect();
    for limit in answer.limits {
        // Investors often ask for EBITDA. The register doesn't have it, and a model likes to offer another number.
        if limit.condition.to_lowercase().contains("ebitda") {
            if quotes(&limit.condition) && !reading.not_covered.contains(&limit.condition) {
                reading.not_covered.push(limit.condition);
            }
            continue;
        }
        // Models forget to turn 2 billion into 2000 million.
        let in_billions = ["billion", "milliard", "miljard", " bn"]
            .iter()
            .any(|word| limit.condition.to_lowercase().contains(word));
        let mut keep = |value: Option<f64>| {
            let mut value = value?;
            if limit.measure == "revenue" && in_billions && value < 100.0 {
                value *= 1000.0;
            }
            let is_stated = if value == 0.0 {
                // Zero stands for words such as profitable.
                BELOW_ZERO.contains(&limit.measure.as_str()) && quotes(&limit.condition)
            } else {
                // 1500 can be stated as 1.5 billion.
                let states = |text| states(text, value.abs()) || states(text, value.abs() / 1000.0);
                states(thesis) && states(&limit.condition)
            };
            if !is_stated {
                reading.dropped.push(format!("{} {value}", limit.measure));
            }
            is_stated.then_some(value)
        };
        let (min, max) = (keep(limit.min), keep(limit.max));
        if min.is_some() || max.is_some() {
            let range = reading.screen.ranges.entry(limit.measure).or_default();
            range.min = range.min.or(min);
            range.max = range.max.or(max);
        }
    }
    reading
}

/// Lower case words with one space between them, so that a quote is found again.
fn plain(text: &str) -> String {
    let words = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    words
        .trim_matches(|c: char| c.is_ascii_punctuation() && c != '%')
        .to_owned()
}

/// Whether a text has this number, as 1500, 1,500 or 1 500, or as 1.5 or 1,5.
fn states(text: &str, number: f64) -> bool {
    let plain = number.to_string();
    let mut forms = vec![plain.replace('.', ","), plain.clone()];
    if plain.len() > 3 && !plain.contains('.') {
        let (thousands, rest) = plain.split_at(plain.len() - 3);
        forms.extend([",", ".", " "].map(|separator| format!("{thousands}{separator}{rest}")));
    }
    forms.iter().any(|form| {
        text.match_indices(form.as_str())
            .any(|(at, _)| !goes_on(text[..at].chars().rev()) && !goes_on(text[at + form.len()..].chars()))
    })
}

/// Whether a number continues with these characters, as in 0 or in ,5.
fn goes_on(mut next: impl Iterator<Item = char>) -> bool {
    match next.next() {
        Some('.' | ',') => next.next().is_some_and(|c| c.is_ascii_digit()),
        first => first.is_some_and(|c| c.is_ascii_digit()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_limits_that_the_thesis_states() {
        let limit = |condition: &str, measure: &str, min, max| Limit {
            condition: condition.into(),
            measure: measure.into(),
            min,
            max,
        };
        let answer = Answer {
            about: " heating ".into(),
            sectors: vec![Sector::Wholesale, Sector::BuildingServices, Sector::Wholesale],
            counties: vec!["Vestland".into(), "Rogaland".into()],
            limits: vec![
                limit("profitable", "margin", Some(0.0), None),
                limit("sales of  100 million", "revenue", Some(100.0), None),
                limit("to 1.5 billion kroner.", "revenue", None, Some(1.5)),
                limit("growing", "growth", Some(15.0), None),
                limit("installers", "age", Some(0.0), None),
                limit("equity ratio above 30%", "equity_ratio", Some(30.0), None),
                limit("EBITDA over 20 million", "revenue", Some(20.0), None),
            ],
            not_covered: vec!["Family-owned".into(), "strong management".into()],
        };
        let thesis = "Family-owned, profitable, growing installers with sales of 100 million to 1.5 billion kroner \
                      and EBITDA over 20 million";
        let reading = check(answer, thesis);
        let range = |min, max| Range { min, max };
        assert_eq!(
            reading.screen.ranges,
            [
                ("revenue".to_owned(), range(Some(100.0), Some(1500.0))),
                ("margin".to_owned(), range(Some(0.0), None)),
            ]
            .into()
        );
        assert_eq!(reading.not_covered, ["Family-owned", "EBITDA over 20 million"]);
        assert_eq!(reading.dropped, ["growth 15", "age 0", "equity_ratio 30"]);
        assert_eq!(reading.screen.counties, ["11", "46"]);
        assert_eq!(
            reading.screen.sectors,
            [Sector::BuildingServices, Sector::Wholesale]
        );
        assert_eq!(reading.screen.about, "heating");
    }

    #[test]
    fn finds_numbers_as_people_write_them() {
        for (text, number) in [
            ("sales of 1,500 million", 1500.0),
            ("over 1,5 milliarder", 1.5),
            ("1 500 ansatte", 1500.0),
            ("100-500m.", 500.0),
            ("at least 20%.", 20.0),
        ] {
            assert!(states(text, number), "{text}");
        }
        for (text, number) in [
            ("1,500 million", 500.0),
            ("150 people", 50.0),
            ("12.5%", 12.0),
            ("none", 1.0),
        ] {
            assert!(!states(text, number), "{text}");
        }
    }

    #[test]
    fn a_missing_number_does_not_meet_a_range() {
        let company = Company::example("NO-1", "43.221", vec![]);
        let mut measures = [None; MEASURES.len()];
        measures[0] = Some(150.0);
        let snapshot = Snapshot {
            sector: company.sector,
            measures,
        };
        let screen = |id: &str| Screen {
            ranges: [(
                id.to_owned(),
                Range {
                    min: Some(100.0),
                    max: None,
                },
            )]
            .into(),
            ..Screen::default()
        };
        assert!(Screen::default().admits(&company, &snapshot));
        assert!(screen("revenue").admits(&company, &snapshot));
        assert!(!screen("growth").admits(&company, &snapshot));
        assert!(!screen("employees").admits(&company, &snapshot));
        assert!(!screen("unknown").admits(&company, &snapshot));
    }
}
