//! Golden tests: sgui's checker, schemas and query semantics against behaviour recorded once from the
//! original specgraph tooling (see `golden/README.md`). Plain `cargo test`: no node, clone or env vars.
use serde_json::{json, Value};
use sgui_core::query::{group_subgraph, reachable, search_text, Direction};
use sgui_core::schema::{self, Kind};
use sgui_core::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(p: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).unwrap()
}
/// `graphs/...` is relative to the golden dir, everything else to the repo root.
fn resolve(p: &str) -> PathBuf {
    if p.starts_with("graphs/") {
        golden().join(p)
    } else {
        repo().join(p)
    }
}

/// Deliberate divergences from the recorded behaviour: `(case, code we report, node)` replaces the golden errors.
/// A node file holding a JSON array is a `not_object` error here; the original checker let arrays through as
/// objects and then reported an `id_mismatch`.
const DIVERGENCES: [(&str, &str, &str); 1] = [("node-is-array", "not_object", "B1")];

type Finding = (String, String, String);

/// `(code, node, target)`: the target slot holds the link target, pin source, or the category of an
/// ambiguity; it is ignored for codes where it only carries incidental detail.
fn finding(code: &str, node: &str, target: &str) -> Finding {
    let t = match code {
        "self_link"
        | "missing_target"
        | "layer_depends_feature"
        | "foundation_depends_invalid"
        | "pin_missing"
        | "pin_mismatch"
        | "ambiguous_propagation" => target,
        _ => "",
    };
    (code.to_owned(), node.to_owned(), t.to_owned())
}
fn golden_findings(list: &Value) -> Vec<Finding> {
    let mut v: Vec<Finding> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
            let target = if e["code"] == "ambiguous_propagation" {
                s("category")
            } else {
                s("target")
            };
            finding(s("code"), s("node"), target)
        })
        .collect();
    v.sort();
    v
}
fn our_findings(list: &[check::Issue]) -> Vec<Finding> {
    let mut v: Vec<Finding> = list
        .iter()
        .map(|i| finding(i.code, &i.node, i.target.as_deref().unwrap_or("")))
        .collect();
    v.sort();
    v
}

#[test]
fn integrity_checks_match_golden() {
    let all = read(&golden().join("check.json"));
    let mut cases = 0;
    let mut classes = BTreeSet::new();
    for (name, case) in all.as_object().unwrap() {
        let graph = resolve(case["path"].as_str().unwrap()).join("graph.json");
        for (mode, strict) in [("default", false), ("strict", true)] {
            let want = &case[mode];
            let got = check::check_dir(&graph, strict).unwrap();
            let mut want_errors = golden_findings(&want["errors"]);
            if let Some((_, code, node)) = DIVERGENCES.iter().find(|d| d.0 == name) {
                want_errors = vec![finding(code, node, ""), finding("missing_target", "F1", "B1")];
                want_errors.sort();
            }
            assert_eq!(our_findings(&got.errors), want_errors, "{name} ({mode}): errors");
            assert_eq!(
                our_findings(&got.warnings),
                golden_findings(&want["warnings"]),
                "{name} ({mode}): warnings"
            );
            classes.extend(
                want["errors"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| e["code"].as_str().unwrap().to_owned()),
            );
        }
        cases += 1;
    }
    assert!(cases >= 60, "{cases} cases");
    assert!(classes.len() >= 18, "error classes covered: {classes:?}");
}

#[test]
fn cycle_report_names_the_golden_cycle() {
    let all = read(&golden().join("check.json"));
    for name in ["cycle-2", "cycle-3"] {
        let want: Vec<&str> = all[name]["default"]["errors"][0]["cycle"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let got = check::check_dir(&golden().join("graphs").join(name).join("graph.json"), false).unwrap();
        assert!(
            got.errors[0].message.ends_with(&want.join(" -> ")),
            "{name}: {}",
            got.errors[0].message
        );
    }
}

#[test]
fn schema_verdicts_match_golden() {
    let cases = read(&golden().join("schema.json"));
    let mut wrong = Vec::new();
    let (mut valid, mut invalid) = (0, 0);
    for c in cases.as_array().unwrap() {
        let kind = Kind::from_name(c["kind"].as_str().unwrap()).unwrap();
        let want = c["valid"].as_bool().unwrap();
        let got = schema::validate(kind, &c["doc"]);
        if got.is_ok() != want {
            wrong.push(format!("{} / {}: want valid={want}, got {got:?}", c["kind"], c["name"]));
        }
        if want {
            valid += 1
        } else {
            invalid += 1
        }
    }
    assert!(
        wrong.is_empty(),
        "{} verdict(s) differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(valid >= 100 && invalid >= 300, "{valid} valid, {invalid} invalid");
}

#[test]
fn example_graphs_and_own_specgraph_pass_schemas_and_checks_strictly() {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(repo().join("example-graphs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.push(repo().join("specgraph"));
    for d in &dirs {
        let r = validate::validate_dir(d, true).unwrap();
        let msgs: Vec<_> = r.errors.iter().chain(&r.warnings).map(|i| i.message.clone()).collect();
        assert!(msgs.is_empty(), "{}: {msgs:?}", d.display());
    }
    assert!(dirs.len() >= 11);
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
fn origin(o: Origin) -> &'static str {
    match o {
        Origin::Direct => "direct",
        Origin::Layer => "layer_propagated",
        Origin::DirectAndLayer => "direct_and_layer_propagated",
    }
}
type Row = (String, String, u64, Vec<String>);
fn rows(v: &Value) -> Vec<Row> {
    let mut r: Vec<Row> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r[0].as_str().unwrap().into(),
                r[1].as_str().unwrap().into(),
                r[2].as_u64().unwrap(),
                r[3].as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_str().unwrap().into())
                    .collect(),
            )
        })
        .collect();
    r.sort();
    r
}

#[test]
fn queries_match_golden() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(golden().join("query"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    let (mut nodes_checked, mut layered, mut searched) = (0, 0, 0);
    for f in &files {
        let q = read(f);
        let name = q["graph"].as_str().unwrap();
        let g = load(
            &specdir::bundle_from_dir(&resolve(name)).unwrap(),
            &Mapping::specgraph(),
        )
        .unwrap();
        assert_eq!(
            g.nodes.len() as u64,
            q["nodeCount"].as_u64().unwrap(),
            "{name}: node count"
        );

        // edges incl. dangling targets, per type (and in full for small graphs)
        let all: BTreeSet<(String, String, String)> = g
            .edges
            .iter()
            .map(|e| (g.nodes[e.from].id.clone(), g.nodes[e.to].id.clone(), e.ty.clone()))
            .chain(g.dangling.iter().map(|(s, t, d)| (s.clone(), d.clone(), t.clone())))
            .collect();
        let mut per_type = serde_json::Map::new();
        for (_, _, t) in &all {
            let n = per_type.entry(t.clone()).or_insert(json!(0));
            *n = json!(n.as_u64().unwrap() + 1);
        }
        assert_eq!(Value::Object(per_type), q["edgeCounts"], "{name}: edge counts");
        if let Some(list) = q.get("edges") {
            let want: BTreeSet<(String, String, String)> = list
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    (
                        e[0].as_str().unwrap().into(),
                        e[1].as_str().unwrap().into(),
                        e[2].as_str().unwrap().into(),
                    )
                })
                .collect();
            assert_eq!(all, want, "{name}: edges");
        }

        let dep = vec!["depends_on".to_string()];
        for (id, u) in q["nodes"].as_object().unwrap() {
            let i = g.index_of(id).unwrap();
            let who = format!("{name}/{id}");
            let direct = reachable(&g, i, &dep, Direction::Out, Some(1));
            assert_eq!(ids(&g, direct.iter().map(|x| x.0)), set(&u["deps"]), "{who}: deps");
            let missing: BTreeSet<String> = g
                .dangling
                .iter()
                .filter(|d| d.0 == *id && d.1 == "depends_on")
                .map(|d| d.2.clone())
                .collect();
            assert_eq!(missing, set(&u["missing"]), "{who}: missing deps");
            let full: Vec<(String, u64)> = reachable(&g, i, &dep, Direction::Out, None)
                .into_iter()
                .map(|(j, d)| (g.nodes[j].id.clone(), d as u64))
                .collect();
            let want_full: Vec<(String, u64)> = u["depsFull"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_str().unwrap().into(), p[1].as_u64().unwrap()))
                .collect();
            assert_eq!(full, want_full, "{who}: transitive deps");
            if let Some(grp) = u.get("group") {
                let mut want = set(grp);
                want.insert(id.clone());
                assert_eq!(ids(&g, group_subgraph(&g, i)), want, "{who}: group subgraph");
                assert_eq!(mask_ids(&g, json!({"op":"group","id":id})), want, "{who}: group filter");
            }
            let anc = reachable(&g, i, &["contains".to_string()], Direction::In, None);
            assert_eq!(
                ids(&g, anc.iter().map(|x| x.0)),
                set(&u["ancestors"]),
                "{who}: contains ancestors"
            );
            let mut want: BTreeSet<String> = full.iter().map(|x| x.0.clone()).collect();
            want.insert(id.clone());
            assert_eq!(
                mask_ids(&g, json!({"op":"reach","id":id,"edge_types":["depends_on"]})),
                want,
                "{who}: reach filter"
            );

            let mut got: Vec<Row> = effective_constraints(&g, i)
                .into_iter()
                .filter(|c| c.text.is_none())
                .map(|c| {
                    (
                        g.nodes[c.source].id.clone(),
                        origin(c.origin).into(),
                        c.distance as u64,
                        c.via_layers.iter().map(|&l| g.nodes[l].id.clone()).collect(),
                    )
                })
                .collect();
            got.sort();
            let want_c = rows(&u["constraining"]);
            layered += want_c.iter().filter(|w| w.1 != "direct").count();
            assert_eq!(got, want_c, "{who}: effective constraints");

            // decisions reaching the node through a layer: (id, distance, layers)
            let mut got_p: Vec<(String, u64, Vec<String>)> = propagated_decisions(&g, i)
                .into_iter()
                .map(|p| {
                    (
                        g.nodes[p.decision].id.clone(),
                        p.distance as u64,
                        p.via_layers.iter().map(|&l| g.nodes[l].id.clone()).collect(),
                    )
                })
                .collect();
            got_p.sort();
            let mut want_p: Vec<_> = rows(&u["propagated"]).into_iter().map(|r| (r.0, r.2, r.3)).collect();
            want_p.sort();
            assert_eq!(got_p, want_p, "{who}: propagated decisions");
            nodes_checked += 1;
        }
        for (query, want) in q["search"].as_object().unwrap() {
            let have: BTreeSet<String> = g
                .nodes
                .iter()
                .filter(|n| search_text(n, query))
                .map(|n| n.id.clone())
                .collect();
            assert_eq!(have, set(want), "{name}: search {query:?}");
            searched += 1;
        }
    }
    assert!(
        files.len() >= 20 && nodes_checked > 1500 && layered > 500 && searched > 200,
        "{} graphs, {nodes_checked} nodes, {layered} layered, {searched} searches",
        files.len()
    );
}
