//! How well a model turns a written thesis into a screen. Needs a model server, so it runs on request:
//! `cargo test --test theses -- --ignored --nocapture`

use std::collections::BTreeMap;
use std::time::Instant;

use clap::Parser;
use scout::model::{Client, Server};
use scout::screen::{COUNTIES, Range, read};
use scout::sector::Sector;
use serde::Deserialize;

#[derive(Deserialize)]
struct Theses {
    thesis: Vec<Thesis>,
}

#[derive(Deserialize)]
struct Thesis {
    text: String,
    #[serde(default)]
    sectors: Vec<Sector>,
    #[serde(default)]
    counties: Vec<String>,
    #[serde(default)]
    ranges: BTreeMap<String, Range>,
    #[serde(default)]
    by_hand: usize,
}

/// Takes the address and the models from the environment, like the program does.
#[derive(Parser)]
struct Settings {
    #[command(flatten)]
    server: Server,
}

#[tokio::test]
#[ignore = "needs a model server"]
async fn reads_theses_like_a_careful_person() {
    let theses: Theses = toml::from_str(include_str!("theses.toml")).unwrap();
    let client = Client::new(Settings::parse_from(["test"]).server).unwrap();
    let total = theses.thesis.len();
    let mut right = BTreeMap::from([("ranges", 0), ("counties", 0), ("sectors", 0), ("by hand", 0)]);
    let mut all_right = 0;
    let started = Instant::now();
    for t in &theses.thesis {
        let reading = match read(&client, &t.text).await {
            Ok(reading) => reading,
            Err(error) => {
                println!("{}\n  no answer: {error:#}", t.text);
                continue;
            }
        };
        let s = &reading.screen;
        let counties: Vec<&str> = COUNTIES
            .iter()
            .filter(|(id, _)| s.counties.iter().any(|c| c == id))
            .map(|(_, name)| *name)
            .collect();
        let mut wanted: Vec<&str> = t.counties.iter().map(String::as_str).collect();
        wanted.sort_by_key(|name| COUNTIES.iter().position(|(_, n)| n == name));
        let checks = [
            (
                "ranges",
                s.ranges == t.ranges,
                format!("{:?}, dropped {:?}", s.ranges, reading.dropped),
            ),
            ("counties", counties == wanted, format!("{counties:?}")),
            (
                "sectors",
                t.sectors.iter().all(|x| s.sectors.contains(x)),
                format!("{:?}", s.sectors),
            ),
            (
                "by hand",
                reading.not_covered.len() == t.by_hand,
                format!("{:?}", reading.not_covered),
            ),
        ];
        println!("{}\n  about: {}", t.text, s.about);
        for (field, is_right, got) in &checks {
            if *is_right {
                *right.get_mut(field).unwrap() += 1;
            } else {
                println!("  {field}: {got}");
            }
        }
        all_right += usize::from(checks[..3].iter().all(|(_, is_right, _)| *is_right));
    }
    println!(
        "\nOf {total} theses, {:.0} s each:",
        started.elapsed().as_secs_f64() / total as f64
    );
    for (field, count) in &right {
        println!("  {field}: {count} right");
    }
    println!("  ranges, counties and sectors: {all_right} right");
    assert!(
        right["ranges"] * 10 >= total * 8,
        "fewer than 80% of the ranges are right"
    );
}
