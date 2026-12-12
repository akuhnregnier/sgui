//! Full validation of a specgraph directory: the JSON Schemas ([`crate::schema`]) on `graph.json`, every node
//! file and the optional `graph.index.json` / `manifest.lock.json`, then the integrity checks
//! ([`crate::check`]). This is what `sgui check` and `sgui serve --require-graph` run.
use crate::check::{self, Issue, Report};
use crate::schema::{self, Kind};
use serde_json::Value;
use std::path::Path;

/// `graph` is `graph.json` itself or a directory holding it (or holding `specgraph/graph.json`).
pub fn validate_dir(graph: &Path, strict: bool) -> Result<Report, String> {
    let graph_json = if graph.is_dir() {
        crate::specdir::find_graph_dir(graph)?.join("graph.json")
    } else {
        graph.to_path_buf()
    };
    let dir = graph_json.parent().unwrap_or(Path::new("."));
    let mut report = check::check_dir(&graph_json, strict)?;
    let read = |p: &Path| -> Option<Value> { serde_json::from_slice(&std::fs::read(p).ok()?).ok() };
    let mut schema_issue = |node: &str, what: &str, errs: Vec<String>| {
        for e in errs {
            report.errors.push(Issue {
                code: "schema",
                node: node.to_owned(),
                target: None,
                message: format!("{what}: {e}"),
            });
        }
    };
    let index = read(&graph_json).ok_or_else(|| format!("{}: not valid JSON", graph_json.display()))?;
    if let Err(e) = schema::validate(Kind::Graph, &index) {
        schema_issue("", "graph.json", e);
    }
    for r in index.get("nodes").and_then(Value::as_array).into_iter().flatten() {
        let (Some(id), Some(rel)) = (
            r.get("id").and_then(Value::as_str),
            r.get("path").and_then(Value::as_str),
        ) else {
            continue;
        };
        // Escaping paths are the schema's business; never read outside the graph directory.
        if rel.contains("..") || Path::new(rel).is_absolute() {
            continue;
        }
        if let Some(node) = read(&dir.join(rel)) {
            if let Err(e) = schema::validate(Kind::Node, &node) {
                schema_issue(id, rel, e);
            }
        }
    }
    for (file, kind) in [
        ("graph.index.json", Kind::GraphIndex),
        ("manifest.lock.json", Kind::ManifestLock),
    ] {
        if let Some(doc) = read(&dir.join(file)) {
            if let Err(e) = schema::validate(kind, &doc) {
                schema_issue("", file, e);
            }
        }
    }
    Ok(report)
}
