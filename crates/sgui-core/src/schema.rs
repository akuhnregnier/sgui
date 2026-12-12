//! sgui's own JSON Schemas for the four specgraph documents (`schemas/*.schema.json`, `$id`s under
//! `https://sgui.invalid/`, which never resolves: nothing is fetched). Behaviour is pinned by the golden
//! verdicts in `tests/golden/schema.json`.
use jsonschema::Validator;
use serde_json::Value;
use std::sync::OnceLock;

/// The four document kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `graph.json`
    Graph,
    /// one node file
    Node,
    /// `graph.index.json`
    GraphIndex,
    /// `manifest.lock.json`
    ManifestLock,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Graph, Kind::Node, Kind::GraphIndex, Kind::ManifestLock];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Graph => "graph",
            Kind::Node => "node",
            Kind::GraphIndex => "graph-index",
            Kind::ManifestLock => "manifest-lock",
        }
    }
    pub fn from_name(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == s)
    }
    /// `$id` of the schema; also the value generated files put in `$schema`.
    pub fn id(self) -> String {
        format!("{BASE}{}.schema.json", self.name())
    }
    fn source(self) -> &'static str {
        match self {
            Kind::Graph => include_str!("../schemas/graph.schema.json"),
            Kind::Node => include_str!("../schemas/node.schema.json"),
            Kind::GraphIndex => include_str!("../schemas/graph-index.schema.json"),
            Kind::ManifestLock => include_str!("../schemas/manifest-lock.schema.json"),
        }
    }
}

/// Common prefix of the schema `$id`s.
pub const BASE: &str = "https://sgui.invalid/schemas/";

fn validator(kind: Kind) -> &'static Validator {
    static CELLS: [OnceLock<Validator>; 4] = [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
    CELLS[kind as usize].get_or_init(|| {
        let schema: Value = serde_json::from_str(kind.source()).expect("bundled schema is valid JSON");
        jsonschema::validator_for(&schema).expect("bundled schema compiles")
    })
}

/// `Ok` when `doc` satisfies the schema, else one message per violation (`path: problem`).
pub fn validate(kind: Kind, doc: &Value) -> Result<(), Vec<String>> {
    let errs: Vec<String> = validator(kind)
        .iter_errors(doc)
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect();
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs)
    }
}
