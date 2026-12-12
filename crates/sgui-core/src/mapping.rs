//! Mapping config: tells the loader where ids/labels/types/links live and how types are styled.
use crate::model::{Edge, Graph, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TypeStyle {
    pub color: String,
    #[serde(default)]
    pub shape: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Mapping {
    /// Node field holding the id / label / type. Label falls back to the id.
    pub id_field: String,
    pub label_field: String,
    pub type_field: String,
    /// Node field holding `{ edge_type: [target ids] }` (specgraph style). Empty = unused.
    pub links_field: String,
    /// Generic style top-level edge list: array under `edges_field` of `{source,target,type}`.
    pub edges_field: String,
    pub source_field: String,
    pub target_field: String,
    pub edge_type_field: String,
    /// Edge type meaning "parent contains child" / "constrainer constrains target"; field of own constraint strings. Empty = unused.
    pub contains_edge: String,
    pub constrains_edge: String,
    pub constraints_field: String,
    /// Layer rule (upstream layer propagation): dependency / supersedes edge types, the node type that
    /// propagates over dependencies, the grouping types followed upwards, the decision type. Empty = off.
    pub depends_edge: String,
    pub supersedes_edge: String,
    pub layer_type: String,
    pub grouping_types: Vec<String>,
    pub decision_type: String,
    pub styles: BTreeMap<String, TypeStyle>,
}

impl Default for Mapping {
    fn default() -> Self {
        Self::specgraph()
    }
}

impl Mapping {
    pub fn specgraph() -> Self {
        let s = |c: &str, sh: &str| TypeStyle {
            color: c.into(),
            shape: sh.into(),
        };
        let styles = [
            ("feature", s("#4e79a7", "hexagon")),
            ("layer", s("#76b7b2", "hexagon")),
            ("behavior", s("#59a14f", "circle")),
            ("decision", s("#f28e2b", "diamond")),
            ("domain", s("#b07aa1", "circle")),
            ("policy", s("#e15759", "square")),
            ("foundation", s("#9c755f", "square")),
            ("data_model", s("#edc948", "square")),
            ("api_contract", s("#ff9da7", "diamond")),
            ("ui_contract", s("#bab0ac", "diamond")),
            ("design_token", s("#86bcb6", "circle")),
            ("artifact", s("#d4a6c8", "square")),
            ("equivalence_contract", s("#d37295", "diamond")),
            ("pipeline", s("#a0cbe8", "hexagon")),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        Mapping {
            id_field: "id".into(),
            label_field: "title".into(),
            type_field: "type".into(),
            links_field: "links".into(),
            edges_field: String::new(),
            source_field: "source".into(),
            target_field: "target".into(),
            edge_type_field: "type".into(),
            contains_edge: "contains".into(),
            constrains_edge: "constrains".into(),
            constraints_field: "constraints".into(),
            depends_edge: "depends_on".into(),
            supersedes_edge: "supersedes".into(),
            layer_type: "layer".into(),
            grouping_types: vec!["feature".into(), "layer".into()],
            decision_type: "decision".into(),
            styles,
        }
    }
    /// `{ "nodes": [..], "edges": [{source,target,type}] }`
    pub fn generic() -> Self {
        Mapping {
            label_field: "label".into(),
            links_field: String::new(),
            edges_field: "edges".into(),
            styles: BTreeMap::new(),
            depends_edge: String::new(),
            supersedes_edge: String::new(),
            layer_type: String::new(),
            grouping_types: vec![],
            decision_type: String::new(),
            ..Self::specgraph()
        }
    }
    /// Style for a type; unknown types get a stable palette colour.
    pub fn style(&self, ty: &str) -> TypeStyle {
        self.styles.get(ty).cloned().unwrap_or_else(|| {
            const PAL: [&str; 8] = [
                "#4e79a7", "#f28e2b", "#e15759", "#76b7b2", "#59a14f", "#edc948", "#b07aa1", "#9c755f",
            ];
            let h = ty
                .bytes()
                .fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
            TypeStyle {
                color: PAL[h % PAL.len()].into(),
                shape: "circle".into(),
            }
        })
    }
}

fn str_of(v: &Value, field: &str) -> Option<String> {
    v.get(field).and_then(Value::as_str).map(str::to_owned)
}

fn make_node(raw: &Value, m: &Mapping, id: String) -> Node {
    Node {
        label: str_of(raw, &m.label_field).unwrap_or_else(|| id.clone()),
        ty: str_of(raw, &m.type_field).unwrap_or_else(|| "node".into()),
        id,
        data: raw.clone(),
    }
}

/// Load a graph. Accepts the flattened bundle `{ "graph": {nodes:[{id}]}, "nodes": { ID: node } }`
/// or the generic `{ "nodes": [...], "edges": [...] }` form (nodes may also carry `links_field`).
pub fn load(input: &Value, m: &Mapping) -> Result<Graph, String> {
    let mut nodes: Vec<Node> = Vec::new();
    match (input.get("graph"), input.get("nodes")) {
        (Some(g), Some(Value::Object(map))) => {
            let list = g.get("nodes").and_then(Value::as_array).ok_or("graph.nodes missing")?;
            for entry in list {
                let id = str_of(entry, "id").ok_or("graph.nodes entry without id")?;
                let raw = map.get(&id).ok_or_else(|| format!("node {id} missing from bundle"))?;
                if let Some(own) = str_of(raw, &m.id_field).filter(|o| *o != id) {
                    return Err(format!("graph ref id {id} does not match node id {own}"));
                }
                nodes.push(make_node(raw, m, id));
            }
        }
        (None, Some(Value::Array(list))) => {
            // A raw specgraph `graph.json` (refs `{id, path}` without node bodies) would load as edgeless
            // untyped nodes: refuse instead of silently dropping every link.
            if !list.is_empty()
                && list
                    .iter()
                    .all(|r| r.get("path").is_some_and(Value::is_string) && r.get(&m.type_field).is_none())
            {
                return Err("this looks like a specgraph index (graph.json) without node files; \
                            serve the directory with `sgui serve <dir>` (or flatten it into a bundle)"
                    .into());
            }
            for raw in list {
                let id = str_of(raw, &m.id_field).ok_or("node without id")?;
                nodes.push(make_node(raw, m, id));
            }
        }
        _ => return Err("unrecognised graph input".into()),
    }
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if index.insert(n.id.as_str(), i).is_some() {
            return Err(format!("duplicate node id {}", n.id));
        }
    }
    let mut edges: Vec<Edge> = Vec::new();
    let mut dangling = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if !m.links_field.is_empty() {
        for (i, n) in nodes.iter().enumerate() {
            if let Some(Value::Object(links)) = n.data.get(&m.links_field) {
                for (ty, targets) in links {
                    for t in targets.as_array().into_iter().flatten().filter_map(Value::as_str) {
                        match index.get(t) {
                            // upstream `uniqueTargets`: repeated targets count once
                            Some(&j) if seen.insert((i, j, ty.clone())) => edges.push(Edge {
                                from: i,
                                to: j,
                                ty: ty.clone(),
                            }),
                            Some(_) => {}
                            None => dangling.push((n.id.clone(), ty.clone(), t.to_owned())),
                        }
                    }
                }
            }
        }
    }
    if !m.edges_field.is_empty() {
        for e in input
            .get(&m.edges_field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (Some(s), Some(t)) = (str_of(e, &m.source_field), str_of(e, &m.target_field)) else {
                continue;
            };
            if let (Some(&a), Some(&b)) = (index.get(s.as_str()), index.get(t.as_str())) {
                let ty = str_of(e, &m.edge_type_field).unwrap_or_else(|| "edge".into());
                edges.push(Edge { from: a, to: b, ty });
            }
        }
    }
    drop(index);
    let mut g = Graph::new(nodes, edges);
    g.dangling = dangling;
    g.rules = crate::constraints::ConstraintRules {
        contains: m.contains_edge.clone(),
        constrains: m.constrains_edge.clone(),
        field: m.constraints_field.clone(),
        depends: m.depends_edge.clone(),
        supersedes: m.supersedes_edge.clone(),
        layer_type: m.layer_type.clone(),
        grouping_types: m.grouping_types.clone(),
        decision_type: m.decision_type.clone(),
    };
    Ok(g)
}
