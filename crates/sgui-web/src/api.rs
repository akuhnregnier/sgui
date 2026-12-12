//! The ONLY place that touches persistence and LLM transport.
//! Today: localStorage + direct OpenAI-compatible fetch. Later: swap for `/api/*` on the native server.
use gloo_net::http::Request;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sgui_core::Params;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LlmSettings {
    /// Full chat-completions URL, or a base URL ending in `/v1`.
    pub endpoint: String,
    pub key: String,
    pub model: String,
}

impl Default for LlmSettings {
    fn default() -> Self {
        LlmSettings {
            endpoint: "http://localhost:11434/v1".into(),
            key: String::new(),
            model: "llama3.1".into(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub llm: LlmSettings,
    /// "auto" | "light" | "dark"
    pub theme: String,
    pub variant: Option<usize>,
    pub graph: String,
    pub params: Option<Params>,
}

const KEY: &str = "sgui.settings";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub fn load_settings() -> Settings {
    let mut s: Settings = storage()
        .and_then(|st| st.get_item(KEY).ok().flatten())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if s.theme.is_empty() {
        s.theme = "auto".into();
    }
    s
}

pub fn save_settings(s: &Settings) {
    if let (Some(st), Ok(t)) = (storage(), serde_json::to_string(s)) {
        let _ = st.set_item(KEY, &t);
    }
}

pub async fn fetch_text(url: &str) -> Result<String, String> {
    let r = Request::get(url).send().await.map_err(|e| e.to_string())?;
    if !r.ok() {
        return Err(format!("{url}: HTTP {}", r.status()));
    }
    r.text().await.map_err(|e| e.to_string())
}

/// One chat completion; returns the assistant message text.
pub async fn llm_complete(s: &LlmSettings, system: &str, user: &str) -> Result<String, String> {
    let url = if s.endpoint.ends_with("/chat/completions") {
        s.endpoint.clone()
    } else {
        format!("{}/chat/completions", s.endpoint.trim_end_matches('/'))
    };
    let body = json!({"model": s.model, "temperature": 0,
        "messages": [{"role":"system","content":system},{"role":"user","content":user}]});
    let mut req = Request::post(&url);
    if !s.key.is_empty() {
        req = req.header("Authorization", &format!("Bearer {}", s.key));
    }
    let r = req
        .json(&body)
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !r.ok() {
        return Err(format!("LLM HTTP {}", r.status()));
    }
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    v["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "no content in LLM reply".into())
}
