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

fn chain(n: usize) -> Graph {
    let es: Vec<_> = (1..n)
        .map(|i| (i - 1, i))
        .chain((0..n).step_by(7).map(|i| (i, (i * 13 + 5) % n)))
        .collect();
    dense_graph(n, &es)
}

#[test]
fn incremental_settle_is_deterministic_and_overlap_free() {
    let run = || {
        let g = chain(600);
        let mut l = Layout::new(&g, Params::default());
        let mut ticks = 0;
        while !l.is_settled() && ticks < 2000 {
            l.tick();
            ticks += 1;
        }
        assert!(l.is_settled());
        assert_eq!(l.overlaps(), 0);
        l.pos.clone()
    };
    assert_eq!(run(), run());
}

#[test]
fn big_drag_only_moves_a_local_region() {
    let g = chain(600);
    let mut l = Layout::new(&g, Params::default());
    l.settle(300);
    let before = l.pos.clone();
    let d = 300;
    l.drag_start(d);
    assert!(l.live().iter().filter(|&&b| b).count() < 400, "local region");
    for s in 1..=40 {
        l.drag_to(d, before[d][0] + 4.0 * s as f64, before[d][1]);
        l.tick();
    }
    let moved = (0..600).filter(|&i| l.pos[i] != before[i]).count();
    assert!(moved < 450, "most of the graph stays frozen ({moved} moved)");
    assert!(moved > 1);
    l.drag_end();
    l.settle(200);
    assert_eq!(l.overlaps(), 0);
}

#[test]
fn hidden_nodes_are_frozen_and_excluded() {
    let g = chain(200);
    let mut l = Layout::new(&g, Params::default());
    l.settle(300);
    let before = l.pos.clone();
    let mask: Vec<bool> = (0..200).map(|i| i < 100).collect();
    l.set_visible(&mask);
    l.settle(200);
    assert!((100..200).all(|i| l.pos[i] == before[i]), "hidden nodes do not move");
    assert_eq!(l.overlaps(), 0);
    l.set_visible(&[true; 200]);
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

// ---- upstream parity (see `upstream/query.mjs`, `~/wiki/sgui-upstream-parity.md`) ----
// Needs node and a built upstream clone: `SPECGRAPH_MCP_DIST` (default
// /tmp/specgraph-ref-sgui/packages/mcp/dist). Skipped (with a note) if unavailable unless
// `SGUI_REQUIRE_UPSTREAM` is set.
mod parity {
    use serde_json::{json, Value};
    use sgui_core::query::{group_subgraph, reachable, search_text, Direction};
    use sgui_core::*;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../example-graphs")
    }

    fn bundle_of(dir: &Path) -> Value {
        sgui_core::specdir::bundle_from_dir(dir).unwrap()
    }

    fn upstream(dir: &Path, queries: &[&str]) -> Option<Value> {
        let dist =
            std::env::var("SPECGRAPH_MCP_DIST").unwrap_or_else(|_| "/tmp/specgraph-ref-sgui/packages/mcp/dist".into());
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/upstream/query.mjs");
        let out = Command::new("node")
            .arg(script)
            .arg(&dist)
            .arg(dir)
            .args(queries)
            .output();
        match out {
            Ok(o) if o.status.success() => Some(serde_json::from_slice(&o.stdout).unwrap()),
            other => {
                assert!(
                    std::env::var("SGUI_REQUIRE_UPSTREAM").is_err(),
                    "upstream harness failed: {other:?}"
                );
                eprintln!("skipping upstream parity: harness unavailable");
                None
            }
        }
    }

    fn ids(g: &Graph, v: impl IntoIterator<Item = usize>) -> BTreeSet<String> {
        v.into_iter().map(|i| g.nodes[i].id.clone()).collect()
    }
    fn set(v: &Value) -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_owned())
            .collect()
    }
    fn mask_ids(g: &Graph, f: Value) -> BTreeSet<String> {
        let f: Filter = serde_json::from_value(f).unwrap();
        ids(g, f.eval(g).into_iter().enumerate().filter(|x| x.1).map(|x| x.0))
    }

    #[test]
    fn matches_upstream_on_example_graphs() {
        let queries = ["login", "  TODO ", "", "sha256", "rationale"];
        let mut checked = 0;
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(root())
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|d| d.join("graph.json").exists())
            .collect();
        // Opt-in: a real project (graph dir or repo root); never hardcoded, skipped when unset.
        if let Some(real) = std::env::var_os("SGUI_REAL_GRAPH").filter(|v| !v.is_empty()) {
            dirs.push(sgui_core::specdir::find_graph_dir(Path::new(&real)).unwrap());
        }
        for dir in dirs {
            let Some(up) = upstream(&dir, &queries) else { return };
            let g = load(&bundle_of(&dir), &Mapping::specgraph()).unwrap();
            let name = dir.file_name().unwrap().to_string_lossy().to_string();
            let nodes = up["nodes"].as_object().unwrap();
            assert_eq!(g.nodes.len(), nodes.len(), "{name}: node count");
            // edges: same multiset of (source, target, type) after upstream dedup
            let want: BTreeSet<(String, String, String)> = up["edges"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    (
                        e["source"].as_str().unwrap().into(),
                        e["target"].as_str().unwrap().into(),
                        e["edge_type"].as_str().unwrap().into(),
                    )
                })
                .collect();
            let have: BTreeSet<_> = g
                .edges
                .iter()
                .map(|e| (g.nodes[e.from].id.clone(), g.nodes[e.to].id.clone(), e.ty.clone()))
                .chain(g.dangling.iter().map(|(s, t, d)| (s.clone(), d.clone(), t.clone())))
                .collect();
            assert_eq!(have, want, "{name}: edges");
            eprintln!(
                "{name}: {} nodes, {} edges (upstream {})",
                g.nodes.len(),
                g.edges.len(),
                want.len()
            );
            let dep = vec!["depends_on".to_string()];
            for (id, u) in nodes {
                let i = g.index_of(id).unwrap();
                let who = format!("{name}/{id}");
                // list_dependencies
                let direct = reachable(&g, i, &dep, Direction::Out, Some(1));
                assert_eq!(ids(&g, direct.iter().map(|x| x.0)), set(&u["deps"]), "{who}: deps");
                let missing: BTreeSet<String> = g
                    .dangling
                    .iter()
                    .filter(|d| d.0 == *id && d.1 == "depends_on")
                    .map(|d| d.2.clone())
                    .collect();
                assert_eq!(missing, set(&u["missing"]), "{who}: missing deps");
                // list_dependencies_full: ids + minimal depth + ordering (depth, id)
                let full: Vec<(String, usize)> = reachable(&g, i, &dep, Direction::Out, None)
                    .into_iter()
                    .map(|(j, d)| (g.nodes[j].id.clone(), d))
                    .collect();
                let want_full: Vec<(String, usize)> = u["depsFull"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| (p[0].as_str().unwrap().into(), p[1].as_u64().unwrap() as usize))
                    .collect();
                assert_eq!(full, want_full, "{who}: transitive deps");
                // get_group_subgraph (children; ours also contains the group itself)
                if let Some(grp) = u.get("group") {
                    let mut want = set(grp);
                    want.insert(id.clone());
                    assert_eq!(ids(&g, group_subgraph(&g, i)), want, "{who}: group subgraph");
                    assert_eq!(mask_ids(&g, json!({"op":"group","id":id})), want, "{who}: group filter");
                }
                // contains ancestors (excl. self) vs reverse containment closure
                let anc = reachable(&g, i, &["contains".to_string()], Direction::In, None);
                let got = ids(&g, anc.iter().map(|x| x.0));
                assert_eq!(got, set(&u["ancestors"]), "{who}: contains ancestors");
                // reach filter == dependency closure
                let mut want = set(&u["depsFull"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| p[0].clone())
                    .collect::<Vec<_>>()
                    .into());
                want.insert(id.clone());
                assert_eq!(
                    mask_ids(&g, json!({"op":"reach","id":id,"edge_types":["depends_on"]})),
                    want,
                    "{who}: reach filter"
                );
                // direct constraining nodes (own propagation; layer propagation is separate)
                let have: BTreeSet<String> = effective_constraints(&g, i)
                    .iter()
                    .filter(|c| c.text.is_none())
                    .map(|c| g.nodes[c.source].id.clone())
                    .collect();
                let up_c = set(&u["constraining"]);
                assert!(
                    have.is_subset(&up_c),
                    "{who}: constraining {have:?} not within upstream {up_c:?}"
                );
            }
            for q in queries {
                let want = set(&up["search"][q]);
                let have: BTreeSet<String> = g
                    .nodes
                    .iter()
                    .filter(|n| search_text(n, q))
                    .map(|n| n.id.clone())
                    .collect();
                assert_eq!(have, want, "{name}: search {q:?}");
            }
            checked += 1;
        }
        eprintln!("parity checked {checked} graphs");
    }
}

#[test]
fn loader_rejects_duplicates_and_id_mismatch_and_dedups() {
    let dup = json!({"nodes":[{"id":"a"},{"id":"a"}],"edges":[]});
    assert!(load(&dup, &Mapping::generic()).is_err());
    let bad = json!({"graph":{"nodes":[{"id":"A"}]},"nodes":{"A":{"id":"B","type":"x"}}});
    assert!(load(&bad, &Mapping::specgraph()).is_err());
    let v = json!({"graph":{"nodes":[{"id":"A"},{"id":"B"}]},"nodes":{
        "A":{"id":"A","type":"x","links":{"depends_on":["B","B","Z"]}},"B":{"id":"B","type":"x"}}});
    let g = load(&v, &Mapping::specgraph()).unwrap();
    assert_eq!(g.edges.len(), 1);
    assert_eq!(g.dangling, vec![("A".into(), "depends_on".into(), "Z".into())]);
}

#[test]
fn reach_group_search_filters() {
    let g = graph();
    let m = |s: &str| Filter::parse(s).unwrap().eval(&g);
    // dependents of D (inverse depends_on), depth-limited, without self
    assert_eq!(
        m(r#"{"op":"reach","id":"D","edge_types":["depends_on"],"direction":"in","include_self":false}"#),
        vec![false, true, true, false]
    );
    assert_eq!(m(r#"{"op":"reach","id":"A","depth":1}"#), vec![true, true, true, false]);
    assert_eq!(m(r#"{"op":"group","id":"A"}"#), vec![true, true, true, false]);
    assert_eq!(
        m(r#"{"op":"search","text":"  login "}"#),
        vec![false, true, false, false]
    );
    assert_eq!(m(r#"{"op":"search","text":""}"#), vec![false; 4]);
}

// ---- layer propagation (upstream resolveLayerDependencies / resolveLayerGuidance)
fn lgraph() -> Graph {
    // L1 contains D1 (decision), P-IN (policy attached inside); L2 depends_on L1; F depends_on L2; F contains B.
    // POL constrains L1; POL3 constrains L2; PIN constrains D1 (inside L1); OLD, NEW constrain L1, NEW supersedes OLD.
    // FD constrains B and L1 (direct + layer). G (feature) does not depend on any layer. L1 depends_on nothing.
    let n = |id: &str, ty: &str, links: serde_json::Value| json!({"id":id,"type":ty,"title":id,"links":links});
    let ids = [
        "L1", "L2", "F", "B", "G", "GB", "D1", "POL", "POL3", "PIN", "OLD", "NEW", "FD",
    ];
    json!({"graph":{"nodes": ids.iter().map(|i| json!({"id":i})).collect::<Vec<_>>()},
    "nodes":{
     "L1": n("L1","layer",json!({"contains":["D1"]})),
     "L2": n("L2","layer",json!({"depends_on":["L1"]})),
     "F": n("F","feature",json!({"depends_on":["L2"],"contains":["B"]})),
     "B": n("B","behavior",json!({})),
     "G": n("G","feature",json!({"contains":["GB"]})),
     "GB": n("GB","behavior",json!({})),
     "D1": n("D1","decision",json!({})),
     "POL": n("POL","policy",json!({"constrains":["L1"]})),
     "POL3": n("POL3","policy",json!({"constrains":["L2"]})),
     "PIN": n("PIN","policy",json!({"constrains":["D1"]})),
     "OLD": n("OLD","policy",json!({"constrains":["L1"]})),
     "NEW": n("NEW","policy",json!({"constrains":["L1"],"supersedes":["OLD"]})),
     "FD": n("FD","policy",json!({"constrains":["B","L1"]})),
    }})
    .pipe_load()
}

#[test]
fn layer_propagation_rule() {
    let g = lgraph();
    let c = effective_constraints(&g, idx(&g, "B"));
    let by = |id: &str| c.iter().find(|c| g.nodes[c.source].id == id);
    // distances: B->F 1, F->L2 2, L2->L1 3
    assert_eq!(by("POL3").unwrap().distance, 2);
    assert_eq!(by("POL3").unwrap().origin, Origin::Layer);
    for id in ["POL", "PIN", "NEW"] {
        assert_eq!(by(id).unwrap().distance, 3, "{id}");
        assert_eq!(by(id).unwrap().origin, Origin::Layer);
        assert!(by(id).unwrap().inherited);
    }
    assert!(by("OLD").is_none(), "superseded layer guidance is pruned");
    // direct + layer merges to distance 0
    let fd = by("FD").unwrap();
    assert_eq!(
        (fd.origin, fd.distance, fd.inherited),
        (Origin::DirectAndLayer, 0, false)
    );
    assert_eq!(g.nodes[fd.via_layer.unwrap()].id, "L1");
    // order: distance first
    let d: Vec<_> = c.iter().map(|c| c.distance).collect();
    assert!(d.windows(2).all(|w| w[0] <= w[1]));
    // provenance path: constrainer .. layer .. back to node
    let p: Vec<_> = by("PIN")
        .unwrap()
        .path
        .iter()
        .map(|&i| g.nodes[i].id.as_str())
        .collect();
    assert_eq!(p, ["PIN", "D1", "L1", "L2", "F", "B"]);
    // no dependency, no layer guidance; layers themselves keep only what they depend on
    assert!(effective_constraints(&g, idx(&g, "GB")).is_empty());
    let l2: Vec<_> = names(&g, "L2");
    assert!(l2.contains(&"POL3".to_string()) && l2.contains(&"POL".to_string()));
    assert!(!names(&g, "L1").contains(&"POL3".to_string()));
    // highlight edges include the depends_on / grouping contains chain
    let es: Vec<_> = constraint_edges(&g, idx(&g, "B"))
        .iter()
        .map(|&i| {
            (
                g.nodes[g.edges[i].from].id.as_str(),
                g.nodes[g.edges[i].to].id.as_str(),
                g.edges[i].ty.as_str(),
            )
        })
        .collect();
    for e in [
        ("PIN", "D1", "constrains"),
        ("L1", "D1", "contains"),
        ("L2", "L1", "depends_on"),
        ("F", "L2", "depends_on"),
        ("F", "B", "contains"),
    ] {
        assert!(es.contains(&e), "{e:?} in {es:?}");
    }
    // decisions inside the layer closure are reported separately
    let dec = propagated_decisions(&g, idx(&g, "B"));
    assert_eq!(dec.len(), 1);
    assert_eq!(g.nodes[dec[0].decision].id, "D1");
    // generic mapping disables the layer rule
    let v = json!({"nodes":[{"id":"a","type":"layer"},{"id":"b"},{"id":"p"}],"edges":[
        {"source":"b","target":"a","type":"depends_on"},{"source":"p","target":"a","type":"constrains"}]});
    let g2 = load(&v, &Mapping::generic()).unwrap();
    assert!(effective_constraints(&g2, 1).is_empty());
}

// Regression: a raw `graph.json` (index refs only) used to load as edgeless untyped nodes. Fixture =
// nodes in subdirectories, links only in node files.
#[test]
fn specdir_flattens_node_files_and_keeps_links() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/specgraph-subdirs");
    let g = load(&specdir::bundle_from_dir(&dir).unwrap(), &Mapping::specgraph()).unwrap();
    assert_eq!(g.nodes.len(), 3);
    assert_eq!(g.edges.len(), 3, "2x contains + constrains");
    assert_eq!(g.nodes[0].ty, "feature");
    // the repo-root form finds the same graph
    let root = dir.parent().unwrap().join("repo-root");
    assert_eq!(
        specdir::bundle_from_dir(&root).unwrap()["nodes"]
            .as_object()
            .unwrap()
            .len(),
        3
    );
    assert!(specdir::bundle_from_dir(&dir.join("nodes"))
        .unwrap_err()
        .contains("not a specgraph"));
    // the raw index must not load silently without its edges
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("graph.json")).unwrap()).unwrap();
    assert!(load(&raw, &Mapping::generic()).unwrap_err().contains("index"));
}
