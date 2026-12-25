use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use nordfilings::http::Http;
use nordfilings::lake::Lake;
use nordfilings::mapping::Mapping;
use nordfilings::store::Store;
use nordfilings::{ingest, norway};
use rusqlite::Connection;
use scout::app::{App, Longlist};
use scout::backtest::Report;
use scout::rank::MEASURES;
use scout::screen::{PLACES, Reading};
use scout::{api, backtest, model, register, screen, sweden, universe, vectors};
use tracing_subscriber::EnvFilter;

/// Deal sourcing on public accounts: from a written thesis to a ranked, explained longlist.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Folder for the database and the raw accounts.
    #[arg(long, env = "SCOUT_DATA", default_value = "data", global = true)]
    data: PathBuf,
    #[command(flatten)]
    server: model::Server,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Download Norwegian limited companies and their accounts of the last three years.
    Sync {
        /// Smallest number of employees. 20 gives about 17,000 companies and takes an hour.
        #[arg(long, default_value_t = 20)]
        min_employees: u32,
    },
    /// Read Swedish limited companies and their accounts from files that you downloaded.
    SyncSweden {
        /// Folder with bolagsverket_bulkfil.zip, scb_bulkfil.zip and weekly files of annual reports.
        folder: PathBuf,
        /// Smallest number of employees in the annual report.
        #[arg(long, default_value_t = 20)]
        min_employees: u32,
    },
    /// Turn what the companies do into vectors, for the search by thesis and by similar company.
    Embed,
    /// Read a thesis and print the longlist.
    Thesis {
        text: String,
        #[arg(long)]
        json: bool,
    },
    /// Rank the companies as of a past day, and count the deals that followed.
    Backtest {
        #[arg(long)]
        json: bool,
    },
    /// Start the web interface and the HTTP API.
    Serve {
        #[arg(long, env = "SCOUT_LISTEN", default_value = "127.0.0.1:8080")]
        listen: SocketAddr,
        /// Folder with the built web interface.
        #[arg(long, env = "SCOUT_WEB", default_value = "web/dist")]
        web: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    let database = cli.data.join("scout.sqlite");
    let mut store = Store::open(&database)?;
    let mut db = Connection::open(&database)?;
    register::create_tables(&db)?;
    match cli.command {
        Command::Sync { min_employees } => {
            let http = Http::new(concat!("scout/", env!("CARGO_PKG_VERSION")))?;
            let units = register::sync(&http, &mut db, min_employees).await?;
            let client = norway::Client {
                http: &http,
                base: norway::BASE_URL.into(),
            };
            let lake = Lake::new(cli.data.join("raw"));
            let summary = ingest::sync_norway(&client, &lake, &mut store, &Mapping::bundled(), units).await?;
            println!("{}", serde_json::to_string_pretty(&summary)?);
        }
        Command::SyncSweden {
            folder,
            min_employees,
        } => {
            let summary = sweden::sync(&folder, min_employees, &mut store, &mut db)?;
            println!("{}", serde_json::to_string_pretty(&summary)?);
        }
        Command::Embed => {
            let done = vectors::update(&mut db, &model::Client::new(cli.server)?).await?;
            println!("{done} companies embedded");
        }
        Command::Thesis { text, json } => {
            let app = App::load(&database, &cli.server.embedding_model)?;
            let client = model::Client::new(cli.server)?;
            let reading = screen::read(&client, &text).await?;
            let about = match reading.screen.about.as_str() {
                "" => None,
                about => client.embed(&[vectors::query(about)]).await?.pop(),
            };
            let list = app.longlist(&reading.screen, about.as_deref());
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &serde_json::json!({ "reading": reading, "longlist": list })
                    )?
                );
            } else {
                print_longlist(&reading, &list);
            }
        }
        Command::Backtest { json } => {
            let report = backtest::run(&universe::load(&database)?, &backtest::deals()?);
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print_report(&report);
            }
        }
        Command::Serve { listen, web } => {
            let app = App::load(&database, &cli.server.embedding_model)?;
            let web = web.join("index.html").exists().then_some(web);
            if web.is_none() {
                tracing::warn!("the web interface is not built, so only the API is served");
            }
            let router = api::router(app, model::Client::new(cli.server)?, web.as_deref());
            let listener = tokio::net::TcpListener::bind(listen).await?;
            tracing::info!("open http://{}", listener.local_addr()?);
            axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
    }
    Ok(())
}

fn print_longlist(reading: &Reading, list: &Longlist) {
    let s = &reading.screen;
    if !s.about.is_empty() {
        println!("Business: {}", s.about);
    }
    if !s.sectors.is_empty() {
        println!(
            "Sectors: {}",
            s.sectors.iter().map(|x| x.label()).collect::<Vec<_>>().join(", ")
        );
    }
    if !s.places.is_empty() {
        let names = PLACES.iter().filter(|(id, _)| s.places.iter().any(|c| c == id));
        println!(
            "Places: {}",
            names.map(|(_, name)| *name).collect::<Vec<_>>().join(", ")
        );
    }
    for (id, range) in &s.ranges {
        let label = MEASURES
            .iter()
            .find(|m| m.id == id)
            .map_or("Employees", |m| m.label);
        let limit = |v: Option<f64>| v.map_or("any".to_owned(), |v| v.to_string());
        println!("{label}: {} to {}", limit(range.min), limit(range.max));
    }
    for part in &reading.not_covered {
        println!("Check by hand: {part}");
    }
    println!("\n{} companies meet the conditions\n", list.matches.len());
    println!(
        "{:>6}  {:>4}  {:>10}  {:>7}  Company",
        "Rank", "Fit", "Revenue m", "Margin"
    );
    for row in list.rows.iter().take(25) {
        let number = |v: Option<f64>, digits: usize| v.map_or("-".to_owned(), |v| format!("{v:.digits$}"));
        println!(
            "{:>6}  {:>4}  {:>10}  {:>6}%  {}",
            row.rank,
            number(row.fit.map(f64::from), 2),
            number(row.measures[0], 0),
            number(row.measures[1], 1),
            row.name,
        );
    }
}

fn print_report(r: &Report) {
    for (what, period) in [("Fitted on", &r.training), ("Tested on", &r.test)] {
        println!(
            "{what} {} deals until {}, among {} companies ranked as of {}",
            period.deals, period.window.until, period.companies, period.window.as_of
        );
    }
    println!("Inputs chosen with the first deals: {}", r.inputs.join(", "));
    println!(
        "\n{:<24}  {:>13}  {:>7}  {:>7}  {:>8}",
        "Ranking", "AUC", "Top 100", "Top 500", "Top 1000"
    );
    for x in &r.rankings {
        let [a, b, c] = x.found;
        println!(
            "{:<24}  {:.3} ± {:.3}  {a:>7.0}  {b:>7.0}  {c:>8.0}",
            x.name, x.auc, x.auc_margin
        );
    }
    println!(
        "\n{} more deals were of companies that could not be ranked",
        r.missed.len()
    );
}
