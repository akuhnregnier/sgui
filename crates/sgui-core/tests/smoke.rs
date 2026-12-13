//! sgui delegates checking to ursus-core (which owns the golden data); this only asserts that every graph
//! we ship or generate passes `check --strict`.
use std::path::Path;

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn assert_strict_ok(dir: &Path) {
    let r = sgui_core::validate::validate_dir(dir, true).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    assert!(r.is_ok(), "{}: {:?}", dir.display(), r.errors);
}

#[test]
fn own_specgraph_and_example_graphs_pass_strict_check() {
    assert_strict_ok(&root().join("specgraph"));
    let mut n = 0;
    for e in std::fs::read_dir(root().join("example-graphs")).unwrap() {
        let p = e.unwrap().path();
        if p.join("graph.json").is_file() {
            assert_strict_ok(&p);
            n += 1;
        }
    }
    assert!(n >= 10, "found {n} example graphs");
}
