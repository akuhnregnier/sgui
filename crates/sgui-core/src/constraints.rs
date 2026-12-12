//! Constraints and their propagation, following upstream specgraph semantics.
//!
//! Upstream rule (oco-adam/specgraph, `website/docs/graph/edge-types.md`, section
//! "Constraint propagation through `contains`"; implemented by
//! `packages/mcp/src/graph/query.ts` `resolveDirectConstrainingNodes` +
//! `collectContainsAncestors`, exposed as the MCP tool `get_effective_constraints`):
//!
//! 1. If `A constrains B` and `B contains C`, then `A` implicitly constrains `C` (downward, transitive).
//! 2. Propagation never flows upward from child to parent.
//! 3. `constrains` does not propagate over `depends_on` (the separate layer-specific
//!    `depends_on` propagation of the MCP tool is NOT implemented here).
//! 4. A node with several `contains` ancestors gets the union of their constraints.
//!
//! Operationally: constrainer `X` is effective on `N` iff `X constrains M` for some `M` in
//! `{N} ∪ contains-ancestors(N)`. A node's own `constraints[]` strings apply to that node
//! only (upstream does not inherit them). Edge names and the strings field come from
//! [`crate::Mapping`] (`contains_edge`, `constrains_edge`, `constraints_field`).
use crate::model::Graph;
use std::collections::{HashMap, VecDeque};

/// Which edge types / field carry constraint semantics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstraintRules {
    /// Edge type of containment ("" disables propagation).
    pub contains: String,
    /// Edge type of constrainer -> target ("" disables node constrainers).
    pub constrains: String,
    /// Node field holding an array of constraint strings ("" disables).
    pub field: String,
}

impl Default for ConstraintRules {
    fn default() -> Self {
        ConstraintRules {
            contains: "contains".into(),
            constrains: "constrains".into(),
            field: "constraints".into(),
        }
    }
}

/// One constraint applying to a node, with provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveConstraint {
    /// The node that bears the constraint: the constraining node, or the node itself for text.
    pub source: usize,
    /// `Some` for an own `constraints[]` string, `None` for a constraining node.
    pub text: Option<String>,
    /// Node path: `[source, target-of-constrains, .., node]` (downward over `contains`);
    /// `[node]` for own text. Shortest when several routes exist.
    pub path: Vec<usize>,
    /// True when the constraint reaches the node via `contains` (not directly).
    pub inherited: bool,
}

/// Constraints on `node`: own strings first, then constraining nodes (by node index).
pub fn effective_constraints(g: &Graph, node: usize) -> Vec<EffectiveConstraint> {
    let r = &g.rules;
    let mut out = Vec::new();
    if !r.field.is_empty() {
        for s in g.nodes[node]
            .data
            .get(&r.field)
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
        {
            out.push(EffectiveConstraint {
                source: node,
                text: Some(s.to_owned()),
                path: vec![node],
                inherited: false,
            });
        }
    }
    if r.constrains.is_empty() {
        return out;
    }
    // BFS up `contains`; `down[a]` = the child of `a` on the shortest route to `node`.
    let mut parents: Vec<Vec<usize>> = vec![vec![]; g.nodes.len()];
    if !r.contains.is_empty() {
        for e in g.edges.iter().filter(|e| e.ty == r.contains) {
            parents[e.to].push(e.from);
        }
    }
    let mut down: HashMap<usize, usize> = HashMap::new();
    let mut seen = vec![false; g.nodes.len()];
    seen[node] = true;
    let mut q = VecDeque::from([node]);
    let mut order = vec![node];
    while let Some(u) = q.pop_front() {
        for &p in &parents[u] {
            if !seen[p] {
                seen[p] = true;
                down.insert(p, u);
                order.push(p);
                q.push_back(p);
            }
        }
    }
    // First (nearest) attach point per constrainer wins.
    let mut found: Vec<(usize, usize)> = Vec::new(); // (constrainer, attach)
    for &a in &order {
        for e in g.edges.iter().filter(|e| e.ty == r.constrains && e.to == a) {
            if !found.iter().any(|f| f.0 == e.from) {
                found.push((e.from, a));
            }
        }
    }
    found.sort();
    for (c, attach) in found {
        let mut path = vec![c, attach];
        let mut cur = attach;
        while cur != node {
            cur = down[&cur];
            path.push(cur);
        }
        out.push(EffectiveConstraint {
            source: c,
            text: None,
            inherited: attach != node,
            path,
        });
    }
    out
}

/// Edge indices (into `g.edges`) forming the propagation paths of all node-constraints on
/// `node` (the `constrains` edge plus the `contains` edges down to `node`), for highlighting.
pub fn constraint_edges(g: &Graph, node: usize) -> Vec<usize> {
    let r = &g.rules;
    let mut out = Vec::new();
    for c in effective_constraints(g, node).iter().filter(|c| c.text.is_none()) {
        for (k, w) in c.path.windows(2).enumerate() {
            let ty = if k == 0 { &r.constrains } else { &r.contains };
            if let Some(i) = g
                .edges
                .iter()
                .position(|e| e.from == w[0] && e.to == w[1] && &e.ty == ty)
            {
                if !out.contains(&i) {
                    out.push(i);
                }
            }
        }
    }
    out.sort();
    out
}

/// Mask of nodes with at least one effective constraint (own text or constraining node).
pub fn has_constraints_mask(g: &Graph) -> Vec<bool> {
    (0..g.nodes.len())
        .map(|i| !effective_constraints(g, i).is_empty())
        .collect()
}

/// Mask of nodes on which node `id` is an effective constraint (itself excluded).
pub fn constrained_by_mask(g: &Graph, id: &str) -> Vec<bool> {
    let Some(x) = g.index_of(id) else {
        return vec![false; g.nodes.len()];
    };
    (0..g.nodes.len())
        .map(|i| {
            effective_constraints(g, i)
                .iter()
                .any(|c| c.text.is_none() && c.source == x)
        })
        .collect()
}
