//! The test-id contract (`DOM-TESTIDS-*` nodes) matches the `data-testid` values in `crates/sgui-web/src`:
//! every literal id in the source is named by the contract, and every plain id the contract lists exists in the
//! source (literally, or through a `format!` pattern on a `data-testid` line). Placeholder entries such as
//! `panel-<id>` are not compared; they are covered by the dynamic patterns on the source side.
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Backticked tokens of the contract statements, and the statements joined.
fn contract() -> (Vec<String>, String) {
    let dir = root().join("specgraph/nodes/domains");
    let mut tokens = Vec::new();
    let mut text = String::new();
    let mut found = 0;
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if !p.file_name().unwrap().to_string_lossy().starts_with("DOM-TESTIDS-") {
            continue;
        }
        found += 1;
        let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap();
        let s = v["statement"].as_str().unwrap();
        for (i, t) in s.split('`').enumerate() {
            if i % 2 == 1 {
                tokens.push(t.to_owned());
            }
        }
        text.push_str(s);
        text.push('\n');
    }
    assert!(found >= 4, "DOM-TESTIDS-* nodes not found");
    (tokens, text)
}

fn is_plain(t: &str) -> bool {
    t.starts_with(|c: char| c.is_ascii_lowercase())
        && t.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `text` contains `id` delimited by characters that cannot be part of an id.
fn names(text: &str, id: &str) -> bool {
    let ok = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-'));
    text.match_indices(id)
        .any(|(i, _)| ok(text[..i].chars().next_back()) && ok(text[i + id.len()..].chars().next()))
}

#[test]
fn the_testid_contract_matches_the_source() {
    let (tokens, text) = contract();
    let mut files = Vec::new();
    rs_files(&root().join("crates/sgui-web/src"), &mut files);
    let (mut literals, mut patterns) = (Vec::new(), Vec::new()); // patterns: (prefix, suffix)
    let mut quoted = String::new();
    for f in &files {
        let src = fs::read_to_string(f).unwrap();
        for line in src.lines().filter(|l| !l.trim_start().starts_with("//")) {
            let mut rest = line;
            while let Some(i) = rest.find("data-testid=\"") {
                rest = &rest[i + 13..];
                if let Some(j) = rest.find('"') {
                    literals.push(rest[..j].to_owned());
                }
            }
            if line.contains("data-testid") {
                if let Some(i) = line.find("format!(\"") {
                    let fmt = &line[i + 9..];
                    let fmt = &fmt[..fmt.find('"').unwrap_or(fmt.len())];
                    if let (Some(a), Some(b)) = (fmt.find('{'), fmt.rfind('}')) {
                        patterns.push((fmt[..a].to_owned(), fmt[b + 1..].to_owned()));
                    }
                }
            }
            let mut parts = line.split('"');
            parts.next();
            for (k, p) in parts.enumerate() {
                if k % 2 == 0 {
                    quoted.push_str(&format!("\"{p}\"\n"));
                }
            }
        }
    }
    assert!(literals.len() > 50, "found only {} literal ids", literals.len());
    let missing: Vec<_> = literals.iter().filter(|l| !names(&text, l)).collect();
    assert!(
        missing.is_empty(),
        "ids in the source but not in DOM-TESTIDS-*: {missing:?}"
    );
    let stale: Vec<_> = tokens
        .iter()
        .filter(|t| is_plain(t))
        .filter(|t| !quoted.contains(&format!("\"{t}\"")))
        .filter(|t| {
            !patterns
                .iter()
                .any(|(p, s)| t.starts_with(p.as_str()) && t.ends_with(s.as_str()))
        })
        .collect();
    assert!(
        stale.is_empty(),
        "ids in DOM-TESTIDS-* but not in the source: {stale:?}"
    );
}
