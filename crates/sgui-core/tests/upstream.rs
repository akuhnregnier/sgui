//! Cross-check against upstream `getEffectiveConstraints` (snapshots from `node tools/crosscheck.js`).
use serde_json::Value;
use sgui_core::{effective_constraints, load, Mapping, Origin};
use std::path::Path;

fn origin(o: Origin) -> &'static str {
    match o {
        Origin::Direct => "direct",
        Origin::Layer => "layer_propagated",
        Origin::DirectAndLayer => "direct_and_layer_propagated",
    }
}

#[test]
fn matches_upstream_on_example_graphs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut checked = 0;
    let mut layered = 0;
    for entry in std::fs::read_dir(root.join("tools/upstream-expected")).unwrap() {
        let p = entry.unwrap().path();
        let name = p.file_name().unwrap().to_owned();
        let exp: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let bundle: Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("web/example-graphs").join(&name)).unwrap())
                .unwrap();
        let g = load(&bundle, &Mapping::specgraph()).unwrap();
        let step = exp["step"].as_u64().unwrap() as usize;
        for (i, n) in g.nodes.iter().enumerate().filter(|(i, _)| i % step == 0) {
            let want: Vec<(String, String, u64, Vec<String>)> = exp["nodes"]
                .get(&n.id)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|r| {
                    (
                        r[0].as_str().unwrap().into(),
                        r[1].as_str().unwrap().into(),
                        r[2].as_u64().unwrap(),
                        r[3].as_array()
                            .unwrap()
                            .iter()
                            .map(|v| v.as_str().unwrap().into())
                            .collect(),
                    )
                })
                .collect();
            let mut got: Vec<(String, String, u64, Vec<String>)> = effective_constraints(&g, i)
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
            let mut want = want;
            got.sort();
            want.sort();
            assert_eq!(got, want, "{name:?} node {}", n.id);
            layered += want.iter().filter(|w| w.1 != "direct").count();
            checked += 1;
        }
    }
    assert!(checked > 500 && layered > 50, "checked {checked}, layered {layered}");
}
