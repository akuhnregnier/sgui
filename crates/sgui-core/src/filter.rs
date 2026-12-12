//! Filter DSL: serde-tagged enum evaluated purely against a `Graph`.
//! Example: `{"op":"and","args":[{"op":"type","types":["behavior"]},{"op":"text","text":"login"}]}`
use crate::{
    model::Graph,
    paths::{find_paths, path_nodes, PathOpts},
    query::{group_subgraph, reach_depths, search_text, Direction},
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Filter {
    /// Every node.
    All,
    /// Nodes whose type is in `types`.
    Type {
        types: Vec<String>,
    },
    /// Case-insensitive substring match over id, label, type and raw JSON.
    Text {
        text: String,
    },
    /// Nodes incident to an edge whose type is in `types`.
    EdgeType {
        types: Vec<String>,
    },
    /// Nodes within `depth` (undirected) hops of node `id`.
    Neighbourhood {
        id: String,
        depth: usize,
    },
    /// Transitive closure from `id` over `edge_types` (empty = all) in `direction`, at most
    /// `depth` hops (None = unbounded). `edge_types: ["depends_on"]` + `out` = upstream
    /// `list_dependencies_full`, `in` = dependents. `include_self` keeps `id` itself.
    Reach {
        id: String,
        #[serde(default)]
        edge_types: Vec<String>,
        #[serde(default)]
        direction: Direction,
        #[serde(default)]
        depth: Option<usize>,
        #[serde(default = "yes")]
        include_self: bool,
    },
    /// Upstream `get_group_subgraph`: group `id` plus its transitive `contains` closure.
    Group {
        id: String,
    },
    /// Upstream `search_nodes` semantics (title/description/expectation/statement/verification/
    /// metadata text; empty query matches nothing).
    Search {
        text: String,
    },
    /// Nodes on any path between `from` and `to`.
    Path {
        from: String,
        to: String,
        #[serde(flatten)]
        opts: PathOpts,
    },
    /// Nodes on which node `id` is an effective constraint (direct or inherited via `contains`).
    ConstrainedBy {
        id: String,
    },
    /// Nodes with any effective constraint (own strings or constraining nodes).
    HasConstraints,
    And {
        args: Vec<Filter>,
    },
    Or {
        args: Vec<Filter>,
    },
    Not {
        arg: Box<Filter>,
    },
}

fn yes() -> bool {
    true
}

impl Filter {
    pub fn parse(json: &str) -> Result<Filter, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// Visibility mask, one entry per node. Pure: depends only on `self` and `g`.
    pub fn eval(&self, g: &Graph) -> Vec<bool> {
        let n = g.nodes.len();
        match self {
            Filter::All => vec![true; n],
            Filter::Type { types } => g.nodes.iter().map(|x| types.contains(&x.ty)).collect(),
            Filter::Text { text } => {
                let q = text.to_lowercase();
                g.nodes
                    .iter()
                    .map(|x| {
                        x.id.to_lowercase().contains(&q)
                            || x.label.to_lowercase().contains(&q)
                            || x.ty.to_lowercase().contains(&q)
                            || x.data.to_string().to_lowercase().contains(&q)
                    })
                    .collect()
            }
            Filter::EdgeType { types } => {
                let mut m = vec![false; n];
                for e in g.edges.iter().filter(|e| types.contains(&e.ty)) {
                    m[e.from] = true;
                    m[e.to] = true;
                }
                m
            }
            Filter::Neighbourhood { id, depth } => {
                let mut m = vec![false; n];
                let Some(s) = g.index_of(id) else { return m };
                let adj = g.adjacency();
                let mut q = VecDeque::from([(s, 0usize)]);
                m[s] = true;
                while let Some((u, d)) = q.pop_front() {
                    if d == *depth {
                        continue;
                    }
                    for &v in &adj[u] {
                        if !m[v] {
                            m[v] = true;
                            q.push_back((v, d + 1));
                        }
                    }
                }
                m
            }
            Filter::Reach {
                id,
                edge_types,
                direction,
                depth,
                include_self,
            } => {
                let mut m = vec![false; n];
                if let Some(s) = g.index_of(id) {
                    for (i, d) in reach_depths(g, s, edge_types, *direction, *depth)
                        .into_iter()
                        .enumerate()
                    {
                        m[i] = d.is_some() && (*include_self || i != s);
                    }
                }
                m
            }
            Filter::Group { id } => {
                let mut m = vec![false; n];
                if let Some(s) = g.index_of(id) {
                    for i in group_subgraph(g, s) {
                        m[i] = true;
                    }
                }
                m
            }
            Filter::Search { text } => g.nodes.iter().map(|x| search_text(x, text)).collect(),
            Filter::Path { from, to, opts } => {
                let mut m = vec![false; n];
                if let (Some(a), Some(b)) = (g.index_of(from), g.index_of(to)) {
                    for i in path_nodes(&find_paths(g, a, b, opts)) {
                        m[i] = true;
                    }
                }
                m
            }
            Filter::ConstrainedBy { id } => crate::constraints::constrained_by_mask(g, id),
            Filter::HasConstraints => crate::constraints::has_constraints_mask(g),
            Filter::And { args } => args
                .iter()
                .fold(vec![true; n], |acc, f| zip(acc, f.eval(g), |a, b| a && b)),
            Filter::Or { args } => args
                .iter()
                .fold(vec![false; n], |acc, f| zip(acc, f.eval(g), |a, b| a || b)),
            Filter::Not { arg } => arg.eval(g).into_iter().map(|b| !b).collect(),
        }
    }
}

fn zip(a: Vec<bool>, b: Vec<bool>, f: impl Fn(bool, bool) -> bool) -> Vec<bool> {
    a.into_iter().zip(b).map(|(x, y)| f(x, y)).collect()
}
