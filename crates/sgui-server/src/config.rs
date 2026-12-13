//! Layered config: built-in defaults < global file < project file. Flat dotted keys over scalar values;
//! the files are ordinary nested TOML (`[params] link_distance = 80`).
use serde::Serialize;
use serde_json::{Map, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub type Flat = BTreeMap<String, Value>;

#[derive(Clone, Debug)]
pub struct Paths {
    pub global: PathBuf,
    pub project: PathBuf,
}

impl Paths {
    /// Global: `$SGUI_CONFIG_HOME/config.toml`, else `$XDG_CONFIG_HOME/sgui/config.toml`, else `~/.config/sgui/config.toml`.
    pub fn discover(project_dir: &Path) -> Paths {
        let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let global = if let Some(d) = env("SGUI_CONFIG_HOME") {
            d.join("config.toml")
        } else if let Some(d) = env("XDG_CONFIG_HOME") {
            d.join("sgui/config.toml")
        } else {
            env("HOME").unwrap_or_default().join(".config/sgui/config.toml")
        };
        Paths {
            global,
            project: project_dir.join(".sgui/config.toml"),
        }
    }
    fn of(&self, scope: Scope) -> &Path {
        match scope {
            Scope::Global => &self.global,
            Scope::Project => &self.project,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Global,
    Project,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Entry {
    pub key: String,
    pub value: Value,
    /// "default" | "global" | "project"
    pub origin: &'static str,
}

/// Settings every UI shows even when no file mentions them.
pub fn defaults() -> Flat {
    let mut f = Flat::new();
    f.insert("theme".into(), "auto".into());
    // Node cap applied by the viewer at load (0 = no limit).
    f.insert("view.max_nodes".into(), 1000.into());
    if let Ok(Value::Object(m)) = serde_json::to_value(sgui_core::Params::default()) {
        f.extend(m.into_iter().map(|(k, v)| (format!("params.{k}"), v)));
    }
    for k in ["provider", "kind", "base_url", "model", "api_key_env", "api_key"] {
        f.insert(format!("llm.{k}"), if k == "provider" { "ollama" } else { "" }.into());
    }
    f
}

fn flatten(prefix: &str, v: Value, out: &mut Flat) {
    match v {
        Value::Object(m) => m
            .into_iter()
            .for_each(|(k, v)| flatten(&if prefix.is_empty() { k } else { format!("{prefix}.{k}") }, v, out)),
        Value::Null => {}
        v => {
            out.insert(prefix.to_owned(), v);
        }
    }
}

fn unflatten(flat: &Flat) -> Value {
    let mut root = Map::new();
    for (k, v) in flat {
        let mut cur = &mut root;
        let mut parts = k.split('.').peekable();
        while let Some(p) = parts.next() {
            if parts.peek().is_none() {
                cur.insert(p.to_owned(), v.clone());
            } else {
                let e = cur.entry(p.to_owned()).or_insert_with(|| Value::Object(Map::new()));
                if !e.is_object() {
                    *e = Value::Object(Map::new());
                }
                cur = e.as_object_mut().expect("object");
            }
        }
    }
    Value::Object(root)
}

pub fn read(path: &Path) -> Result<Flat, String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ok(Flat::new());
    };
    let v: Value = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = Flat::new();
    flatten("", v, &mut out);
    Ok(out)
}

fn write(path: &Path, flat: &Flat) -> Result<(), String> {
    let text = toml::to_string(&unflatten(flat)).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Merge `values` into one scope's file; `null` removes a key. Masked secrets are ignored.
pub fn update(paths: &Paths, scope: Scope, values: Map<String, Value>) -> Result<(), String> {
    let mut flat = read(paths.of(scope))?;
    for (k, v) in values {
        match v {
            Value::Null => {
                flat.remove(&k);
            }
            Value::Object(_) | Value::Array(_) => return Err(format!("{k}: only scalar values")),
            Value::String(s) if is_secret(&k) && s.starts_with(MASK) => {}
            v => {
                flat.insert(k, v);
            }
        }
    }
    write(paths.of(scope), &flat)
}

/// Effective values with their origin, sorted by key.
pub fn effective(paths: &Paths) -> Result<Vec<Entry>, String> {
    let mut m: BTreeMap<String, (Value, &'static str)> =
        defaults().into_iter().map(|(k, v)| (k, (v, "default"))).collect();
    for (origin, p) in [("global", &paths.global), ("project", &paths.project)] {
        m.extend(read(p)?.into_iter().map(|(k, v)| (k, (v, origin))));
    }
    Ok(m.into_iter()
        .map(|(key, (value, origin))| Entry { key, value, origin })
        .collect())
}

pub fn values(entries: &[Entry]) -> Flat {
    entries.iter().map(|e| (e.key.clone(), e.value.clone())).collect()
}

const MASK: &str = "****";

pub fn is_secret(key: &str) -> bool {
    matches!(key.rsplit('.').next(), Some("api_key" | "key"))
}

/// What the browser may see of a secret: `****` plus the last 4 characters of long values.
pub fn mask(v: &Value) -> Value {
    match v.as_str() {
        Some(s) if !s.is_empty() => {
            let tail: String = if s.chars().count() > 8 {
                s.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect()
            } else {
                String::new()
            };
            Value::String(format!("{MASK}{tail}"))
        }
        _ => v.clone(),
    }
}

pub fn masked(mut entries: Vec<Entry>) -> Vec<Entry> {
    for e in &mut entries {
        if is_secret(&e.key) {
            e.value = mask(&e.value);
        }
    }
    entries
}
