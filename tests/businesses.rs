//! How well a few words about a business find the companies that do it. Needs a model server and the
//! downloaded companies with their vectors, so it runs on request:
//! `cargo test --test businesses -- --ignored --nocapture`

use std::collections::BTreeMap;
use std::path::Path;

use clap::Parser;
use scout::app::CLOSE;
use scout::model::{Client, Server};
use scout::{universe, vectors};
use serde::Deserialize;

#[derive(Deserialize)]
struct Businesses {
    codes: BTreeMap<String, String>,
}

#[derive(Parser)]
struct Settings {
    #[command(flatten)]
    server: Server,
    #[arg(long, env = "SCOUT_DATA", default_value = "data")]
    data: String,
}

/// How good one search is, from 0 to 1.
struct Quality {
    average_precision: f64,
    /// Of the companies that are close enough for a longlist, the share with the right code.
    right: f64,
    /// Of the companies with the right code, the share that is close enough for a longlist.
    kept: f64,
}

fn search(query: &[f32], companies: &[(&[f32], bool)]) -> Quality {
    let mut found: Vec<(f32, bool)> = companies
        .iter()
        .map(|&(vector, is_right)| (vectors::similarity(query, vector), is_right))
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let close = found.partition_point(|&(fit, _)| fit >= found[0].0 * CLOSE);
    let right_and_close = found[..close].iter().filter(|f| f.1).count() as f64;
    let (mut right, mut precisions) = (0.0, 0.0);
    for (at, _) in found.iter().enumerate().filter(|(_, f)| f.1) {
        right += 1.0;
        precisions += right / (at + 1) as f64;
    }
    Quality {
        average_precision: precisions / right,
        right: right_and_close / close as f64,
        kept: right_and_close / right,
    }
}

#[tokio::test]
#[ignore = "needs a model server and the downloaded companies"]
async fn finds_companies_by_what_they_do() {
    let wanted: Businesses = toml::from_str(include_str!("businesses.toml")).unwrap();
    let settings = Settings::parse_from(["test"]);
    let database = Path::new(&settings.data).join("scout.sqlite");
    let universe = universe::load(&database).unwrap();
    let db = rusqlite::Connection::open(&database).unwrap();
    let vectors = vectors::load(&db, &settings.server.embedding_model).unwrap();
    let client = Client::new(settings.server).unwrap();

    let (mut once, mut twice) = (Vec::new(), Vec::new());
    println!("Average precision of a search that looks once and one that looks twice:");
    for (code, words) in &wanted.codes {
        let companies: Vec<(&[f32], bool)> = universe
            .iter()
            .filter_map(|c| Some((vectors.get(&c.id)?.as_slice(), c.industry.starts_with(code))))
            .collect();
        let query = client.embed(&[vectors::query(words)]).await.unwrap().remove(0);
        let refined = vectors::refine(&query, companies.iter().map(|c| c.0));
        let (a, b) = (search(&query, &companies), search(&refined, &companies));
        println!(
            "{:.2}  {:.2}  {words} ({code})",
            a.average_precision, b.average_precision
        );
        once.push(a);
        twice.push(b);
    }
    let mean = |all: &[Quality], of: fn(&Quality) -> f64| all.iter().map(of).sum::<f64>() / all.len() as f64;
    for (name, all) in [("once", &once), ("twice", &twice)] {
        println!(
            "{name}: average precision {:.2}, {:.0}% of the companies kept are right, {:.0}% of the right ones are kept",
            mean(all, |q| q.average_precision),
            mean(all, |q| q.right) * 100.0,
            mean(all, |q| q.kept) * 100.0
        );
    }
    assert!(mean(&twice, |q| q.average_precision) > mean(&once, |q| q.average_precision));
}
