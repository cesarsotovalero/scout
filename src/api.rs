//! The HTTP API, and the web interface when it has been built.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

use crate::app::App;
use crate::model::Client;
use crate::rank::MEASURES;
use crate::screen::{self, COUNTIES, Screen};
use crate::sector::Sector;
use crate::vectors;

struct Shared {
    app: App,
    model: Client,
}

type Scout = State<Arc<Shared>>;

/// Longest thesis that is read. A page of text has about 3,000 characters.
const MAX_THESIS: usize = 10_000;

pub fn router(app: App, model: Client, web: Option<&Path>) -> Router {
    let api = Router::new()
        .route("/about", get(about))
        .route("/thesis", post(thesis))
        .route("/longlist", post(longlist))
        .route("/companies", get(search))
        .route("/companies/{id}", get(company))
        .route("/companies/{id}/similar", get(similar))
        .route("/backtest", get(backtest))
        .fallback(|| async { Refusal::NotFound })
        .with_state(Arc::new(Shared { app, model }));
    let mut router = Router::new().nest("/api", api);
    if let Some(dir) = web {
        // The interface handles its own paths, so unknown ones get the start page.
        router = router.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html"))));
    }
    router
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
}

enum Refusal {
    NotFound,
    TooLong,
    /// The model server is not running, or gave no usable answer.
    Model(anyhow::Error),
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::NotFound => (StatusCode::NOT_FOUND, "not found".to_owned()),
            Self::TooLong => (
                StatusCode::PAYLOAD_TOO_LARGE,
                format!("a thesis can have {MAX_THESIS} characters"),
            ),
            Self::Model(error) => {
                tracing::warn!("{error:#}");
                (StatusCode::BAD_GATEWAY, format!("{error:#}"))
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

async fn about(State(s): Scout) -> Json<Value> {
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "as_of": s.app.as_of,
        "sector_by_rank": s.app.sectors().map(|x| x as usize).collect::<Vec<_>>(),
        "embedded": s.app.embedded(),
        "measures": MEASURES,
        "sectors": Sector::ALL.iter().map(|x| json!({ "id": x, "label": x.label() })).collect::<Vec<_>>(),
        "counties": COUNTIES.iter().map(|(id, label)| json!({ "id": id, "label": label })).collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
struct Thesis {
    text: String,
}

async fn thesis(State(s): Scout, Json(t): Json<Thesis>) -> Result<Json<screen::Reading>, Refusal> {
    if t.text.chars().count() > MAX_THESIS {
        return Err(Refusal::TooLong);
    }
    screen::read(&s.model, &t.text)
        .await
        .map(Json)
        .map_err(Refusal::Model)
}

async fn longlist(State(s): Scout, Json(screen): Json<Screen>) -> Result<Response, Refusal> {
    let about = match screen.about.trim() {
        "" => None,
        text => {
            let vectors = s
                .model
                .embed(&[vectors::query(text)])
                .await
                .map_err(Refusal::Model)?;
            vectors.into_iter().next()
        }
    };
    Ok(Json(s.app.longlist(&screen, about.as_deref())).into_response())
}

#[derive(Deserialize)]
struct Search {
    q: String,
}

async fn search(State(s): Scout, Query(search): Query<Search>) -> Response {
    Json(s.app.search(&search.q)).into_response()
}

async fn company(State(s): Scout, UrlPath(id): UrlPath<String>) -> Result<Response, Refusal> {
    found(s.app.company(&id))
}

#[derive(Deserialize)]
struct Similar {
    #[serde(default)]
    add_ons: bool,
}

async fn similar(
    State(s): Scout,
    UrlPath(id): UrlPath<String>,
    Query(q): Query<Similar>,
) -> Result<Response, Refusal> {
    found(s.app.similar(&id, q.add_ons))
}

fn found(answer: Option<impl Serialize>) -> Result<Response, Refusal> {
    answer.map(|a| Json(a).into_response()).ok_or(Refusal::NotFound)
}

async fn backtest(State(s): Scout) -> Response {
    Json(&s.app.report).into_response()
}
