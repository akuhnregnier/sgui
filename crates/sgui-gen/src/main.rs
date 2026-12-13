//! Regenerates example-graphs/NN-name/ (specgraph dirs), web/example-graphs/*.json bundles and manifest.
//! Deterministic, offline port of tools/build.js. Usage: `cargo run -p sgui-gen [-- --out <root>] [--only <prefix>]`.
mod gen;
mod kit;
mod small;
mod vocab;

use kit::{Obj, G};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Base URL of the `$schema` references written into every graph and node file.
const SCHEMA_BASE: &str = sgui_core::schema::LEGACY_BASE;

pub struct Graph {
    pub dir: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub root: Option<&'static str>,
    pub g: G,
}

fn type_dir(ty: &str) -> &'static str {
    match ty {
        "feature" => "features",
        "layer" => "layers",
        "behavior" => "behaviors",
        "decision" => "decisions",
        "domain" => "domains",
        "policy" => "policies",
        "foundation" => "foundations",
        "design_token" => "design_tokens",
        "ui_contract" => "ui_contracts",
        "api_contract" => "api_contracts",
        "data_model" => "data_models",
        "artifact" => "artifacts",
        "equivalence_contract" => "equivalence_contracts",
        "pipeline" => "pipelines",
        other => panic!("unknown node type {other}"),
    }
}

/// Graphs that must carry no constraints at all (no `constraints[]`, no `constrains` edges).
const NO_CONSTRAINTS: [&str; 4] = ["01-", "05-", "09-", "02-"];
/// Graphs with `constraints[]` strings on nodes but no `constrains` edges.
const STRINGS_ONLY: [&str; 1] = ["07-"];

const NOTES: [(&str, &str); 10] = [
    ("01-", "No constraints: no constraints[] and no constrains edges."),
    ("02-", "No constraints: no constraints[] and no constrains edges."),
    ("03-", "Select RECIPES-02: direct (DT-KITCHEN-01, POL-PERF-01), multiple constrainers, direct+layer (DT-KITCHEN-01 also via UI-KIT). IMPORT-01: multi-level contains (POL-A11Y-01 via COOKBOOK>RECIPES>IMPORT) and multi-parent union (POL-PRIV-01 via RECIPES and SHARING). Layer propagation: PLATFORM -> every feature that depends on it (DEC-PLAT-01, POL-SEC-01 on ACCOUNTS-01); DATA/UI-KIT constrainers reach RECIPES-* at distance 2-3; POL-DATA-01 constrains FND-DB-01 inside layer DATA and still reaches RECIPES-01. Select DATA to see the layer itself."),
    ("04-", "Select LEDGER-01: many direct decisions, POL-SOX-01 via LEDGER-PLATFORM, layer propagation from GOVERNANCE (POL-DEP-01, POL-LOG-02; POL-LOG-01 is superseded by POL-LOG-02 and pruned for dependants but stays direct on GOVERNANCE). REPORT-EXPORT-02: multi-level contains (LEDGER-PLATFORM>REPORTING>REPORT-EXPORT) plus multi-parent union (also contained by LEDGER). Select GOVERNANCE for direct layer constrainers."),
    ("05-", "No constraints: no constraints[] and no constrains edges."),
    ("06-", "Design tokens constrain UI contracts (constrains edges), layer propagation: DEC-DS-02 via layer TOKENS onto DS-INPUT (distance 1); constraints[] strings on tokens (select DT-COLOR-01)."),
    ("07-", "Only constraints[] strings on nodes (select PIPE-CHECKOUT, PIPE-LINT); no constrains edges, so nothing is inherited or propagated."),
    ("08-", "Mixed: constrains edges, constraints[] strings (DT-GLOBAL-01) and layer propagation (select DATA or UI-KIT: DEC-PLAT-01/02 via PLATFORM)."),
    ("09-", "No constraints: no constraints[] and no constrains edges."),
    ("10-", "Sparse large graph with constrains edges, strings and layer propagation (select DEC-UI-01 or DT-GLOBAL-03)."),
];

fn link_lists(n: &Obj) -> impl Iterator<Item = (&String, &Vec<Value>)> {
    n.get("links")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|l| l.iter().map(|(k, v)| (k, v.as_array().unwrap())))
}

/// Removes `constrains` edges (and `constraints[]` strings unless `keep_strings`), keeping stripped nodes attached.
fn strip_constraints(g: &mut G, keep_strings: bool) {
    let mut was: Vec<(String, Vec<String>)> = Vec::new(); // constrainer -> targets, in node order
    for n in g.nodes.iter_mut() {
        let nid = n["id"].as_str().unwrap().to_string();
        if !keep_strings {
            n.shift_remove("constraints");
        }
        if let Some(links) = n.get_mut("links").and_then(Value::as_object_mut) {
            if let Some(c) = links.shift_remove("constrains") {
                let ts = c
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_str().unwrap().to_string())
                    .collect();
                was.push((nid, ts));
            }
            if links.is_empty() {
                n.shift_remove("links");
            }
        }
    }
    let mut touched: HashSet<String> = HashSet::new();
    for n in &g.nodes {
        for (_, t) in link_lists(n) {
            for x in t {
                touched.insert(n["id"].as_str().unwrap().to_string());
                touched.insert(x.as_str().unwrap().to_string());
            }
        }
    }
    for (id, ts) in was {
        let parent = |g: &G, t: &str| -> Option<String> {
            g.nodes
                .iter()
                .find(|x| link_lists(x).any(|(k, v)| k == "contains" && v.iter().any(|y| y.as_str() == Some(t))))
                .map(|x| x["id"].as_str().unwrap().to_string())
        };
        let group = ts
            .iter()
            .map(|t| {
                if g.get(t)
                    .is_some_and(|x| matches!(x["type"].as_str(), Some("feature" | "layer")))
                {
                    Some(t.clone())
                } else {
                    parent(g, t)
                }
            })
            .find(Option::is_some)
            .flatten();
        if touched.contains(&id) {
            continue;
        }
        if let Some(grp) = group {
            g.link(&grp, "contains", [&id]);
        } else if g.has(&ts[0]) && g.get(&id).unwrap()["type"] != "domain" {
            g.link(&ts[0], "depends_on", [&id]);
        }
    }
}

fn write(path: &Path, v: &Value, pretty: bool) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let s = if pretty {
        serde_json::to_string_pretty(v)
    } else {
        serde_json::to_string(v)
    }
    .unwrap();
    std::fs::write(path, s + "\n").unwrap();
}

fn main() {
    let mut out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut only: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = PathBuf::from(args.next().expect("--out needs a path")),
            "--only" => only = Some(args.next().expect("--only needs a prefix")),
            _ => panic!("usage: sgui-gen [--out <root>] [--only <prefix>]"),
        }
    }
    let graphs: Vec<Graph> = small::graphs().into_iter().chain(gen::graphs()).collect();
    let (eg, web) = (out.join("example-graphs"), out.join("web/example-graphs"));
    if only.is_none() {
        let _ = std::fs::remove_dir_all(&eg);
        let _ = std::fs::remove_dir_all(&web);
    }
    let mut manifest: Vec<Value> = Vec::new();
    let mut bad = 0;
    for Graph {
        dir,
        title,
        description,
        root,
        mut g,
    } in graphs
    {
        if NO_CONSTRAINTS.iter().any(|p| dir.starts_with(p)) {
            strip_constraints(&mut g, false);
        } else if STRINGS_ONLY.iter().any(|p| dir.starts_with(p)) {
            strip_constraints(&mut g, true);
        }
        if only.as_ref().is_some_and(|p| !dir.starts_with(p.as_str())) {
            continue;
        }
        if only.is_some() {
            let _ = std::fs::remove_dir_all(eg.join(dir));
            let _ = std::fs::remove_file(web.join(format!("{dir}.json")));
        }
        let base = eg.join(dir);
        let mut errors = 0;
        let mut nodes = Map::new();
        let mut types = Map::new();
        let (mut edges, mut has_constraints) = (0, false);
        let mut graph = Map::new();
        graph.insert("$schema".into(), json!(format!("{SCHEMA_BASE}graph.schema.json")));
        graph.insert("specgraphVersion".into(), json!("1.0.0"));
        if let Some(r) = root {
            graph.insert("root".into(), json!(r));
        }
        let mut entries: Vec<Value> = Vec::new();
        for n in &g.nodes {
            let id = n["id"].as_str().unwrap();
            let ty = n["type"].as_str().unwrap();
            let rel = format!("nodes/{}/{id}.json", type_dir(ty));
            let mut body = Obj::new();
            body.insert("$schema".into(), json!(format!("{SCHEMA_BASE}node.schema.json")));
            body.extend(n.clone());
            let body = Value::Object(body);
            write(&base.join(&rel), &body, true);
            entries.push(json!({ "id": id, "path": rel, "expectedType": ty }));
            nodes.insert(id.to_string(), body);
            let c = types.entry(ty).or_insert(json!(0));
            *c = json!(c.as_u64().unwrap() + 1);
            edges += link_lists(n).map(|(_, t)| t.len()).sum::<usize>();
            let has_strings = n
                .get("constraints")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty());
            let has_edges = link_lists(n).any(|(k, t)| k == "constrains" && !t.is_empty());
            has_constraints |= has_strings || has_edges;
        }
        graph.insert("nodes".into(), Value::Array(entries));
        let graph = Value::Object(graph);
        write(&base.join("graph.json"), &graph, true);
        // The generated directory must satisfy our own schemas and integrity checks, strictly.
        match sgui_core::validate::validate_dir(&base.join("graph.json"), true) {
            Ok(r) => {
                for i in r.errors.iter().chain(&r.warnings) {
                    eprintln!("{dir} [{}] {}", i.code, i.message);
                    errors += 1;
                }
            }
            Err(e) => {
                eprintln!("{dir}: {e}");
                errors += 1;
            }
        }
        write(
            &web.join(format!("{dir}.json")),
            &json!({ "graph": graph, "nodes": nodes }),
            false,
        );
        let notes = NOTES.iter().find(|(p, _)| dir.starts_with(p)).map_or("", |x| x.1);
        manifest.push(json!({ "id": dir, "file": format!("{dir}.json"), "title": title, "description": description, "notes": notes, "hasConstraints": has_constraints, "nodeCount": g.size(), "edgeCount": edges, "nodeTypes": types }));
        let linked: HashSet<&str> = g
            .nodes
            .iter()
            .flat_map(|n| {
                link_lists(n)
                    .flat_map(move |(_, t)| t.iter().map(|x| x.as_str().unwrap()).chain([n["id"].as_str().unwrap()]))
            })
            .collect();
        let orphans: Vec<&str> = g
            .nodes
            .iter()
            .map(|n| n["id"].as_str().unwrap())
            .filter(|k| !linked.contains(k))
            .collect();
        let orph = if orphans.is_empty() {
            String::new()
        } else {
            format!(" orphans={}", orphans.join(","))
        };
        println!(
            "{} {dir} nodes={} edges={edges} hasConstraints={has_constraints}{orph}",
            if errors == 0 { "ok  " } else { "FAIL" },
            g.size()
        );
        bad += errors;
    }
    if only.is_none() {
        write(&web.join("manifest.json"), &Value::Array(manifest), true);
    }
    std::process::exit(i32::from(bad > 0));
}
