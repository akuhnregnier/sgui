//! Graph queries used by the UI: hop distances, ancestors/descendants over chosen edge types, search index.
use nucleo_matcher::{
    pattern::{CaseMatching, Normalization, Pattern},
    Config, Matcher, Utf32Str,
};
use serde_json::Value;
use sgui_core::{Graph, Mapping};
use std::collections::VecDeque;

/// BFS hop distance from `c` over undirected edges, only through `via`-true nodes (`usize::MAX` = unreached),
/// plus BFS parents.
pub fn hops(adj: &[Vec<usize>], c: usize, via: &[bool]) -> (Vec<usize>, Vec<usize>) {
    let n = adj.len();
    let (mut depth, mut parent) = (vec![usize::MAX; n], vec![usize::MAX; n]);
    depth[c] = 0;
    let mut q = VecDeque::from([c]);
    while let Some(u) = q.pop_front() {
        for &v in adj[u].iter().filter(|&&v| via[v]) {
            if depth[v] == usize::MAX {
                depth[v] = depth[u] + 1;
                parent[v] = u;
                q.push_back(v);
            }
        }
    }
    (depth, parent)
}

/// Transitive closure from `start` along edges of `types` (`forward`: `from -> to` = descendants; else the
/// reverse = ancestors), as `(node, hops)` ordered by hops then label. An edge `A -> B` makes A an ancestor of B
/// (A contains B, A depends on B).
pub fn closure(g: &Graph, start: usize, types: &[String], forward: bool) -> Vec<(usize, usize)> {
    let mut next: Vec<Vec<usize>> = vec![vec![]; g.nodes.len()];
    for e in g.edges.iter().filter(|e| e.from != e.to && types.contains(&e.ty)) {
        if forward {
            next[e.from].push(e.to);
        } else {
            next[e.to].push(e.from);
        }
    }
    let mut seen = vec![false; g.nodes.len()];
    seen[start] = true;
    let (mut out, mut q) = (vec![], VecDeque::from([(start, 0usize)]));
    while let Some((u, d)) = q.pop_front() {
        for &v in &next[u] {
            if !seen[v] {
                seen[v] = true;
                out.push((v, d + 1));
                q.push_back((v, d + 1));
            }
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| g.nodes[a.0].label.cmp(&g.nodes[b.0].label)));
    out
}

/// Default edge types for ancestors/descendants: the mapped containment + dependency types that occur in the
/// graph, else every edge type.
pub fn default_sandwich_types(g: &Graph, m: &Mapping) -> Vec<String> {
    let all = g.edge_types();
    let want: Vec<String> = [&m.contains_edge, &m.depends_edge]
        .into_iter()
        .filter(|t| !t.is_empty() && all.contains(*t))
        .cloned()
        .collect();
    if want.is_empty() {
        all.into_iter().collect()
    } else {
        want
    }
}

/// Free text of a node for search: every top-level string field except identity/schema ones.
fn description(data: &Value, skip: &[&str]) -> String {
    let mut out = String::new();
    if let Some(o) = data.as_object() {
        for (k, v) in o {
            if k.starts_with('$') || skip.contains(&k.as_str()) {
                continue;
            }
            if let Some(s) = v.as_str() {
                out.push_str(s);
                out.push(' ');
            }
        }
    }
    out.chars().take(600).collect()
}

/// Fuzzy index: per node id, title and description; score = max of weighted field scores.
pub struct SearchIndex {
    rows: Vec<[String; 3]>,
}

pub const W_ID: u32 = 4;
pub const W_TITLE: u32 = 2;
pub const W_DESC: u32 = 1;

impl SearchIndex {
    pub fn new(g: &Graph, m: &Mapping) -> Self {
        let skip = [
            m.id_field.as_str(),
            m.type_field.as_str(),
            m.label_field.as_str(),
            "verification",
        ];
        SearchIndex {
            rows: g
                .nodes
                .iter()
                .map(|n| [n.id.clone(), n.label.clone(), description(&n.data, &skip)])
                .collect(),
        }
    }
    /// `(node, score)` of every match, best first. Empty query = no matches.
    pub fn query(&self, q: &str) -> Vec<(usize, u32)> {
        if q.trim().is_empty() {
            return vec![];
        }
        let pat = Pattern::parse(q, CaseMatching::Ignore, Normalization::Smart);
        let mut m = Matcher::new(Config::DEFAULT);
        let mut buf = vec![];
        let mut out: Vec<(usize, u32)> = self
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let mut best = 0;
                for (f, w) in [W_ID, W_TITLE, W_DESC].into_iter().enumerate() {
                    if let Some(s) = pat.score(Utf32Str::new(&r[f], &mut buf), &mut m) {
                        best = best.max(s * w);
                    }
                }
                (best > 0).then_some((i, best))
            })
            .collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        out
    }
}
