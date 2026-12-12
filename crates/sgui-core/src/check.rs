//! Integrity checks for a specgraph directory (`sgui check`).
//!
//! Complements the JSON Schemas (shape of single documents) with graph-level rules: unique ids, node files
//! present and consistent with their index entry, link targets that exist, no self links, acyclic
//! `depends_on`, the layer/foundation dependency rules, unambiguous layer-propagated decisions, hash
//! (tamper) checks and `derived_from` pins. Behaviour is pinned by the golden fixtures in
//! `tests/golden/` (see the README there).
//!
//! The checker works on in-memory data through [`Files`], so it is not tied to the file system;
//! [`check_dir`] is the native convenience wrapper.
use crate::mapping::{load, Mapping};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

/// The seven specgraph edge types checked here.
pub const EDGE_TYPES: [&str; 7] = [
    "contains",
    "depends_on",
    "constrains",
    "implements",
    "derived_from",
    "verified_by",
    "supersedes",
];

/// One finding. `code` is stable (see `tests/golden/README.md`); `node` is the node the finding is about
/// (empty when it concerns the index as a whole) and `target` the other node, where there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub code: &'static str,
    pub node: String,
    pub target: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Source of node files, addressed by their path relative to `graph.json`.
pub trait Files {
    /// `None` when the file does not exist.
    fn read(&self, rel: &str) -> Option<Vec<u8>>;
}

/// In-memory files, e.g. for tests or a browser.
impl Files for HashMap<String, Vec<u8>> {
    fn read(&self, rel: &str) -> Option<Vec<u8>> {
        self.get(rel).cloned()
    }
}

struct DirFiles<'a>(&'a Path);

impl Files for DirFiles<'_> {
    fn read(&self, rel: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(rel)).ok()
    }
}

/// Check the specgraph whose index is `graph_json` (node paths resolve against its directory).
pub fn check_dir(graph_json: &Path, strict: bool) -> Result<Report, String> {
    let text = std::fs::read_to_string(graph_json).map_err(|e| format!("{}: {e}", graph_json.display()))?;
    let graph: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", graph_json.display()))?;
    let dir = graph_json.parent().unwrap_or(Path::new("."));
    Ok(check(&graph, &DirFiles(dir), strict))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn non_empty_str(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str).filter(|s| !s.is_empty())
}

struct Sink<'a> {
    strict: bool,
    report: &'a mut Report,
}

impl Sink<'_> {
    fn err(&mut self, code: &'static str, node: &str, target: Option<&str>, message: String) {
        self.report.errors.push(Issue {
            code,
            node: node.to_owned(),
            target: target.map(str::to_owned),
            message,
        });
    }
    /// A warning that `--strict` promotes to an error.
    fn soft(&mut self, code: &'static str, node: &str, target: Option<&str>, message: String) {
        let issue = Issue {
            code,
            node: node.to_owned(),
            target: target.map(str::to_owned),
            message,
        };
        if self.strict {
            self.report.errors.push(issue);
        } else {
            self.report.warnings.push(issue);
        }
    }
}

/// Run every check on the parsed `graph.json` and the node files behind it.
pub fn check(graph: &Value, files: &dyn Files, strict: bool) -> Report {
    let mut report = Report::default();
    let mut out = Sink {
        strict,
        report: &mut report,
    };

    // Index entries: (id, path, expectedType, sha256), in file order, ids unique.
    struct Entry<'a> {
        id: &'a str,
        path: &'a str,
        expected_type: Option<&'a str>,
        sha256: Option<&'a str>,
    }
    let mut entries: Vec<Entry> = Vec::new();
    let mut seen_ids: HashSet<&str> = HashSet::new();
    for r in graph.get("nodes").and_then(Value::as_array).into_iter().flatten() {
        if !r.is_object() {
            out.err("invalid_ref", "", None, format!("index entry is not an object: {r}"));
            continue;
        }
        let Some(id) = non_empty_str(r.get("id")) else {
            out.err("invalid_ref", "", None, format!("index entry without a valid id: {r}"));
            continue;
        };
        if !seen_ids.insert(id) {
            out.err(
                "duplicate_id",
                id,
                None,
                format!("node id {id} appears twice in graph.json"),
            );
            continue;
        }
        let Some(path) = non_empty_str(r.get("path")) else {
            out.err("missing_path", id, None, format!("index entry {id} has no valid path"));
            continue;
        };
        entries.push(Entry {
            id,
            path,
            expected_type: non_empty_str(r.get("expectedType")),
            sha256: non_empty_str(r.get("sha256")),
        });
    }
    if let Some(root) = non_empty_str(graph.get("root")) {
        if !seen_ids.contains(root) {
            out.err(
                "root_missing",
                root,
                None,
                format!("graph.root names a missing node: {root}"),
            );
        }
    }

    // Node files.
    let mut nodes: Vec<(&str, Value)> = Vec::new();
    let mut file_hash: HashMap<&str, String> = HashMap::new();
    for e in &entries {
        let Some(bytes) = files.read(e.path) else {
            out.err(
                "missing_file",
                e.id,
                None,
                format!("node file for {} not found: {}", e.id, e.path),
            );
            continue;
        };
        let node: Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(err) => {
                out.err(
                    "parse_error",
                    e.id,
                    None,
                    format!("{} is not valid JSON: {err}", e.path),
                );
                continue;
            }
        };
        if !node.is_object() {
            out.err(
                "not_object",
                e.id,
                None,
                format!("{} does not contain a JSON object", e.path),
            );
            continue;
        }
        let own_id = node.get("id").and_then(Value::as_str);
        if own_id != Some(e.id) {
            out.err(
                "id_mismatch",
                e.id,
                own_id,
                format!("index id {} differs from the id inside {}: {:?}", e.id, e.path, own_id),
            );
        }
        let ty = node.get("type").and_then(Value::as_str);
        if let Some(want) = e.expected_type {
            if ty != Some(want) {
                out.err(
                    "expected_type_mismatch",
                    e.id,
                    None,
                    format!("{} is declared as {want} in graph.json but is {ty:?}", e.id),
                );
            }
        }
        let hash = sha256_hex(&bytes);
        if let Some(want) = e.sha256 {
            if !want.eq_ignore_ascii_case(&hash) {
                out.err(
                    "sha256_mismatch",
                    e.id,
                    None,
                    format!("{}: graph.json pins {want} but the file hashes to {hash}", e.path),
                );
            }
        }
        file_hash.insert(e.id, hash);
        nodes.push((e.id, node));
    }
    let by_id: HashMap<&str, &Value> = nodes.iter().map(|(i, n)| (*i, n)).collect();
    let ty_of = |id: &str| by_id.get(id).and_then(|n| n.get("type")).and_then(Value::as_str);

    // Links: shape, targets, self references, layer/foundation rules.
    let mut depends: Vec<(&str, Vec<&str>)> = Vec::new();
    for (from, node) in &nodes {
        let Some(links) = node.get("links") else { continue };
        let Some(links) = links.as_object() else {
            out.err(
                "links_not_object",
                from,
                None,
                format!("links of {from} must be an object"),
            );
            continue;
        };
        for et in EDGE_TYPES {
            let Some(list) = links.get(et) else { continue };
            let Some(list) = list.as_array() else {
                out.err(
                    "links_not_array",
                    from,
                    None,
                    format!("links.{et} of {from} must be an array"),
                );
                continue;
            };
            for t in list {
                match t.as_str().filter(|s| !s.is_empty()) {
                    None => out.err(
                        "invalid_target",
                        from,
                        None,
                        format!("{from}.links.{et} has an invalid entry: {t}"),
                    ),
                    Some(t) if t == *from => out.err(
                        "self_link",
                        from,
                        Some(t),
                        format!("{from}.links.{et} points at itself"),
                    ),
                    Some(t) if !by_id.contains_key(t) => out.err(
                        "missing_target",
                        from,
                        Some(t),
                        format!("{from}.links.{et} -> {t}: no such node"),
                    ),
                    Some(_) => {}
                }
            }
            if et == "depends_on" {
                let targets: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
                let from_ty = node.get("type").and_then(Value::as_str);
                for &t in &targets {
                    match (from_ty, ty_of(t)) {
                        (Some("layer"), Some("feature")) => out.err(
                            "layer_depends_feature",
                            from,
                            Some(t),
                            format!("layer {from} must not depend on feature {t}"),
                        ),
                        (Some("foundation"), Some(tt @ ("layer" | "feature" | "behavior"))) => out.err(
                            "foundation_depends_invalid",
                            from,
                            Some(t),
                            format!("foundation {from} must not depend on {tt} {t}"),
                        ),
                        _ => {}
                    }
                }
                depends.push((from, targets));
            }
        }
    }

    if let Some(cycle) = find_cycle(&depends) {
        out.err(
            "depends_on_cycle",
            cycle[0],
            None,
            format!("depends_on cycle: {}", cycle.join(" -> ")),
        );
    }

    for (node, category) in ambiguous_propagation(&nodes) {
        out.err(
            "ambiguous_propagation",
            &node,
            Some(&category),
            format!("{node} inherits several active decisions of category {category} through layers; disambiguate with supersedes or the dependency structure"),
        );
    }

    // derived_from pins.
    for (id, node) in &nodes {
        let derived = node
            .get("links")
            .and_then(|l| l.get("derived_from"))
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty());
        let Some(derived) = derived else { continue };
        let pins: HashMap<&str, &str> = node
            .get("pins")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|p| Some((p.get("id")?.as_str()?, p.get("sha256")?.as_str()?)))
            .collect();
        for src in derived.iter().filter_map(Value::as_str) {
            let Some(pinned) = pins.get(src).filter(|p| !p.is_empty()) else {
                out.soft(
                    "pin_missing",
                    id,
                    Some(src),
                    format!("{id} derives from {src} but has no pin for it"),
                );
                continue;
            };
            let Some(source) = by_id.get(src) else { continue };
            let actual = source
                .get("artifact")
                .and_then(|a| a.get("sha256"))
                .and_then(Value::as_str)
                .filter(|_| source.get("type").and_then(Value::as_str) == Some("artifact"))
                .map(str::to_owned)
                .or_else(|| file_hash.get(src).cloned());
            if let Some(actual) = actual {
                if !actual.eq_ignore_ascii_case(pinned) {
                    out.err(
                        "pin_mismatch",
                        id,
                        Some(src),
                        format!("{id} pins {src} at {pinned} but it is now {actual}"),
                    );
                }
            }
        }
    }
    report
}

/// First `depends_on` cycle found by depth-first search in node order, as `[a, b, .., a]`.
fn find_cycle<'a>(deps: &[(&'a str, Vec<&'a str>)]) -> Option<Vec<&'a str>> {
    let adj: HashMap<&str, &Vec<&str>> = deps.iter().map(|(k, v)| (*k, v)).collect();
    #[derive(PartialEq, Clone, Copy)]
    enum Mark {
        Open,
        Done,
    }
    fn dfs<'a>(
        n: &'a str,
        adj: &HashMap<&'a str, &Vec<&'a str>>,
        mark: &mut HashMap<&'a str, Mark>,
        stack: &mut Vec<&'a str>,
    ) -> Option<Vec<&'a str>> {
        match mark.get(n) {
            Some(Mark::Done) => return None,
            Some(Mark::Open) => {
                let at = stack.iter().position(|s| *s == n).unwrap_or(0);
                let mut c = stack[at..].to_vec();
                c.push(n);
                return Some(c);
            }
            None => {}
        }
        mark.insert(n, Mark::Open);
        stack.push(n);
        for &d in adj.get(n).map(|v| v.as_slice()).unwrap_or(&[]) {
            if let Some(c) = dfs(d, adj, mark, stack) {
                return Some(c);
            }
        }
        stack.pop();
        mark.insert(n, Mark::Done);
        None
    }
    let mut mark = HashMap::new();
    let mut stack = Vec::new();
    deps.iter().find_map(|(k, _)| dfs(k, &adj, &mut mark, &mut stack))
}

/// `(node, category)` pairs where a node inherits more than one active decision of the same category
/// through the layers it depends on (after `supersedes` pruning).
fn ambiguous_propagation(nodes: &[(&str, Value)]) -> Vec<(String, String)> {
    let mut map = Map::new();
    let mut refs = Vec::new();
    for (id, n) in nodes {
        let mut n = n.clone();
        n["id"] = json!(id);
        refs.push(json!({"id": id}));
        map.insert((*id).to_owned(), n);
    }
    let bundle = json!({"graph": {"nodes": refs}, "nodes": map});
    let Ok(g) = load(&bundle, &Mapping::specgraph()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0..g.nodes.len() {
        let mut by_cat: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
        for d in crate::constraints::propagated_decisions(&g, i) {
            if let Some(cat) = g.nodes[d.decision].data.get("category").and_then(Value::as_str) {
                by_cat.entry(cat.to_owned()).or_default().insert(d.decision);
            }
        }
        out.extend(
            by_cat
                .into_iter()
                .filter(|(_, ds)| ds.len() > 1)
                .map(|(c, _)| (g.nodes[i].id.clone(), c)),
        );
    }
    out
}
