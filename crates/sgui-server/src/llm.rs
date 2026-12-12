//! LLM providers: resolve the effective config to a provider, build the HTTP request, parse the reply.
use crate::config::Flat;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// OpenAI chat-completions; also Ollama, OpenRouter, LM Studio, vLLM.
    OpenAi,
    Anthropic,
}

#[derive(Clone, Debug)]
pub struct Provider {
    pub kind: Kind,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
}

pub struct Request {
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Value,
}

/// (name, kind, base_url, model, api_key_env)
const PRESETS: &[(&str, &str, &str, &str, &str)] = &[
    ("ollama", "openai", "http://localhost:11434/v1", "llama3.1", ""),
    ("lmstudio", "openai", "http://localhost:1234/v1", "local-model", ""),
    ("vllm", "openai", "http://localhost:8000/v1", "default", ""),
    (
        "openai",
        "openai",
        "https://api.openai.com/v1",
        "gpt-4o-mini",
        "OPENAI_API_KEY",
    ),
    (
        "openrouter",
        "openai",
        "https://openrouter.ai/api/v1",
        "openai/gpt-4o-mini",
        "OPENROUTER_API_KEY",
    ),
    (
        "anthropic",
        "anthropic",
        "https://api.anthropic.com",
        "claude-sonnet-4-5",
        "ANTHROPIC_API_KEY",
    ),
];

/// Effective settings -> provider. Order: built-in preset, then `providers.<name>.*`, then non-empty `llm.*`.
pub fn resolve(cfg: &Flat, env: &dyn Fn(&str) -> Option<String>) -> Result<Provider, String> {
    let s = |k: &str| {
        cfg.get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let name = s("llm.provider").ok_or("llm.provider is not set")?;
    let preset = PRESETS.iter().find(|p| p.0 == name);
    let pick = |field: &str, idx: usize| {
        s(&format!("llm.{field}"))
            .or_else(|| s(&format!("providers.{name}.{field}")))
            .or_else(|| {
                preset
                    .map(|p| [p.1, p.2, p.3, p.4][idx])
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
            })
    };
    if preset.is_none() && !cfg.keys().any(|k| k.starts_with(&format!("providers.{name}."))) {
        return Err(format!("unknown provider '{name}'"));
    }
    let kind = match pick("kind", 0).as_deref() {
        Some("openai") | None => Kind::OpenAi,
        Some("anthropic") => Kind::Anthropic,
        Some(k) => return Err(format!("unknown provider kind '{k}'")),
    };
    let api_key = s("llm.api_key")
        .or_else(|| s(&format!("providers.{name}.key")))
        .or_else(|| pick("api_key_env", 3).and_then(|e| env(&e)));
    Ok(Provider {
        kind,
        base_url: pick("base_url", 1).ok_or("no base_url")?,
        model: pick("model", 2).ok_or("no model")?,
        api_key,
    })
}

/// One chat turn; `role` is `user` or `assistant`.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Turn {
    pub role: String,
    pub content: String,
}

pub fn build_request(p: &Provider, system: &str, turns: &[Turn]) -> Request {
    let turns: Vec<Value> = turns
        .iter()
        .map(|t| json!({"role": t.role, "content": t.content}))
        .collect();
    let base = p.base_url.trim_end_matches('/');
    let msgs: Vec<Value> = std::iter::once(json!({"role":"system","content":system}))
        .chain(turns.iter().cloned())
        .collect();
    match p.kind {
        Kind::OpenAi => Request {
            url: if base.ends_with("/chat/completions") {
                base.into()
            } else {
                format!("{base}/chat/completions")
            },
            headers: p
                .api_key
                .iter()
                .map(|k| ("authorization", format!("Bearer {k}")))
                .collect(),
            body: json!({"model": p.model, "temperature": 0,
                "messages": msgs}),
        },
        Kind::Anthropic => Request {
            url: if base.ends_with("/messages") {
                base.into()
            } else if base.ends_with("/v1") {
                format!("{base}/messages")
            } else {
                format!("{base}/v1/messages")
            },
            headers: p
                .api_key
                .iter()
                .map(|k| ("x-api-key", k.clone()))
                .chain([("anthropic-version", "2023-06-01".to_owned())])
                .collect(),
            body: json!({"model": p.model, "max_tokens": 1024, "temperature": 0, "system": system,
                "messages": turns}),
        },
    }
}

pub fn parse_response(kind: Kind, v: &Value) -> Result<String, String> {
    let text = match kind {
        Kind::OpenAi => v["choices"][0]["message"]["content"].as_str().map(str::to_owned),
        Kind::Anthropic => v["content"]
            .as_array()
            .map(|a| a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("")),
    };
    text.filter(|t| !t.is_empty())
        .ok_or_else(|| "no text in provider reply".into())
}

pub async fn complete(p: &Provider, system: &str, turns: &[Turn]) -> Result<String, String> {
    let req = build_request(p, system, turns);
    let mut r = reqwest::Client::new().post(&req.url).json(&req.body);
    for (k, v) in req.headers {
        r = r.header(k, v);
    }
    let resp = r.send().await.map_err(|e| format!("provider unreachable: {e}"))?;
    let status = resp.status();
    let v: Value = resp
        .json()
        .await
        .map_err(|e| format!("provider HTTP {status}: bad body ({e})"))?;
    if !status.is_success() {
        let msg = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("");
        return Err(format!("provider HTTP {status} {msg}"));
    }
    parse_response(p.kind, &v)
}
