use crate::model::Graph;
use petgraph::algo::{all_simple_paths, dijkstra};
use petgraph::graph::{DiGraph, NodeIndex, UnGraph};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PathOpts {
    /// Only follow these edge types (empty = all).
    pub edge_types: Vec<String>,
    /// Maximum number of edges on a path.
    pub max_len: usize,
    /// Only return paths of minimal length.
    pub shortest_only: bool,
    /// Follow edge direction (default: ignore direction).
    pub directed: bool,
    /// Safety cap on returned paths.
    pub max_paths: usize,
}

impl Default for PathOpts {
    fn default() -> Self {
        PathOpts {
            edge_types: vec![],
            max_len: 6,
            shortest_only: false,
            directed: false,
            max_paths: 500,
        }
    }
}

/// Simple paths (as node-index sequences) from `from` to `to`.
pub fn find_paths(g: &Graph, from: usize, to: usize, o: &PathOpts) -> Vec<Vec<usize>> {
    if from >= g.nodes.len() || to >= g.nodes.len() || from == to {
        return vec![];
    }
    let edges: Vec<(u32, u32)> = g
        .edges
        .iter()
        .filter(|e| e.from != e.to && (o.edge_types.is_empty() || o.edge_types.contains(&e.ty)))
        .map(|e| (e.from as u32, e.to as u32))
        .collect();
    let (s, t) = (NodeIndex::new(from), NodeIndex::new(to));
    let n = g.nodes.len();
    macro_rules! run {
        ($pg:expr) => {{
            let mut pg = $pg;
            for _ in 0..n {
                pg.add_node(());
            }
            for &(a, b) in &edges {
                pg.add_edge(NodeIndex::new(a as usize), NodeIndex::new(b as usize), ());
            }
            let mut max_len = o.max_len;
            if o.shortest_only {
                match dijkstra(&pg, s, Some(t), |_| 1usize).get(&t) {
                    Some(&d) if d <= max_len => max_len = d,
                    _ => return vec![],
                }
            }
            let mut out: Vec<Vec<usize>> =
                all_simple_paths::<Vec<_>, _, std::hash::RandomState>(&pg, s, t, 0, Some(max_len.saturating_sub(1)))
                    .take(o.max_paths)
                    .map(|p| p.into_iter().map(|i| i.index()).collect())
                    .collect();
            out.sort();
            out
        }};
    }
    if o.directed {
        run!(DiGraph::<(), ()>::new())
    } else {
        run!(UnGraph::<(), ()>::new_undirected())
    }
}

/// Union of all nodes on the found paths.
pub fn path_nodes(paths: &[Vec<usize>]) -> BTreeSet<usize> {
    paths.iter().flatten().copied().collect()
}
