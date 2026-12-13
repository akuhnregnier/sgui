//! Node cap: keep the first N nodes by id so every downstream set (modes, filters, paths) is bounded.
use crate::model::{Edge, Graph, Node};
use std::cmp::Ordering;

/// What a trim did: nodes in the loaded graph, nodes kept, the limit applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trim {
    pub total: usize,
    pub kept: usize,
    pub limit: usize,
}

/// Case-insensitive id order, bytewise tie-break (deterministic).
fn id_order(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// Keep the first `limit` nodes sorted alphabetically by id (`limit` 0 = no limit). Edges and dangling
/// links touching trimmed nodes are dropped. Kept nodes keep their original relative order.
/// Returns the graph and `Some(Trim)` when anything was dropped.
pub fn trim_graph(g: Graph, limit: usize) -> (Graph, Option<Trim>) {
    let total = g.nodes.len();
    if limit == 0 || total <= limit {
        return (g, None);
    }
    let mut order: Vec<usize> = (0..total).collect();
    order.sort_by(|&a, &b| id_order(&g.nodes[a].id, &g.nodes[b].id));
    let mut keep = vec![false; total];
    order[..limit].iter().for_each(|&i| keep[i] = true);
    let mut remap = vec![usize::MAX; total];
    let mut nodes: Vec<Node> = Vec::with_capacity(limit);
    for (i, n) in g.nodes.iter().enumerate() {
        if keep[i] {
            remap[i] = nodes.len();
            nodes.push(n.clone());
        }
    }
    let edges: Vec<Edge> = g
        .edges
        .iter()
        .filter(|e| keep[e.from] && keep[e.to])
        .map(|e| Edge {
            from: remap[e.from],
            to: remap[e.to],
            ty: e.ty.clone(),
        })
        .collect();
    let rules = g.rules.clone();
    let kept_ids: std::collections::HashSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
    let dangling = g
        .dangling
        .iter()
        .filter(|(s, _, _)| kept_ids.contains(s.as_str()))
        .cloned()
        .collect();
    let mut out = Graph::new(nodes, edges);
    out.dangling = dangling;
    out.rules = rules;
    (
        out,
        Some(Trim {
            total,
            kept: limit,
            limit,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(id: &str) -> Node {
        Node {
            id: id.into(),
            label: id.into(),
            ty: "t".into(),
            data: json!({}),
        }
    }
    fn edge(from: usize, to: usize) -> Edge {
        Edge {
            from,
            to,
            ty: "e".into(),
        }
    }

    #[test]
    fn keeps_first_by_id_case_insensitive_and_drops_edges() {
        let g = Graph::new(
            vec![node("b"), node("C"), node("a"), node("D")],
            vec![edge(0, 2), edge(1, 3), edge(0, 1)],
        );
        let (t, info) = trim_graph(g, 3);
        let ids: Vec<_> = t.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["b", "C", "a"]);
        assert_eq!(
            info,
            Some(Trim {
                total: 4,
                kept: 3,
                limit: 3
            })
        );
        assert_eq!(t.edges, vec![edge(0, 2), edge(0, 1)]);
    }

    #[test]
    fn tie_break_is_bytewise_and_stable() {
        let g = Graph::new(vec![node("a"), node("A")], vec![]);
        let (t, _) = trim_graph(g, 1);
        assert_eq!(t.nodes[0].id, "A");
    }

    #[test]
    fn within_limit_or_zero_is_untouched() {
        let g = Graph::new(vec![node("a"), node("b")], vec![edge(0, 1)]);
        assert!(trim_graph(g.clone(), 2).1.is_none());
        let (t, i) = trim_graph(g, 0);
        assert!(i.is_none() && t.nodes.len() == 2);
    }
}
