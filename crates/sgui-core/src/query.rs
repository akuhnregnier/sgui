//! Graph queries mirroring the upstream specgraph MCP read tools, kept edge-name agnostic.
//!
//! Upstream (oco-adam/specgraph `packages/mcp/src/graph/query.ts`):
//! `listDependenciesFull` (transitive `depends_on` BFS keeping the minimal depth),
//! `getGroupSubgraph` (transitive `contains` closure), `searchNodes`.
use crate::model::Graph;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Which way to follow edges.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Source to target (e.g. dependencies of a `depends_on` source).
    #[default]
    Out,
    /// Target to source (inverse edges, e.g. dependents).
    In,
    Both,
}

/// Minimal hop count from `start` (0 for `start` itself) over edges whose type is in `types`
/// (empty = all). `None` = unreachable. `max_depth` bounds the search.
pub fn reach_depths(
    g: &Graph,
    start: usize,
    types: &[String],
    dir: Direction,
    max_depth: Option<usize>,
) -> Vec<Option<usize>> {
    let n = g.nodes.len();
    let mut depth = vec![None; n];
    if start >= n {
        return depth;
    }
    let (mut out, mut inc) = (vec![vec![]; n], vec![vec![]; n]);
    for e in g.edges.iter().filter(|e| types.is_empty() || types.contains(&e.ty)) {
        out[e.from].push(e.to);
        inc[e.to].push(e.from);
    }
    depth[start] = Some(0);
    let mut q = VecDeque::from([start]);
    while let Some(u) = q.pop_front() {
        let d = depth[u].unwrap();
        if max_depth.is_some_and(|m| d >= m) {
            continue;
        }
        let next = match dir {
            Direction::Out => out[u].clone(),
            Direction::In => inc[u].clone(),
            Direction::Both => out[u].iter().chain(&inc[u]).copied().collect(),
        };
        for v in next {
            if depth[v].is_none() {
                depth[v] = Some(d + 1);
                q.push_back(v);
            }
        }
    }
    depth
}

/// Nodes reachable from `start` over `types` in direction `dir` (excluding `start`), as
/// `(index, depth)` sorted by depth then id (upstream `list_dependencies_full` ordering).
pub fn reachable(
    g: &Graph,
    start: usize,
    types: &[String],
    dir: Direction,
    max_depth: Option<usize>,
) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = reach_depths(g, start, types, dir, max_depth)
        .into_iter()
        .enumerate()
        .filter_map(|(i, d)| d.filter(|_| i != start).map(|d| (i, d)))
        .collect();
    v.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| g.nodes[a.0].id.cmp(&g.nodes[b.0].id)));
    v
}

/// Group subgraph: `group` plus its transitive `contains` closure (upstream `get_group_subgraph`;
/// the group node itself is first). Containment edge type comes from `g.rules.contains`.
pub fn group_subgraph(g: &Graph, group: usize) -> Vec<usize> {
    let c = &g.rules.contains;
    if c.is_empty() {
        return vec![group];
    }
    let mut v: Vec<usize> = reach_depths(g, group, std::slice::from_ref(c), Direction::Out, None)
        .into_iter()
        .enumerate()
        .filter_map(|(i, d)| d.map(|_| i))
        .collect();
    v.sort_unstable();
    v
}

/// Upstream `search_nodes` semantics: trimmed, case-insensitive substring over id, title,
/// description, expectation, statement, verification (strings or string arrays) and
/// `metadata.{rationale,notes,owner,tags,rejected_alternatives[].{title,reason}}`.
/// An empty query matches nothing.
pub fn search_text(node: &crate::model::Node, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return false;
    }
    let s = |v: Option<&serde_json::Value>| -> String {
        match v {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Array(a)) => {
                a.iter().map(|x| x.as_str().unwrap_or("")).collect::<Vec<_>>().join(" ")
            }
            _ => String::new(),
        }
    };
    let d = &node.data;
    let mut parts = vec![node.id.clone()];
    for f in ["title", "description", "expectation", "statement", "verification"] {
        parts.push(s(d.get(f)));
    }
    if let Some(m) = d.get("metadata").filter(|m| m.is_object()) {
        for f in ["rationale", "notes", "owner", "tags"] {
            parts.push(s(m.get(f)));
        }
        for alt in m
            .get("rejected_alternatives")
            .and_then(|a| a.as_array())
            .into_iter()
            .flatten()
        {
            if alt.is_object() {
                parts.push(format!("{} {}", s(alt.get("title")), s(alt.get("reason"))));
            }
        }
    }
    parts.join(" ").to_lowercase().contains(&q)
}
