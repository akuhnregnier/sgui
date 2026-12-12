//! Natural language -> filter DSL: prompt builder, JSON extraction, semantic validation and a
//! repair loop. Pure (no I/O): the caller supplies the completion function.
//!
//! The DSL description in the prompt is derived from [`Filter`] itself: `catalog()` holds one
//! sample value per variant (serialised with serde, so field names and defaults cannot drift),
//! `doc()` is an exhaustive `match` (a new variant fails to compile until documented), and
//! required/optional fields are found by removing each key and re-parsing.
use crate::{
    constraints::{constrained_by_mask, has_constraints_mask},
    filter::Filter,
    model::Graph,
    paths::PathOpts,
    query::{group_subgraph, reach_depths, Direction},
};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};

// ---------------------------------------------------------------------------------------------
// DSL catalog (derived from the enum)

/// One sample value per `Filter` variant.
fn catalog() -> Vec<Filter> {
    let s = |x: &str| x.to_string();
    vec![
        Filter::All,
        Filter::Type { types: vec![s("TYPE")] },
        Filter::Text { text: s("TEXT") },
        Filter::EdgeType {
            types: vec![s("EDGE_TYPE")],
        },
        Filter::Neighbourhood {
            id: s("NODE_ID"),
            depth: 2,
        },
        Filter::Reach {
            id: s("NODE_ID"),
            edge_types: vec![],
            direction: Direction::Out,
            depth: None,
            include_self: true,
        },
        Filter::Group { id: s("NODE_ID") },
        Filter::Search { text: s("TEXT") },
        Filter::Path {
            from: s("NODE_ID"),
            to: s("NODE_ID_2"),
            opts: PathOpts::default(),
        },
        Filter::ConstrainedBy { id: s("NODE_ID") },
        Filter::HasConstraints,
        Filter::And {
            args: vec![Filter::All],
        },
        Filter::Or {
            args: vec![Filter::All],
        },
        Filter::Not {
            arg: Box::new(Filter::All),
        },
    ]
}

/// Meaning of each op. Exhaustive: adding a `Filter` variant breaks the build here.
fn doc(f: &Filter) -> &'static str {
    match f {
        Filter::All => "every node",
        Filter::Type { .. } => "nodes whose type is one of `types` (node TYPES, never node ids)",
        Filter::Text { .. } => "case-insensitive substring of a node's id, label, type or raw JSON",
        Filter::EdgeType { .. } => "nodes that have at least one edge whose type is in `types` (edge TYPES)",
        Filter::Neighbourhood { .. } => {
            "node `id` plus every node within `depth` hops, following edges of any type in both directions"
        }
        Filter::Reach { .. } => {
            "transitive closure from node `id` over `edge_types` (empty = all types); direction `out` follows \
             edges from source to target (dependencies), `in` follows them backwards (dependents), `both` either; \
             `depth` limits hops (null = unlimited); `include_self` keeps `id`"
        }
        Filter::Group { .. } => "node `id` plus everything it transitively contains (its `contains` closure)",
        Filter::Search { .. } => {
            "words in a node's id, title, description, expectation, statement, verification or notes (use for \
             topics and keywords)"
        }
        Filter::Path { .. } => {
            "every node lying on a path between nodes `from` and `to` (edge direction ignored unless `directed`); \
             `edge_types` restricts the edges followed, `max_len` bounds hops, `shortest_only` keeps only shortest paths"
        }
        Filter::ConstrainedBy { .. } => {
            "the nodes that ONE constraining node `id` constrains (what it constrains, what that contains, and nodes \
             inheriting from it); `id` is a single node id, never a type"
        }
        Filter::HasConstraints => "nodes that have any constraint (own constraint strings or a constraining node)",
        Filter::And { .. } => "nodes matching ALL filters in `args`",
        Filter::Or { .. } => "nodes matching ANY filter in `args`",
        Filter::Not { .. } => "nodes NOT matching the single filter `arg`",
    }
}

fn op_of(f: &Filter) -> String {
    serde_json::to_value(f).unwrap()["op"].as_str().unwrap().to_string()
}

fn sample_json(f: &Filter) -> Map<String, Value> {
    serde_json::to_value(f).unwrap().as_object().cloned().unwrap()
}

/// Fields (other than `op`) with whether they are required, found by dropping each key and re-parsing.
fn fields_of(f: &Filter) -> Vec<(String, bool)> {
    let full = sample_json(f);
    full.keys()
        .filter(|k| *k != "op")
        .map(|k| {
            let mut m = full.clone();
            m.remove(k);
            let required = serde_json::from_value::<Filter>(Value::Object(m)).is_err();
            (k.clone(), required)
        })
        .collect()
}

fn ops() -> Vec<String> {
    catalog().iter().map(op_of).collect()
}

fn dsl_reference(constraints: bool) -> String {
    let mut out = String::new();
    for f in catalog() {
        if !constraints && matches!(f, Filter::ConstrainedBy { .. } | Filter::HasConstraints) {
            continue;
        }
        let fields = fields_of(&f);
        let optional: Vec<&str> = fields.iter().filter(|x| !x.1).map(|x| x.0.as_str()).collect();
        out.push_str(&format!(
            "- {}  -- {}",
            op_first(&serde_json::to_value(&f).unwrap()),
            doc(&f)
        ));
        if !optional.is_empty() {
            out.push_str(&format!(" [optional fields, defaults shown: {}]", optional.join(", ")));
        }
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Graph helpers

/// Does the graph carry constraints at all (constrains edges or per-node constraint strings)?
pub fn has_constraint_support(g: &Graph) -> bool {
    (!g.rules.constrains.is_empty() && g.edges.iter().any(|e| e.ty == g.rules.constrains))
        || (!g.rules.field.is_empty()
            && g.nodes.iter().any(|n| {
                n.data
                    .get(&g.rules.field)
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
            }))
}

fn title(g: &Graph, i: usize) -> &str {
    &g.nodes[i].label
}

fn types_by_count(g: &Graph) -> Vec<(String, usize)> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for n in &g.nodes {
        *m.entry(n.ty.clone()).or_default() += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

fn edge_types_by_count(g: &Graph) -> Vec<(String, usize)> {
    let mut m: BTreeMap<String, usize> = BTreeMap::new();
    for e in &g.edges {
        *m.entry(e.ty.clone()).or_default() += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}

const SMALL_TYPE: usize = 12;

fn node_line(g: &Graph, i: usize) -> String {
    format!("{} \"{}\"", g.nodes[i].id, title(g, i))
}

fn graph_summary(g: &Graph) -> String {
    let mut s = format!(
        "{} nodes, {} edges.\n\nNode types (count):\n",
        g.nodes.len(),
        g.edges.len()
    );
    for (t, c) in types_by_count(g) {
        let idx: Vec<usize> = (0..g.nodes.len()).filter(|&i| g.nodes[i].ty == t).collect();
        s.push_str(&format!("- {t} ({c})"));
        if c <= SMALL_TYPE {
            let l: Vec<String> = idx.iter().map(|&i| node_line(g, i)).collect();
            s.push_str(&format!(": {}", l.join("; ")));
        } else {
            let pick = [idx[0], idx[idx.len() / 2], idx[idx.len() - 1]];
            let l: Vec<String> = pick.iter().map(|&i| node_line(g, i)).collect();
            s.push_str(&format!(", e.g. {}", l.join("; ")));
        }
        s.push('\n');
    }
    s.push_str("\nEdge types (count). An edge `A -type-> B` goes from A to B:\n");
    let r = &g.rules;
    for (t, c) in edge_types_by_count(g) {
        let note = if t == r.contains && !t.is_empty() {
            " -- parent contains child"
        } else if t == r.constrains && !t.is_empty() {
            " -- the source constrains the target and everything the target contains"
        } else if t == r.depends && !t.is_empty() {
            " -- source depends on target (target = dependency)"
        } else if t == r.supersedes && !t.is_empty() {
            " -- source replaces target"
        } else {
            ""
        };
        s.push_str(&format!("- {t} ({c}){note}\n"));
    }
    s.push_str("\nConstraints: ");
    if has_constraint_support(g) {
        s.push_str(&format!(
            "supported. A node is constrained by the nodes with a `{}` edge to it or to anything that contains it \
             (over `{}`), and by its own constraint strings. Use `constrained_by` (one constraining node id) and \
             `has_constraints`.\n",
            r.constrains, r.contains
        ));
    } else {
        s.push_str("none in this graph (the constraint ops are unavailable).\n");
    }
    s
}

/// Breadth-first distances over any edge, both directions.
fn hops(g: &Graph, from: usize) -> Vec<Option<usize>> {
    reach_depths(g, from, &[], Direction::Both, None)
}

fn pick<T: Clone>(v: &[T], num: usize, den: usize) -> Option<T> {
    if v.is_empty() {
        None
    } else {
        Some(v[(v.len() * num / den).min(v.len() - 1)].clone())
    }
}

/// Compact JSON of a filter: optional fields equal to their default are dropped (recursively).
fn q(f: &Filter) -> String {
    fn strip(v: &mut Value) {
        match v {
            Value::Array(a) => a.iter_mut().for_each(strip),
            Value::Object(m) => {
                if let Some(op) = m.get("op").and_then(Value::as_str).map(str::to_owned) {
                    if let Some(p) = catalog().iter().find(|p| op_of(p) == op) {
                        let (sample, fields) = (sample_json(p), fields_of(p));
                        for (k, req) in fields {
                            if !req && m.get(&k) == sample.get(&k) {
                                m.remove(&k);
                            }
                        }
                    }
                }
                m.values_mut().for_each(strip);
            }
            _ => {}
        }
    }
    let mut v = serde_json::to_value(f).unwrap();
    strip(&mut v);
    op_first(&v)
}

/// Serialise with `"op"` first in every object (serde_json sorts keys alphabetically).
fn op_first(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(op_first).collect::<Vec<_>>().join(",")),
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_by_key(|k| *k != "op");
            let parts: Vec<String> = keys
                .into_iter()
                .map(|k| format!("{}:{}", Value::String(k.clone()), op_first(&m[k])))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        _ => v.to_string(),
    }
}

/// Worked examples built from the graph's own types, edges and ids (question, answer).
fn examples(g: &Graph) -> Vec<(String, Filter)> {
    let mut ex: Vec<(String, Filter)> = vec![];
    let types = types_by_count(g);
    let ty = |i: usize| types.get(i).map(|t| t.0.clone());
    let r = &g.rules;
    let n = g.nodes.len();
    let deg: Vec<usize> = g.adjacency().iter().map(Vec::len).collect();

    if let Some(t) = ty(1).or(ty(0)) {
        ex.push((format!("show only the {t} nodes"), Filter::Type { types: vec![t] }));
    }
    if let (Some(a), Some(b)) = (ty(2), ty(3)) {
        ex.push((format!("{a} and {b} items"), Filter::Type { types: vec![a, b] }));
    }
    if let Some(t) = ty(0) {
        ex.push((
            format!("everything that is not a {t}"),
            Filter::Not {
                arg: Box::new(Filter::Type { types: vec![t] }),
            },
        ));
    }
    // n-hop neighbourhood around a mid-degree node
    let mid: Vec<usize> = (0..n).filter(|&i| (3..=6).contains(&deg[i])).collect();
    if let Some(i) = pick(&mid, 1, 3) {
        ex.push((
            format!("what is within 2 hops of \"{}\"", title(g, i)),
            Filter::Neighbourhood {
                id: g.nodes[i].id.clone(),
                depth: 2,
            },
        ));
    }
    // dependency / dependents over the dependency edge
    let dep = if !r.depends.is_empty() && g.edges.iter().any(|e| e.ty == r.depends) {
        Some(r.depends.clone())
    } else {
        edge_types_by_count(g)
            .into_iter()
            .map(|x| x.0)
            .find(|t| *t != r.contains && *t != r.constrains)
    };
    if let Some(dep) = &dep {
        let both: Vec<usize> = (0..n)
            .filter(|&i| {
                let o = reach_depths(g, i, std::slice::from_ref(dep), Direction::Out, None)
                    .iter()
                    .flatten()
                    .count();
                let inn = reach_depths(g, i, std::slice::from_ref(dep), Direction::In, None)
                    .iter()
                    .flatten()
                    .count();
                o >= 3 && inn >= 3
            })
            .collect();
        if let Some(i) = pick(&both, 1, 2) {
            ex.push((
                format!("everything \"{}\" relies on, directly or indirectly", title(g, i)),
                Filter::Reach {
                    id: g.nodes[i].id.clone(),
                    edge_types: vec![dep.clone()],
                    direction: Direction::Out,
                    depth: None,
                    include_self: true,
                },
            ));
        }
        if let Some(i) = pick(&both, 3, 4) {
            ex.push((
                format!(
                    "what is affected if \"{}\" changes (transitive dependents)",
                    title(g, i)
                ),
                Filter::Reach {
                    id: g.nodes[i].id.clone(),
                    edge_types: vec![dep.clone()],
                    direction: Direction::In,
                    depth: None,
                    include_self: false,
                },
            ));
        }
    }
    // path between two nodes
    let cand: Vec<usize> = (0..n).filter(|&i| deg[i] >= 2).collect();
    if let Some(a) = pick(&cand, 1, 5) {
        let h = hops(g, a);
        let far: Vec<usize> = (0..n).filter(|&i| h[i] == Some(3)).collect();
        if let Some(b) = pick(&far, 1, 2) {
            ex.push((
                format!("how are \"{}\" and \"{}\" connected", title(g, a), title(g, b)),
                Filter::Path {
                    from: g.nodes[a].id.clone(),
                    to: g.nodes[b].id.clone(),
                    opts: PathOpts::default(),
                },
            ));
        }
    }
    // text search on a distinctive title word
    let mut words: Vec<(String, usize)> = vec![];
    for i in 0..n {
        for w in title(g, i).split(|c: char| !c.is_alphanumeric()) {
            if w.len() >= 6 {
                let c = g.nodes.iter().filter(|x| crate::query::search_text(x, w)).count();
                if (1..=8).contains(&c) {
                    words.push((w.to_lowercase(), i));
                }
            }
        }
    }
    if let Some((w, _)) = pick(&words, 2, 3) {
        ex.push((format!("anything about {w}"), Filter::Search { text: w }));
    }
    // by edge type (a non-structural one)
    let skip = [&r.contains, &r.constrains, &r.depends, &r.supersedes];
    if let Some((t, _)) = edge_types_by_count(g).into_iter().find(|(t, _)| !skip.contains(&t)) {
        ex.push((
            format!("nodes that take part in `{t}` relationships"),
            Filter::EdgeType { types: vec![t] },
        ));
    }
    // containment group + type
    if !r.contains.is_empty() {
        let groups: Vec<usize> = (0..n).filter(|&i| group_subgraph(g, i).len() >= 5).collect();
        if let Some(i) = pick(&groups, 1, 3) {
            let inner = group_subgraph(g, i);
            let t = types
                .iter()
                .map(|t| t.0.clone())
                .find(|t| *t != g.nodes[i].ty && inner.iter().any(|&j| g.nodes[j].ty == *t));
            if let Some(t) = t {
                ex.push((
                    format!("{t} nodes inside \"{}\"", title(g, i)),
                    Filter::And {
                        args: vec![
                            Filter::Type { types: vec![t] },
                            Filter::Group {
                                id: g.nodes[i].id.clone(),
                            },
                        ],
                    },
                ));
            }
        }
    }
    if has_constraint_support(g) {
        let hc = has_constraints_mask(g);
        let mixed = types.iter().map(|t| t.0.clone()).find(|t| {
            let of: Vec<usize> = (0..n).filter(|&i| g.nodes[i].ty == *t).collect();
            of.iter().any(|&i| hc[i]) && of.iter().any(|&i| !hc[i])
        });
        if let Some(t) = mixed.or(ty(0)) {
            if (0..n).any(|i| g.nodes[i].ty == t && !hc[i]) {
                ex.push((
                    format!("{t} nodes that have no constraints"),
                    Filter::And {
                        args: vec![
                            Filter::Type { types: vec![t] },
                            Filter::Not {
                                arg: Box::new(Filter::HasConstraints),
                            },
                        ],
                    },
                ));
            }
        }
        ex.push(("nodes that are constrained".into(), Filter::HasConstraints));
        ex.push((
            "nodes that carry no constraints at all".into(),
            Filter::Not {
                arg: Box::new(Filter::HasConstraints),
            },
        ));
        // constrainer type with few members -> "<constrainers> and the <Y> they constrain"
        let mut by_ty: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for e in g.edges.iter().filter(|e| e.ty == r.constrains) {
            by_ty.entry(g.nodes[e.from].ty.clone()).or_default().push(e.from);
        }
        let mut cands: Vec<(String, Vec<usize>)> = by_ty
            .into_iter()
            .map(|(t, mut v)| {
                v.sort_unstable();
                v.dedup();
                (t, v)
            })
            .filter(|(_, v)| (2..=SMALL_TYPE).contains(&v.len()))
            .collect();
        cands.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        if let Some((ct, ids)) = cands.get(usize::from(cands.len() > 1)) {
            let masks: Vec<Vec<bool>> = ids.iter().map(|&i| constrained_by_mask(g, &g.nodes[i].id)).collect();
            let target = types
                .iter()
                .map(|t| t.0.clone())
                .rev()
                .find(|t| t != ct && (0..n).any(|i| g.nodes[i].ty == *t && masks.iter().any(|m| m[i])));
            if let Some(tt) = target {
                let any = Filter::ConstrainedBy { id: ct.clone() };
                ex.push((
                    format!("the {tt} nodes that some {ct} node constrains"),
                    Filter::And {
                        args: vec![
                            Filter::Type {
                                types: vec![tt.clone()],
                            },
                            any.clone(),
                        ],
                    },
                ));
                ex.push((
                    format!("the {ct} nodes together with the {tt} nodes they constrain"),
                    Filter::Or {
                        args: vec![
                            Filter::Type {
                                types: vec![ct.clone()],
                            },
                            Filter::And {
                                args: vec![Filter::Type { types: vec![tt] }, any],
                            },
                        ],
                    },
                ));
            }
        }
        if let Some(i) = pick(
            &(0..n)
                .filter(|&i| g.edges.iter().any(|e| e.from == i && e.ty == r.constrains))
                .collect::<Vec<_>>(),
            2,
            3,
        ) {
            ex.push((
                format!("what does \"{}\" constrain", title(g, i)),
                Filter::ConstrainedBy {
                    id: g.nodes[i].id.clone(),
                },
            ));
        }
    }
    ex
}

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(singular)
        .collect()
}

/// Nodes whose title or id the request mentions (best first, at most `k`).
fn mentioned(g: &Graph, query: &str, k: usize) -> Vec<usize> {
    let ql = query.to_lowercase();
    let qt = tokens(query);
    let mut v: Vec<(usize, usize)> = vec![];
    for (i, n) in g.nodes.iter().enumerate() {
        let (t, id) = (n.label.to_lowercase(), n.id.to_lowercase());
        let score = if (t.len() >= 3 && ql.contains(&t)) || ql.contains(&id) {
            1000 + t.len().max(id.len())
        } else {
            let tt: Vec<String> = tokens(&n.label).into_iter().filter(|w| w.len() >= 3).collect();
            let hit = tt.iter().filter(|w| qt.contains(w)).count();
            if !tt.is_empty() && hit * 2 >= tt.len() && tt.iter().any(|w| w.len() >= 4 && qt.contains(w)) {
                hit * 100 / tt.len() + hit
            } else {
                0
            }
        };
        if score > 0 {
            v.push((score, i));
        }
    }
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().take(k).map(|x| x.1).collect()
}

/// System prompt specialised to `g`: graph summary, DSL reference (derived from [`Filter`]), rules and
/// worked examples drawn from the graph's own types and ids.
pub fn system_prompt(g: &Graph) -> String {
    system_prompt_for(g, "")
}

/// Like [`system_prompt`], plus the nodes (ids and titles) the request mentions, so the model can quote
/// their ids exactly even in graphs too large to list.
pub fn system_prompt_for(g: &Graph, query: &str) -> String {
    let mut s = String::from(
        "You translate a user's request about a graph into ONE filter expression in a small JSON DSL. \
         The filter selects which nodes stay visible.\n\
         Reply with the JSON object only: no markdown fences, no explanation, no comments.\n\n\
         # The graph\n",
    );
    s.push_str(&graph_summary(g));
    let named = mentioned(g, query, 8);
    if !named.is_empty() {
        s.push_str("\nNodes the request mentions (use these exact ids):\n");
        for i in named {
            s.push_str(&format!("- {} ({})\n", node_line(g, i), g.nodes[i].ty));
        }
    }
    s.push_str("\n# Filter DSL (every filter is a JSON object with an \"op\" field)\n");
    s.push_str(&dsl_reference(has_constraint_support(g)));
    s.push_str(
        "\n# Rules\n\
         - Use ONLY the node types, edge types and node ids listed above, spelled exactly. Node types and edge types \
         are not node ids: `type` takes node types, `edge_type` takes edge types, `neighbourhood`/`reach`/`group`/\
         `path` take node ids.\n\
         - Find a node id from its title in the lists above; quote ids exactly (case-sensitive). If the id is \
         not listed anywhere, put the node's exact title in the id field instead.\n\
         - Every type/node the request names must appear in the filter; plural nouns are types (\"API contracts\" -> \
         `api_contract`).\n\
         - \"X and Y\" nodes of different types: ONE `type` filter with both types, or an `or`. Combine conditions \
         with `and`/`or`/`not`; `and`/`or` need an `args` array, `not` needs a single `arg`.\n\
         - Dependencies / what X needs / upstream: `reach`, direction `out`. Dependents / what needs X / impact of \
         changing X: `reach`, direction `in`. \"needs\", \"requires\", \"relies on\", \"uses\", \"comes before\" all mean \
         direction `out`. Set `edge_types` to the dependency edge type. Leave `depth` null unless the user gives a \
         number of steps; \"directly\" / \"immediately\" means `depth` 1. \"X and everything...\" keeps X \
         (`include_self` true); \"without X itself\" / \"what depends on X\" drops it (false).\n\
         - \"X of/in/under/belonging to feature F\": `and` of `type` X and `group` F. \"around\" / \"next to\" / \"N hops\" \
          / \"connected to\": `neighbourhood` (`depth` 1 = directly next to).\n\
         - Keywords and topics: `search`. Substring of an id: `text`.\n",
    );
    if has_constraint_support(g) {
        s.push_str(
            "- `constrained_by` takes ONE node id, or a node TYPE (\"constrained by any policy\" = `constrained_by` with \
             id `policy`).\n\
             - Only nodes of one type that are constrained by given nodes: `and` of the `type` and that `or`. \
             \"Constrained\" / \"has constraints\" with no specific constraining node means `has_constraints`; \
             `constrained_by` only when a specific node is named.\n",
        );
    }
    s.push_str("\n# Examples (request -> filter)\n");
    for (qn, f) in examples(g) {
        s.push_str(&format!("Request: {qn}\nFilter: {}\n\n", q(&f)));
    }
    s
}

// ---------------------------------------------------------------------------------------------
// JSON extraction

/// Scan an object starting at `start` (a `{`), tolerating mismatched or missing closers (a common 7B-model
/// slip such as `{"a":[{"b":1]}}`): a wrong closer is replaced by the right one, an unterminated tail is closed.
fn scan_object(text: &str, start: usize) -> String {
    let (mut out, mut stack) = (String::new(), Vec::<char>::new());
    let (mut in_str, mut esc) = (false, false);
    for c in text[start..].chars() {
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '{' => {
                stack.push('}');
                out.push(c);
            }
            '[' => {
                stack.push(']');
                out.push(c);
            }
            '}' | ']' => {
                out.push(stack.pop().unwrap_or(c));
                if stack.is_empty() {
                    return out;
                }
            }
            _ => out.push(c),
        }
    }
    if in_str {
        out.push('"');
    }
    out.extend(stack.iter().rev());
    out
}

/// Find the first JSON object in model output, ignoring markdown fences and prose. Slightly malformed
/// brackets are repaired; an object that mentions `"op"` but still does not parse yields `None` (never a
/// nested fragment of it).
pub fn extract_json(text: &str) -> Option<String> {
    let mut start = 0;
    while let Some(off) = text[start..].find('{') {
        let s = start + off;
        let cand = scan_object(text, s);
        if serde_json::from_str::<Value>(&cand).is_ok() {
            return Some(cand);
        }
        if cand.contains("\"op\"") {
            return None;
        }
        start = s + 1;
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Validation

fn lev(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let c = usize::from(a[i - 1] != b[j - 1]);
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + c));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Up to `k` node ids that look most like `want` (edit distance on id and title, substring bonus).
fn nearest_ids(g: &Graph, want: &str, k: usize) -> Vec<String> {
    let w = want.to_lowercase();
    let mut v: Vec<(usize, &str)> = g
        .nodes
        .iter()
        .map(|n| {
            let (id, t) = (n.id.to_lowercase(), n.label.to_lowercase());
            let mut d = lev(&w, &id).min(lev(&w, &t));
            if !w.is_empty() && (id.contains(&w) || w.contains(&id) || t.contains(&w)) {
                d = d.min(1);
            }
            (d, n.id.as_str())
        })
        .collect();
    v.sort();
    let limit = (w.len() / 2).max(3);
    v.into_iter()
        .take(k)
        .filter(|x| x.0 <= limit)
        .map(|x| x.1.to_string())
        .collect()
}

fn singular(t: &str) -> String {
    let t = t.to_lowercase();
    if let Some(s) = t.strip_suffix("ies") {
        format!("{s}y")
    } else if let Some(s) = t.strip_suffix('s') {
        s.to_string()
    } else {
        t
    }
}

fn list(v: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    v.into_iter()
        .map(|s| s.as_ref().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

struct Ctx<'a> {
    g: &'a Graph,
    node_types: Vec<String>,
    edge_types: Vec<String>,
    errs: Vec<String>,
}

impl Ctx<'_> {
    fn err(&mut self, path: &str, msg: String) {
        self.errs
            .push(if path.is_empty() { msg } else { format!("{path}: {msg}") });
    }

    /// Normalise a type list in place (string -> array, case, plural) and check each name.
    fn types_field(&mut self, path: &str, v: &mut Value, node_types: bool) {
        if let Value::String(s) = v {
            *v = json!([s]);
        }
        let Value::Array(a) = v else {
            self.err(path, "must be an array of strings".into());
            return;
        };
        let (valid, kind) = if node_types {
            (self.node_types.clone(), "node type")
        } else {
            (self.edge_types.clone(), "edge type")
        };
        for item in a.iter_mut() {
            let Some(s) = item.as_str() else {
                self.err(path, "must contain only strings".into());
                continue;
            };
            if valid.iter().any(|t| t == s) {
                continue;
            }
            if let Some(t) = valid
                .iter()
                .find(|t| t.to_lowercase() == singular(s) || t.to_lowercase() == s.to_lowercase())
            {
                *item = json!(t);
                continue;
            }
            let mut m = format!("unknown {kind} '{s}'. Valid {kind}s: {}.", list(&valid));
            let other = if node_types { &self.edge_types } else { &self.node_types };
            if other.iter().any(|t| t == s) {
                m.push_str(if node_types {
                    " (that is an EDGE type; use op `edge_type` to match nodes with such edges)"
                } else {
                    " (that is a NODE type; use op `type` to match nodes of that type)"
                });
            } else if self.g.index_of(s).is_some() {
                m.push_str(" (that is a node id, not a type)");
            }
            self.err(path, m);
        }
    }

    /// Check a node id (normalising case); explain type/title/fuzzy mistakes.
    fn id_field(&mut self, path: &str, op: &str, v: &mut Value) {
        let Some(s) = v.as_str().map(str::to_owned) else {
            self.err(path, "must be a single node id string".into());
            return;
        };
        if self.g.index_of(&s).is_some() {
            return;
        }
        let lower = s.to_lowercase();
        let ci: Vec<&str> = self
            .g
            .nodes
            .iter()
            .filter(|n| n.id.to_lowercase() == lower)
            .map(|n| n.id.as_str())
            .collect();
        if ci.len() == 1 {
            *v = json!(ci[0]);
            return;
        }
        let by_title: Vec<&str> = self
            .g
            .nodes
            .iter()
            .filter(|n| n.label.to_lowercase() == lower)
            .map(|n| n.id.as_str())
            .collect();
        if by_title.len() == 1 {
            *v = json!(by_title[0]);
            return;
        }
        if by_title.len() > 1 {
            self.err(
                path,
                format!("'{s}' is the title of several nodes; use one id: {}.", list(by_title)),
            );
            return;
        }
        let type_hit = self
            .node_types
            .iter()
            .find(|t| **t == s || t.to_lowercase() == singular(&s));
        let m = if let Some(t) = type_hit {
            let ids: Vec<&str> = self
                .g
                .nodes
                .iter()
                .filter(|n| n.ty == *t)
                .map(|n| n.id.as_str())
                .take(SMALL_TYPE)
                .collect();
            format!(
                "'{s}' is a node TYPE, but `{op}` needs a node id. Node ids of type {t}: {}.",
                list(ids)
            )
        } else {
            let near = nearest_ids(self.g, &s, 5);
            if near.is_empty() {
                format!(
                    "unknown node id '{s}' (no similar ids; ids look like {}).",
                    self.g.nodes[0].id
                )
            } else {
                format!("unknown node id '{s}'. Did you mean: {}?", list(near))
            }
        };
        self.err(path, m);
    }

    /// `{"op":"constrained_by","id":<node type>}` (a frequent model slip, and a natural request: "constrained by
    /// any policy") becomes an `or` of one `constrained_by` per node of that type.
    fn expand_type_constraint(&self, v: &Value) -> Option<Value> {
        let o = v.as_object()?;
        if o.get("op")?.as_str()? != "constrained_by" {
            return None;
        }
        let id = o.get("id")?.as_str()?;
        if self.g.index_of(id).is_some() {
            return None;
        }
        let t = self
            .node_types
            .iter()
            .find(|t| t.as_str() == id || t.to_lowercase() == singular(id))?;
        let args: Vec<Value> = self
            .g
            .nodes
            .iter()
            .filter(|n| n.ty == *t)
            .map(|n| json!({"op": "constrained_by", "id": n.id}))
            .collect();
        Some(json!({"op": "or", "args": args}))
    }

    fn walk(&mut self, path: &str, v: &mut Value, protos: &[(Filter, Vec<(String, bool)>)]) {
        if let Some(rep) = self.expand_type_constraint(v) {
            *v = rep;
            if let Some(a) = v["args"].as_array() {
                if a.is_empty() {
                    self.err(path, "no nodes of that type".into());
                }
            }
            return;
        }
        let Some(obj) = v.as_object_mut() else {
            self.err(path, "a filter must be a JSON object like {\"op\": ..., ...}".into());
            return;
        };
        let Some(op) = obj.get("op").and_then(Value::as_str).map(str::to_owned) else {
            self.err(path, format!("missing \"op\". Valid ops: {}.", list(ops())));
            return;
        };
        let Some((proto, fields)) = protos.iter().find(|p| op_of(&p.0) == op) else {
            let near: Vec<String> = {
                let mut o: Vec<(usize, String)> = ops().into_iter().map(|x| (lev(&op, &x), x)).collect();
                o.sort();
                o.into_iter().take(2).filter(|x| x.0 <= 4).map(|x| x.1).collect()
            };
            let hint = if near.is_empty() {
                String::new()
            } else {
                format!(" Closest: {}.", list(near))
            };
            self.err(path, format!("unknown op '{op}'. Valid ops: {}.{hint}", list(ops())));
            return;
        };
        let names: Vec<&str> = fields.iter().map(|f| f.0.as_str()).collect();
        let describe = || {
            let l: Vec<String> = fields
                .iter()
                .map(|f| format!("{}{}", f.0, if f.1 { " (required)" } else { " (optional)" }))
                .collect();
            if l.is_empty() {
                "no fields".to_string()
            } else {
                l.join(", ")
            }
        };
        let here = |p: &str, op: &str| {
            if p.is_empty() {
                format!("op {op}")
            } else {
                format!("{p} (op {op})")
            }
        };
        let unknown: Vec<String> = obj
            .keys()
            .filter(|k| *k != "op" && !names.contains(&k.as_str()))
            .cloned()
            .collect();
        for k in &unknown {
            let hint = names
                .iter()
                .filter(|n| lev(n, k) <= 2 || n.starts_with(k.as_str()) || k.starts_with(**n))
                .collect::<Vec<_>>();
            let h = if hint.is_empty() {
                String::new()
            } else {
                format!(" Did you mean `{}`?", hint[0])
            };
            self.err(
                &here(path, &op),
                format!("unknown field '{k}'; this op takes: {}.{h}", describe()),
            );
        }
        for (name, required) in fields {
            if *required && !obj.contains_key(name) {
                self.err(
                    &here(path, &op),
                    format!("missing required field '{name}'; this op takes: {}.", describe()),
                );
            }
        }
        let fpath = |n: &str| {
            if path.is_empty() {
                format!("{op}.{n}")
            } else {
                format!("{path}.{n}")
            }
        };
        // Semantic checks per field.
        for name in names.iter().copied() {
            let Some(val) = obj.get_mut(name) else { continue };
            let p = fpath(name);
            match (op.as_str(), name) {
                ("type", "types") => self.types_field(&p, val, true),
                (_, "edge_types") | ("edge_type", "types") => self.types_field(&p, val, false),
                (_, "id" | "from" | "to") => self.id_field(&p, &op, val),
                ("text" | "search", "text") => {
                    if !val.as_str().is_some_and(|s| !s.trim().is_empty()) {
                        self.err(&p, "must be a non-empty string".into());
                    }
                }
                (_, "depth" | "max_len") => {
                    if !(val.is_null() && name == "depth") && val.as_u64().is_none() {
                        self.err(&p, "must be a non-negative integer".into());
                    }
                }
                ("reach", "direction") => {
                    if !matches!(val.as_str(), Some("out" | "in" | "both")) {
                        self.err(
                            &p,
                            "must be \"out\" (dependencies), \"in\" (dependents) or \"both\"".into(),
                        );
                    }
                }
                ("and" | "or", "args") => match val {
                    Value::Array(a) if !a.is_empty() => {
                        for (i, x) in a.iter_mut().enumerate() {
                            self.walk(&format!("{p}[{i}]"), x, protos);
                        }
                    }
                    _ => self.err(&p, "must be a non-empty array of filters".into()),
                },
                ("not", "arg") => self.walk(&p, val, protos),
                _ => {}
            }
        }
        let _ = proto;
        if matches!(op.as_str(), "constrained_by" | "has_constraints") && !has_constraint_support(self.g) {
            self.err(
                path,
                "this graph has no constraints (no constraint edges or constraint strings); do not use this op".into(),
            );
        }
        if op == "path" && obj.get("from") == obj.get("to") {
            self.err(path, "path `from` and `to` must be two different nodes".into());
        }
    }
}

/// Parse model output (a JSON object, already extracted) into a filter, checking it against `g`.
/// Light normalisation is applied silently (single string -> array, case/plural of type names, node
/// title or case-different id -> id). Errors are human/LLM-readable messages.
pub fn validate(g: &Graph, json: &str) -> Result<Filter, Vec<String>> {
    let mut v: Value = serde_json::from_str(json).map_err(|e| vec![format!("not valid JSON: {e}")])?;
    let protos: Vec<_> = catalog()
        .into_iter()
        .map(|f| {
            let fl = fields_of(&f);
            (f, fl)
        })
        .collect();
    let mut c = Ctx {
        g,
        node_types: g.node_types().into_iter().collect(),
        edge_types: g.edge_types().into_iter().collect(),
        errs: vec![],
    };
    c.walk("", &mut v, &protos);
    let mut seen = HashSet::new();
    let mut errs: Vec<String> = c.errs.into_iter().filter(|e| seen.insert(e.clone())).collect();
    if errs.is_empty() {
        match serde_json::from_value::<Filter>(v) {
            Ok(f) => return Ok(f),
            Err(e) => errs.push(format!("invalid filter shape: {e}")),
        }
    }
    Err(errs)
}

// ---------------------------------------------------------------------------------------------
// Repair loop

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Msg {
    pub role: Role,
    pub content: String,
}

#[derive(Debug)]
pub struct Resolved {
    pub filter: Filter,
    /// Normalised JSON of `filter` (what the UI should show).
    pub json: String,
    /// Model calls made (1 = first try).
    pub attempts: usize,
}

#[derive(Debug)]
pub struct Failure {
    pub attempts: usize,
    /// Last validation errors, or the transport error from `complete`.
    pub errors: Vec<String>,
    /// Last raw model reply ("" if the completion itself failed).
    pub reply: String,
}

/// Is there a `reach` whose `include_self` (or, via `has_unbounded_reach`, `depth`) matches `pred`?
fn has_reach(f: &Filter, pred: fn(bool) -> bool) -> bool {
    match f {
        Filter::Reach { include_self, .. } => pred(*include_self),
        Filter::And { args } | Filter::Or { args } => args.iter().any(|a| has_reach(a, pred)),
        Filter::Not { arg } => has_reach(arg, pred),
        _ => false,
    }
}

fn has_unbounded_reach(f: &Filter) -> bool {
    match f {
        Filter::Reach { depth, .. } => depth.is_none(),
        Filter::And { args } | Filter::Or { args } => args.iter().any(has_unbounded_reach),
        Filter::Not { arg } => has_unbounded_reach(arg),
        _ => false,
    }
}

/// Valid-but-suspicious shapes: `reach` over every edge type, `and` of several `constrained_by`.
fn structure_hints(g: &Graph, f: &Filter, out: &mut Vec<String>) {
    match f {
        Filter::Reach { edge_types, .. } if edge_types.is_empty() && !g.rules.depends.is_empty() => out.push(format!(
            "`reach` with empty edge_types follows every edge type (contains, constrains, ...); for dependencies or \
             dependents set edge_types to [\"{}\"]",
            g.rules.depends
        )),
        Filter::And { args } => {
            if args
                .iter()
                .filter(|a| matches!(a, Filter::ConstrainedBy { .. }))
                .count()
                >= 2
            {
                out.push(
                    "`and` of several `constrained_by` keeps only nodes constrained by ALL of them; to match nodes \
                     constrained by ANY of them, put them in an `or`"
                        .into(),
                );
            }
            args.iter().for_each(|a| structure_hints(g, a, out));
        }
        Filter::Or { args } => args.iter().for_each(|a| structure_hints(g, a, out)),
        Filter::Not { arg } => structure_hints(g, arg, out),
        _ => {}
    }
}

fn mentions_word(hay: &str, needle: &str) -> bool {
    let mut from = 0;
    while let Some(p) = hay[from..].find(needle) {
        let (a, b) = (from + p, from + p + needle.len());
        let before = hay[..a].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = hay[b..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = a + 1;
    }
    false
}

/// Soft check: things the request names that the filter ignores (nodes by full title, node types in
/// the plural). Heuristic, so [`resolve`] only uses it to trigger a repair, never to fail.
pub fn omissions(g: &Graph, query: &str, f: &Filter) -> Vec<String> {
    let q = query.to_lowercase().replace("our", "or");
    let used = serde_json::to_string(f).unwrap();
    let mut out = vec![];
    structure_hints(g, f, &mut out);
    let wants_direct = ["direct", "immediate"].iter().any(|w| q.contains(w))
        && !["transitive", "indirect", "recursive", "any depth"]
            .iter()
            .any(|w| q.contains(w));
    if ["itself", "not include", "excluding", "except "]
        .iter()
        .any(|w| q.contains(w))
        && has_reach(f, |r| r)
    {
        out.push("the request excludes the starting node itself: set `include_self` to false".into());
    }
    if wants_direct && has_unbounded_reach(f) {
        out.push("the request asks for direct/immediate relations only: set `depth` to 1".into());
    }
    for n in &g.nodes {
        let t = n.label.to_lowercase();
        if t.len() >= 4 && mentions_word(&q, &t) && !used.contains(&format!("\"{}\"", n.id)) {
            out.push(format!(
                "the request names \"{}\" ({}, a {}), but the filter never uses that id. Containers (feature, layer) \
                 restrict with `and` + {{\"op\":\"group\",\"id\":\"{}\"}}; otherwise use it in `neighbourhood`, \
                 `reach` or `path`",
                n.label, n.id, n.ty, n.id
            ));
        }
    }
    for t in g.node_types() {
        let words = t.replace('_', " ");
        let plural = if let Some(stem) = words.strip_suffix('y') {
            format!("{stem}ies")
        } else {
            format!("{words}s")
        };
        if mentions_word(&q, &plural) && !used.contains(&format!("\"{t}\"")) {
            out.push(format!(
                "the request mentions {plural}, but the filter never uses node type \"{t}\""
            ));
        }
    }
    out
}

/// What to do after a reply was fed to a [`Session`].
#[derive(Debug)]
pub enum Step {
    /// The reply was unusable; `errors` is what the model is told. Send [`Session::messages`] again.
    Retry {
        errors: Vec<String>,
    },
    Done(Resolved),
    Failed(Failure),
}

/// The repair loop as a state machine, so sync and async callers share one implementation:
/// send `system()` + `messages()` to the model, pass the outcome to `feed`, repeat while it says `Retry`.
pub struct Session {
    system: String,
    query: String,
    msgs: Vec<Msg>,
    attempts: usize,
    max_repairs: usize,
}

impl Session {
    pub fn new(g: &Graph, query: &str, max_repairs: usize) -> Self {
        Session {
            system: system_prompt_for(g, query),
            query: query.to_string(),
            msgs: vec![Msg {
                role: Role::User,
                content: format!("Request: {query}\nFilter:"),
            }],
            attempts: 0,
            max_repairs,
        }
    }
    pub fn system(&self) -> &str {
        &self.system
    }
    /// Alternating user/assistant list ending with a user message.
    pub fn messages(&self) -> &[Msg] {
        &self.msgs
    }
    /// Model calls made so far.
    pub fn attempts(&self) -> usize {
        self.attempts
    }
    /// Total model calls allowed.
    pub fn max_attempts(&self) -> usize {
        self.max_repairs + 1
    }
    /// Feed the outcome of the last model call (`Err` = transport error, which ends the session).
    pub fn feed(&mut self, g: &Graph, reply: Result<String, String>) -> Step {
        self.attempts += 1;
        let attempts = self.attempts;
        let reply = match reply {
            Ok(r) => r,
            Err(e) => {
                return Step::Failed(Failure {
                    attempts,
                    errors: vec![e],
                    reply: String::new(),
                })
            }
        };
        let checked = match extract_json(&reply) {
            None => Err(vec![
                "no JSON object found in the reply; reply with one JSON object only".to_string(),
            ]),
            Some(j) => validate(g, &j),
        };
        let errors = match checked {
            Ok(f) => {
                let soft = omissions(g, &self.query, &f);
                if soft.is_empty() || attempts > self.max_repairs {
                    let json = op_first(&serde_json::to_value(&f).unwrap());
                    return Step::Done(Resolved {
                        filter: f,
                        json,
                        attempts,
                    });
                }
                soft
            }
            Err(e) => e,
        };
        if attempts > self.max_repairs {
            return Step::Failed(Failure {
                attempts,
                errors,
                reply,
            });
        }
        self.msgs.push(Msg {
            role: Role::Assistant,
            content: reply,
        });
        self.msgs.push(Msg {
            role: Role::User,
            content: format!(
                "That filter has problems:\n{}\nFix them (if the filter is already right, say so by repeating it) and reply with the corrected JSON object only.",
                errors.iter().map(|e| format!("- {e}")).collect::<Vec<_>>().join("\n")
            ),
        });
        Step::Retry { errors }
    }
}

/// Ask the model, validate, and on failure feed the exact errors back (up to `max_repairs` extra
/// calls). `complete(system, messages)` takes the system prompt and an alternating
/// user/assistant list ending with a user message, and returns the assistant text.
pub fn resolve(
    g: &Graph,
    mut complete: impl FnMut(&str, &[Msg]) -> Result<String, String>,
    query: &str,
    max_repairs: usize,
) -> Result<Resolved, Failure> {
    let mut s = Session::new(g, query, max_repairs);
    loop {
        let reply = complete(s.system(), s.messages());
        match s.feed(g, reply) {
            Step::Retry { .. } => {}
            Step::Done(r) => return Ok(r),
            Step::Failed(f) => return Err(f),
        }
    }
}

/// Matched node ids (convenience for callers/tests).
pub fn matched_ids(g: &Graph, f: &Filter) -> Vec<String> {
    f.eval(g)
        .into_iter()
        .enumerate()
        .filter(|x| x.1)
        .map(|x| g.nodes[x.0].id.clone())
        .collect()
}
