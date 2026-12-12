use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

/// A generic node: `data` keeps the original JSON untouched.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub ty: String,
    pub data: Value,
}

/// A typed, directed edge between node indices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub ty: String,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Edges whose target id is not a node: `(source id, edge type, target id)`. Upstream
    /// reports these as `missing_dependencies`; they are not drawn.
    pub dangling: Vec<(String, String, String)>,
    index: HashMap<String, usize>,
    /// Constraint semantics (set by `mapping::load` from the `Mapping`).
    pub rules: crate::constraints::ConstraintRules,
}

impl Graph {
    pub fn new(nodes: Vec<Node>, edges: Vec<Edge>) -> Self {
        let index = nodes.iter().enumerate().map(|(i, n)| (n.id.clone(), i)).collect();
        Graph {
            nodes,
            edges,
            dangling: Vec::new(),
            index,
            rules: Default::default(),
        }
    }
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }
    /// Undirected adjacency lists (deduplicated, self-loops dropped).
    pub fn adjacency(&self) -> Vec<Vec<usize>> {
        let mut adj = vec![BTreeSet::new(); self.nodes.len()];
        for e in self.edges.iter().filter(|e| e.from != e.to) {
            adj[e.from].insert(e.to);
            adj[e.to].insert(e.from);
        }
        adj.into_iter().map(|s| s.into_iter().collect()).collect()
    }
    pub fn node_types(&self) -> BTreeSet<String> {
        self.nodes.iter().map(|n| n.ty.clone()).collect()
    }
    pub fn edge_types(&self) -> BTreeSet<String> {
        self.edges.iter().map(|e| e.ty.clone()).collect()
    }
}
