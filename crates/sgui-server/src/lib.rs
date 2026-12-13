//! sgui backend: layered config files, LLM provider proxy, static assets.
pub mod config;
pub mod llm;

use axum::http::{header::CACHE_CONTROL, HeaderValue};
use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use config::{Entry, Paths, Scope};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sgui_core::specdir;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

type Shared = State<Arc<Paths>>;
type Reply<T> = Result<Json<T>, (StatusCode, Json<Value>)>;

fn err(code: StatusCode, e: impl ToString) -> (StatusCode, Json<Value>) {
    (code, Json(json!({"error": e.to_string()})))
}

fn view(paths: &Paths) -> Reply<Value> {
    let entries: Vec<Entry> = config::effective(paths).map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(json!({
        "settings": config::masked(entries),
        "files": {"global": paths.global, "project": paths.project},
    })))
}

#[derive(Deserialize)]
struct Put {
    scope: Scope,
    values: Map<String, Value>,
}

async fn put_config(State(p): Shared, Json(b): Json<Put>) -> Reply<Value> {
    config::update(&p, b.scope, b.values).map_err(|e| err(StatusCode::BAD_REQUEST, e))?;
    view(&p)
}

#[derive(Deserialize)]
struct Ask {
    system: String,
    #[serde(default)]
    user: String,
    /// Optional multi-turn conversation (alternating user/assistant); replaces `user` when present.
    #[serde(default)]
    messages: Vec<llm::Turn>,
}

async fn llm(State(p): Shared, Json(a): Json<Ask>) -> Reply<Value> {
    let entries = config::effective(&p).map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let provider = llm::resolve(&config::values(&entries), &|k| {
        std::env::var(k).ok().filter(|v| !v.is_empty())
    })
    .map_err(|e| err(StatusCode::BAD_REQUEST, e))?;
    let turns = if a.messages.is_empty() {
        vec![llm::Turn {
            role: "user".into(),
            content: a.user,
        }]
    } else {
        a.messages
    };
    let text = llm::complete(&provider, &a.system, &turns)
        .await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!({ "text": text, "model": provider.model })))
}

/// Split the `serve` argument into (project dir for `.sgui/config.toml`, specgraph dir if any).
/// The arg may be a repo root (has `specgraph/graph.json`; config at `<root>/.sgui`) or the graph dir
/// itself (has `graph.json`; config at its parent when it is named `specgraph`, else inside it).
pub fn resolve_project(arg: &Path) -> (PathBuf, Option<PathBuf>) {
    match specdir::find_graph_dir(arg) {
        Ok(g) if g == arg && arg.file_name().is_some_and(|n| n == "specgraph") => {
            let parent = arg
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            (parent.to_path_buf(), Some(g))
        }
        Ok(g) => (arg.to_path_buf(), Some(g)),
        Err(_) => (arg.to_path_buf(), None),
    }
}

/// `GET /api/graph`: the specgraph flattened into the bundle format, re-read on every request (live edits).
async fn graph(State(s): State<Arc<AppState>>) -> Reply<Value> {
    let dir = s.graph.as_ref().ok_or_else(|| {
        err(
            StatusCode::NOT_FOUND,
            "no specgraph configured (pass a specgraph dir to `sgui serve`)",
        )
    })?;
    specdir::bundle_from_dir(dir)
        .map(Json)
        .map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// `assets`: directory of the trunk-built app to serve at `/`.
pub fn router(paths: Paths, assets: PathBuf) -> Router {
    router_with_graph(paths, assets, None)
}

/// Like [`router`], plus `/api/graph` serving the specgraph dir `graph` (see [`resolve_project`]).
pub fn router_with_graph(paths: Paths, assets: PathBuf, graph: Option<PathBuf>) -> Router {
    let graph_route = Router::new()
        .route("/api/graph", get(self::graph))
        .with_state(Arc::new(AppState { graph }));
    Router::new()
        .route(
            "/api/config",
            get(|State(p): Shared| async move { view(&p) }).put(put_config),
        )
        .route("/api/llm", post(llm))
        .fallback_service(ServeDir::new(assets))
        .with_state(Arc::new(paths))
        .merge(graph_route)
        // A rebuilt viewer must never be shadowed by a heuristically cached index.html / wasm in the browser.
        .layer(SetResponseHeaderLayer::overriding(
            CACHE_CONTROL,
            HeaderValue::from_static("no-cache"),
        ))
}

struct AppState {
    graph: Option<PathBuf>,
}
