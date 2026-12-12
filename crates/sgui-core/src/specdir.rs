//! Read a specgraph directory (`graph.json` index + node files) into the flattened bundle the loader takes.
//! Mirrors upstream `loadGraphFromDisk` (packages/mcp/src/graph/loader.ts): ids unique and non-empty, `path`
//! required, paths must stay inside the graph dir, node file id must equal the index id.
use serde_json::{json, Map, Value};
use std::path::{Component, Path, PathBuf};

/// `dir` is either the directory holding `graph.json` or a repo root holding `specgraph/graph.json`.
pub fn find_graph_dir(dir: &Path) -> Result<PathBuf, String> {
    for cand in [dir.to_path_buf(), dir.join("specgraph")] {
        if cand.join("graph.json").is_file() {
            return Ok(cand);
        }
    }
    Err(format!(
        "{} is not a specgraph: expected graph.json here or in specgraph/",
        dir.display()
    ))
}

fn read_json(p: &Path) -> Result<Value, String> {
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
}

/// Flatten into `{graph: <graph.json>, nodes: {ID: node}}`.
pub fn bundle_from_dir(dir: &Path) -> Result<Value, String> {
    let dir = find_graph_dir(dir)?;
    let graph = read_json(&dir.join("graph.json"))?;
    let refs = graph
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or("Invalid graph index: nodes must be an array")?;
    let mut nodes = Map::new();
    for r in refs {
        let id = r
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Invalid node id in graph index: {r}"))?;
        if nodes.contains_key(id) {
            return Err(format!("Duplicate node id in graph index: {id}"));
        }
        let rel = r
            .get("path")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Invalid path for node {id}"))?;
        let rel_path = Path::new(rel);
        if rel_path.is_absolute() || rel_path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(format!("Path escapes graph directory: {rel}"));
        }
        let node = read_json(&dir.join(rel_path))?;
        if node.get("id").and_then(Value::as_str) != Some(id) {
            return Err(format!(
                "Node file id mismatch: ref {id} != node {} ({rel})",
                node["id"]
            ));
        }
        nodes.insert(id.to_owned(), node);
    }
    Ok(json!({"graph": graph, "nodes": nodes}))
}
