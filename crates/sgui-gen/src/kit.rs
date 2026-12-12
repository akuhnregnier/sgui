//! Shared helpers: seeded rng, graph container, node constructors (port of tools/lib.js).
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub type Obj = Map<String, Value>;

/// mulberry32 with the exact uint32/int32 semantics of the JS original.
pub fn rng(seed: u32) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_add(0x6d2b_79f5);
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

pub fn sha(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// JS `s.replace(/\b[a-z]/g, upper)`.
pub fn title(s: &str) -> String {
    let mut out = String::new();
    let mut prev_word = false;
    for c in s.chars() {
        out.push(if !prev_word && c.is_ascii_lowercase() {
            c.to_ascii_uppercase()
        } else {
            c
        });
        prev_word = c.is_ascii_alphanumeric() || c == '_';
    }
    out
}

fn slug(s: &str, sep: char) -> String {
    let mut out = String::new();
    let mut in_run = false;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            in_run = false;
        } else if !in_run {
            out.push(sep);
            in_run = true;
        }
    }
    out
}
pub fn kebab(s: &str) -> String {
    slug(s, '-')
}
pub fn snake(s: &str) -> String {
    slug(s, '_')
}
pub fn pad(n: usize) -> String {
    format!("{n:02}")
}

pub fn vs(a: &[&str]) -> Value {
    Value::Array(a.iter().map(|s| json!(s)).collect())
}
pub fn vcmd(cmd: &str) -> Value {
    json!([{ "kind": "command", "command": cmd }])
}
pub fn vpol(id: &str) -> Value {
    json!([{ "kind": "policy", "ruleId": id }])
}
pub fn vobs(desc: &str) -> Value {
    json!([{ "kind": "observation", "description": desc }])
}

/// Insertion-ordered node map (JS `Map` of node objects).
#[derive(Default)]
pub struct G {
    pub nodes: Vec<Obj>,
    idx: HashMap<String, usize>,
}

impl G {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add(&mut self, o: Obj) {
        let id = o["id"].as_str().unwrap().to_string();
        assert!(!self.idx.contains_key(&id), "dup {id}");
        self.idx.insert(id, self.nodes.len());
        self.nodes.push(o);
    }
    pub fn get(&self, id: &str) -> Option<&Obj> {
        self.idx.get(id).map(|&i| &self.nodes[i])
    }
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Obj> {
        let i = *self.idx.get(id)?;
        Some(&mut self.nodes[i])
    }
    pub fn has(&self, id: &str) -> bool {
        self.idx.contains_key(id)
    }
    pub fn size(&self) -> usize {
        self.nodes.len()
    }
    /// Add edges `from --ty--> to`; empty ids and self-links are skipped, duplicates ignored.
    pub fn link<I, S>(&mut self, from: &str, ty: &str, to: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let o = self.get_mut(from).unwrap_or_else(|| panic!("no node {from}"));
        for t in to {
            let t = t.as_ref();
            if t.is_empty() || t == from {
                continue;
            }
            let links = o.entry("links").or_insert_with(|| json!({})).as_object_mut().unwrap();
            let l = links.entry(ty).or_insert_with(|| json!([])).as_array_mut().unwrap();
            if !l.iter().any(|x| x.as_str() == Some(t)) {
                l.push(json!(t));
            }
        }
    }
}

pub fn grp(ty: &str, id: &str, t: &str, description: &str) -> Obj {
    let mut o = Obj::new();
    o.insert("id".into(), json!(id));
    o.insert("type".into(), json!(ty));
    o.insert("title".into(), json!(t));
    o.insert("description".into(), json!(description));
    o
}

pub fn beh(id: &str, t: &str, expectation: &str, constraints: &[&str]) -> Obj {
    let mut o = Obj::new();
    o.insert("id".into(), json!(id));
    o.insert("type".into(), json!("behavior"));
    o.insert("title".into(), json!(t));
    o.insert("expectation".into(), json!(expectation));
    if !constraints.is_empty() {
        o.insert("constraints".into(), vs(constraints));
    }
    o.insert("verification".into(), json!(format!("npm test -- --grep {id}")));
    o
}

/// Options of a contract-shaped node (`con` in lib.js).
#[derive(Default)]
pub struct O {
    constraints: Vec<String>,
    verification: Option<Value>,
    category: Option<String>,
    severity: Option<String>,
    rationale: Option<String>,
    extra: Vec<(&'static str, Value)>,
}

pub fn o() -> O {
    O::default()
}

impl O {
    pub fn c(mut self, c: &[&str]) -> Self {
        self.constraints = c.iter().map(|s| s.to_string()).collect();
        self
    }
    pub fn cs(mut self, c: Vec<String>) -> Self {
        self.constraints = c;
        self
    }
    pub fn v(mut self, v: Value) -> Self {
        self.verification = Some(v);
        self
    }
    pub fn cat(mut self, c: &str) -> Self {
        self.category = Some(c.into());
        self
    }
    pub fn sev(mut self, s: &str) -> Self {
        self.severity = Some(s.into());
        self
    }
    pub fn why(mut self, r: &str) -> Self {
        self.rationale = Some(r.into());
        self
    }
    pub fn x(mut self, k: &'static str, v: Value) -> Self {
        self.extra.push((k, v));
        self
    }
}

pub fn con(ty: &str, id: &str, t: &str, statement: &str, opt: O) -> Obj {
    let mut o = Obj::new();
    o.insert("id".into(), json!(id));
    o.insert("type".into(), json!(ty));
    if let Some(c) = opt.category.filter(|c| !c.is_empty()) {
        o.insert("category".into(), json!(c));
    }
    if let Some(s) = opt.severity.filter(|c| !c.is_empty()) {
        o.insert("severity".into(), json!(s));
    }
    o.insert("title".into(), json!(t));
    o.insert("statement".into(), json!(statement));
    if !opt.constraints.is_empty() {
        o.insert("constraints".into(), json!(opt.constraints));
    }
    o.insert(
        "verification".into(),
        opt.verification
            .unwrap_or_else(|| json!([format!("npm test -- --grep {id}")])),
    );
    for (k, v) in opt.extra {
        o.insert(k.into(), v);
    }
    if let Some(r) = opt.rationale.filter(|r| !r.is_empty()) {
        o.insert("metadata".into(), json!({ "rationale": r }));
    }
    o
}
