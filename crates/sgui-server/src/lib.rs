//! sgui backend: layered config files, LLM provider proxy, static assets.
pub mod config;
pub mod llm;

use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use config::{Entry, Paths, Scope};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::{path::PathBuf, sync::Arc};
use tower_http::services::ServeDir;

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
    user: String,
}

async fn llm(State(p): Shared, Json(a): Json<Ask>) -> Reply<Value> {
    let entries = config::effective(&p).map_err(|e| err(StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let provider = llm::resolve(&config::values(&entries), &|k| {
        std::env::var(k).ok().filter(|v| !v.is_empty())
    })
    .map_err(|e| err(StatusCode::BAD_REQUEST, e))?;
    let text = llm::complete(&provider, &a.system, &a.user)
        .await
        .map_err(|e| err(StatusCode::BAD_GATEWAY, e))?;
    Ok(Json(json!({ "text": text })))
}

/// `assets`: directory of the trunk-built app to serve at `/`.
pub fn router(paths: Paths, assets: PathBuf) -> Router {
    Router::new()
        .route(
            "/api/config",
            get(|State(p): Shared| async move { view(&p) }).put(put_config),
        )
        .route("/api/llm", post(llm))
        .fallback_service(ServeDir::new(assets))
        .with_state(Arc::new(paths))
}
