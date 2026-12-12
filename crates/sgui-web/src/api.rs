//! The ONLY place that talks to the backend (`sgui serve`): `/api/config`, `/api/llm`, plus plain file fetch.
//! No persistence or sample data lives in the browser.
use gloo_net::http::Request;
use serde::Deserialize;
use serde_json::{json, Value};
use sgui_core::nl_filter::{Msg, Role};

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Setting {
    pub key: String,
    pub value: Value,
    /// "default" | "global" | "project"
    pub origin: String,
}

#[derive(Deserialize)]
struct ConfigReply {
    settings: Vec<Setting>,
}

async fn json_reply<T: for<'de> Deserialize<'de>>(r: gloo_net::http::Response) -> Result<T, String> {
    if !r.ok() {
        let status = r.status();
        let msg = r
            .json::<Value>()
            .await
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_owned));
        return Err(msg.unwrap_or_else(|| format!("HTTP {status}")));
    }
    r.json().await.map_err(|e| e.to_string())
}

/// Effective settings with origin. Err when there is no backend (e.g. a static dev server).
pub async fn get_config() -> Result<Vec<Setting>, String> {
    let r = Request::get("/api/config").send().await.map_err(|e| e.to_string())?;
    json_reply::<ConfigReply>(r).await.map(|c| c.settings)
}

/// Persist `values` (key -> scalar, null removes) into `scope` ("project" | "global"); returns the new effective view.
pub async fn put_config(scope: &str, values: Value) -> Result<Vec<Setting>, String> {
    let r = Request::put("/api/config")
        .json(&json!({"scope": scope, "values": values}))
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    json_reply::<ConfigReply>(r).await.map(|c| c.settings)
}

pub async fn fetch_text(url: &str) -> Result<String, String> {
    let r = Request::get(url).send().await.map_err(|e| e.to_string())?;
    if !r.ok() {
        return Err(format!("{url}: HTTP {}", r.status()));
    }
    r.text().await.map_err(|e| e.to_string())
}

/// The specgraph the server was started with (`sgui serve <dir>`), flattened. `Ok(None)` = none configured.
pub async fn get_graph() -> Result<Option<String>, String> {
    let r = Request::get("/api/graph").send().await.map_err(|e| e.to_string())?;
    if r.status() == 404 {
        return Ok(None);
    }
    if !r.ok() {
        let e = json_reply::<Value>(r).await.err().unwrap_or_default();
        return Err(format!("/api/graph: {e}"));
    }
    r.text().await.map(Some).map_err(|e| e.to_string())
}

/// One completion through the server's configured provider; returns (assistant text, model name).
/// `messages` alternate user/assistant and end with a user message.
pub async fn llm_complete(system: &str, messages: &[Msg]) -> Result<(String, String), String> {
    let msgs: Vec<Value> = messages
        .iter()
        .map(|m| {
            let role = match m.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            json!({"role": role, "content": m.content})
        })
        .collect();
    let r = Request::post("/api/llm")
        .json(&json!({"system": system, "messages": msgs}))
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    json_reply::<Value>(r).await.and_then(|v| {
        let text = v["text"].as_str().ok_or("no text in reply")?.to_owned();
        Ok((text, v["model"].as_str().unwrap_or_default().to_owned()))
    })
}
