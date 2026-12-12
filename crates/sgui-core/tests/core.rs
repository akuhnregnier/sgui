use proptest::prelude::*;
use serde_json::json;
use sgui_core::*;

fn bundle() -> serde_json::Value {
    json!({
      "graph": {"specgraphVersion":"1.0.0","nodes":[{"id":"A"},{"id":"B"},{"id":"C"},{"id":"D"}]},
      "nodes": {
        "A": {"id":"A","type":"feature","title":"Alpha","links":{"contains":["B","C"]}},
        "B": {"id":"B","type":"behavior","title":"Login","links":{"depends_on":["D"]}},
        "C": {"id":"C","type":"behavior","title":"Logout","links":{"depends_on":["D"]}},
        "D": {"id":"D","type":"decision","title":"Dee"}
      }
    })
}

fn graph() -> Graph {
    load(&bundle(), &Mapping::specgraph()).unwrap()
}

#[test]
fn loads_bundle() {
    let g = graph();
    assert_eq!(g.nodes.len(), 4);
    assert_eq!(g.edges.len(), 4);
    assert_eq!(g.nodes[1].label, "Login");
    assert_eq!(g.edge_types().len(), 2);
}

#[test]
fn loads_generic() {
    let v = json!({"nodes":[{"id":"x","label":"X","type":"t"},{"id":"y"}],"edges":[{"source":"x","target":"y","type":"r"}]});
    let g = load(&v, &Mapping::generic()).unwrap();
    assert_eq!((g.nodes.len(), g.edges.len()), (2, 1));
    assert_eq!(g.nodes[1].label, "y");
    assert!(load(&json!({}), &Mapping::generic()).is_err());
}

#[test]
fn paths() {
    let g = graph();
    let all = find_paths(&g, 1, 2, &PathOpts::default());
    assert!(all.contains(&vec![1, 3, 2]) && all.contains(&vec![1, 0, 2]));
    let opts = PathOpts {
        edge_types: vec!["depends_on".into()],
        ..Default::default()
    };
    assert_eq!(find_paths(&g, 1, 2, &opts), vec![vec![1, 3, 2]]);
    let opts = PathOpts {
        directed: true,
        ..Default::default()
    };
    assert!(find_paths(&g, 1, 2, &opts).is_empty());
    let opts = PathOpts {
        shortest_only: true,
        ..Default::default()
    };
    assert_eq!(find_paths(&g, 0, 3, &opts).len(), 2);
}

#[test]
fn filters() {
    let g = graph();
    let f = Filter::parse(r#"{"op":"and","args":[{"op":"type","types":["behavior"]},{"op":"text","text":"LOGIN"}]}"#)
        .unwrap();
    assert_eq!(f.eval(&g), vec![false, true, false, false]);
    let f = Filter::Not {
        arg: Box::new(Filter::Neighbourhood {
            id: "D".into(),
            depth: 1,
        }),
    };
    assert_eq!(f.eval(&g), vec![true, false, false, false]);
    let f = Filter::parse(r#"{"op":"path","from":"B","to":"C","edge_types":["depends_on"]}"#).unwrap();
    assert_eq!(f.eval(&g), vec![false, true, true, true]);
    assert!(Filter::parse(r#"{"op":"bogus"}"#).is_err());
}

fn dense_graph(n: usize, edges: &[(usize, usize)]) -> Graph {
    let nodes = (0..n)
        .map(|i| Node {
            id: format!("N{i}"),
            label: format!("n{i}"),
            ty: "t".into(),
            data: json!({}),
        })
        .collect();
    let edges = edges
        .iter()
        .filter(|(a, b)| a % n != b % n)
        .map(|(a, b)| Edge {
            from: a % n,
            to: b % n,
            ty: "e".into(),
        })
        .collect();
    Graph::new(nodes, edges)
}

#[test]
fn drag_pulls_neighbours_without_overlap() {
    let g = graph();
    let mut l = Layout::new(&g, Params::default());
    l.settle(400);
    assert_eq!(l.overlaps(), 0);
    let nb = l.pos[1];
    let start = l.pos[0];
    l.drag_start(0);
    for s in 1..=60 {
        l.drag_to(0, start[0] + 5.0 * s as f64, start[1]);
        l.tick();
        assert_eq!(l.overlaps(), 0);
    }
    assert!(
        (l.pos[1][0] - nb[0]).hypot(l.pos[1][1] - nb[1]) > 100.0,
        "neighbour was pulled along"
    );
    l.drag_end();
    l.settle(200);
    assert_eq!(l.overlaps(), 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn no_overlap_after_settle(n in 2usize..25, es in prop::collection::vec((0usize..25, 0usize..25), 0..60)) {
        let g = dense_graph(n, &es);
        let mut l = Layout::new(&g, Params::default());
        l.settle(300);
        prop_assert_eq!(l.overlaps(), 0);
    }

    #[test]
    fn filters_are_pure(n in 2usize..15, es in prop::collection::vec((0usize..15, 0usize..15), 0..30), d in 0usize..4) {
        let g = dense_graph(n, &es);
        let f = Filter::Or { args: vec![
            Filter::Neighbourhood { id: "N0".into(), depth: d },
            Filter::Not { arg: Box::new(Filter::Text { text: "n1".into() }) },
        ]};
        let a = f.eval(&g);
        prop_assert_eq!(&a, &f.eval(&g));
        prop_assert_eq!(a.len(), n);
        let neg = Filter::Not { arg: Box::new(f.clone()) }.eval(&g);
        prop_assert!(a.iter().zip(&neg).all(|(x, y)| x != y));
        let rt: Filter = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        prop_assert_eq!(rt, f);
    }
}

// ---- constraints (upstream: docs/graph/edge-types.md "Constraint propagation through contains")
fn cgraph() -> Graph {
    // F contains S contains B1,B2; F2 contains B2 (two ancestors); POL constrains F; POL2 constrains S;
    // DEC constrains B1 directly. B1 has own strings. X is unrelated; POL2 -> upward must not flow.
    let b = |id: &str, extra: serde_json::Value| {
        let mut v = json!({"id":id,"type":"behavior","title":id});
        if let Some(o) = extra.as_object() {
            for (k, x) in o {
                v[k] = x.clone();
            }
        }
        v
    };
    let ids = ["F", "F2", "S", "B1", "B2", "POL", "POL2", "DEC", "X"];
    json!({
      "graph": {"nodes": ids.iter().map(|i| json!({"id":i})).collect::<Vec<_>>()},
      "nodes": {
        "F": b("F", json!({"type":"feature","links":{"contains":["S"]}})),
        "F2": b("F2", json!({"type":"feature","links":{"contains":["B2"]}})),
        "S": b("S", json!({"links":{"contains":["B1","B2"]}})),
        "B1": b("B1", json!({"constraints":["must be fast"]})),
        "B2": b("B2", json!({})),
        "POL": b("POL", json!({"type":"policy","links":{"constrains":["F"]}})),
        "POL2": b("POL2", json!({"type":"policy","links":{"constrains":["S","F2"]}})),
        "DEC": b("DEC", json!({"type":"decision","links":{"constrains":["B1"]}})),
        "X": b("X", json!({})),
      }
    })
    .pipe_load()
}
trait PipeLoad {
    fn pipe_load(self) -> Graph;
}
impl PipeLoad for serde_json::Value {
    fn pipe_load(self) -> Graph {
        load(&self, &Mapping::specgraph()).unwrap()
    }
}
fn idx(g: &Graph, id: &str) -> usize {
    g.index_of(id).unwrap()
}
fn names(g: &Graph, node: &str) -> Vec<String> {
    effective_constraints(g, idx(g, node))
        .iter()
        .map(|c| c.text.clone().unwrap_or_else(|| g.nodes[c.source].id.clone()))
        .collect()
}

#[test]
fn constraints_multi_level_and_multiple() {
    let g = cgraph();
    assert_eq!(names(&g, "F"), ["POL"]);
    assert_eq!(names(&g, "S"), ["POL", "POL2"]); // POL via F, POL2 direct
    assert_eq!(names(&g, "B1"), ["must be fast", "POL", "POL2", "DEC"]);
    let c = effective_constraints(&g, idx(&g, "B1"));
    let pol = c.iter().find(|c| g.nodes[c.source].id == "POL").unwrap();
    let p: Vec<_> = pol.path.iter().map(|&i| g.nodes[i].id.as_str()).collect();
    assert_eq!(p, ["POL", "F", "S", "B1"]);
    assert!(pol.inherited);
    assert!(!c.iter().find(|c| g.nodes[c.source].id == "DEC").unwrap().inherited);
}

#[test]
fn constraints_union_over_ancestors_and_no_upward() {
    let g = cgraph();
    assert_eq!(names(&g, "B2"), ["POL", "POL2"]); // POL via F/S, POL2 via S (len 2) or F2 (len 2)
    assert_eq!(names(&g, "X"), Vec::<String>::new());
    // children's constrainers never reach the parent
    assert!(!names(&g, "F").contains(&"DEC".to_string()));
    assert!(!names(&g, "S").contains(&"DEC".to_string()));
}

#[test]
fn constraints_edges_filter_and_empty() {
    let g = cgraph();
    let es = constraint_edges(&g, idx(&g, "B1"));
    let desc: Vec<_> = es
        .iter()
        .map(|&i| {
            (
                g.nodes[g.edges[i].from].id.as_str(),
                g.nodes[g.edges[i].to].id.as_str(),
                g.edges[i].ty.as_str(),
            )
        })
        .collect();
    assert!(desc.contains(&("POL", "F", "constrains")));
    assert!(desc.contains(&("F", "S", "contains")));
    assert!(desc.contains(&("S", "B1", "contains")));
    assert!(desc.contains(&("DEC", "B1", "constrains")));
    let m = Filter::parse(r#"{"op":"constrained_by","id":"POL"}"#).unwrap().eval(&g);
    let on: Vec<_> = (0..g.nodes.len())
        .filter(|&i| m[i])
        .map(|i| g.nodes[i].id.as_str())
        .collect();
    assert_eq!(on, ["F", "S", "B1", "B2"]);
    let h = Filter::HasConstraints.eval(&g);
    assert!(h[idx(&g, "B1")] && !h[idx(&g, "X")]);
    // graph with no constraints at all
    let plain = graph();
    assert!(Filter::HasConstraints.eval(&plain).iter().all(|b| !b));
    assert!(effective_constraints(&plain, 1).is_empty());
}

#[test]
fn constraints_configurable_edge_names() {
    let v = json!({"nodes":[{"id":"a"},{"id":"b"},{"id":"c"}],"edges":[
        {"source":"a","target":"b","type":"limits"},{"source":"b","target":"c","type":"has"}]});
    let m = Mapping {
        contains_edge: "has".into(),
        constrains_edge: "limits".into(),
        ..Mapping::generic()
    };
    let g = load(&v, &m).unwrap();
    assert_eq!(effective_constraints(&g, 2).len(), 1);
    // default names find nothing here
    let g2 = load(&v, &Mapping::generic()).unwrap();
    assert!(effective_constraints(&g2, 2).is_empty());
}
