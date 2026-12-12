//! Constraints and their propagation, following upstream specgraph semantics
//! (oco-adam/specgraph, `packages/mcp/src/graph/query.ts`: `resolveEffectiveGuidance` L~726-910,
//! `resolveDirectConstrainingNodes` L~975-1030, `resolveLayerDependencies` L~1031-1085,
//! `resolveLayerGuidance` L~1109-1145, `pruneSupersededGuidance` L~1162-1210; MCP tool
//! `get_effective_constraints`; docs `website/docs/graph/edge-types.md` and `node-types/layer.md`).
//!
//! Direct rule: constrainer `X` is effective on `N` iff `X constrains M` for some `M` in
//! `{N} U contains-ancestors(N)` (downward, transitive, never upward, unioned over several parents).
//! `constrains` itself never flows over `depends_on`.
//!
//! Layer rule: from `N`, BFS (hop distance) over `depends_on` targets and over `contains` parents
//! that are grouping nodes (feature/layer). Every reached node of type `layer` (not `N`) is a
//! layer dependency at distance `d`. For each such layer `L`, every node `C` in the `contains`
//! closure of `L` (L included) contributes its direct constrainers (under the direct rule applied
//! to `C`); those constrainers become effective on `N` with `via_layers` += `L` and
//! `precedence_distance = min d`. If a constrainer is also direct on `N` it is merged
//! (origin `DirectAndLayer`, distance 0). Propagated ids (constrainers and decisions in the layer
//! closure) that are `supersedes`-targets (transitively) of another propagated id are dropped
//! (only from the layer-propagated part). Layer-contained decisions are not constraining nodes;
//! they are reported by [`propagated_decisions`]. Results are ordered by (distance, node index).
//!
//! A node's own `constraints[]` strings apply to that node only. All names (edge types, grouping
//! types, layer/decision type, strings field) come from [`crate::Mapping`]; empty disables.
use crate::model::Graph;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

/// Which edge types / node types / field carry constraint semantics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstraintRules {
    /// Edge type of containment ("" disables propagation).
    pub contains: String,
    /// Edge type of constrainer -> target ("" disables node constrainers).
    pub constrains: String,
    /// Node field holding an array of constraint strings ("" disables).
    pub field: String,
    /// Edge type of dependency, used by the layer rule ("" disables the layer rule).
    pub depends: String,
    /// Edge type of replacement, used to prune layer-propagated guidance ("" disables).
    pub supersedes: String,
    /// Node type that propagates over dependencies ("" disables the layer rule).
    pub layer_type: String,
    /// Node types whose `contains` edge to the node is followed upwards by the layer BFS.
    pub grouping_types: Vec<String>,
    /// Node type of decisions (reported by [`propagated_decisions`]; "" = none).
    pub decision_type: String,
}

impl Default for ConstraintRules {
    fn default() -> Self {
        ConstraintRules {
            contains: "contains".into(),
            constrains: "constrains".into(),
            field: "constraints".into(),
            depends: "depends_on".into(),
            supersedes: "supersedes".into(),
            layer_type: "layer".into(),
            grouping_types: vec!["feature".into(), "layer".into()],
            decision_type: "decision".into(),
        }
    }
}

/// How a constraint reaches the node (upstream `origin`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Own text, or a constrainer on the node / a `contains` ancestor.
    Direct,
    /// Only via a layer the node (transitively) depends on.
    Layer,
    /// Both of the above.
    DirectAndLayer,
}

/// One constraint applying to a node, with provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveConstraint {
    /// The node that bears the constraint: the constraining node, or the node itself for text.
    pub source: usize,
    /// `Some` for an own `constraints[]` string, `None` for a constraining node.
    pub text: Option<String>,
    /// Node path `[source, target-of-constrains, .., node]`; `[node]` for own text. Direct: downward
    /// over `contains`. Layer-only: constrainer, attach point, through the layer's closure to the
    /// layer, then back along the dependency path to the node. Shortest when several routes exist.
    pub path: Vec<usize>,
    /// True when the constraint does not apply on the node itself (via `contains` or a layer).
    pub inherited: bool,
    pub origin: Origin,
    /// Layers it came through, nearest first (empty for `Direct`).
    pub via_layers: Vec<usize>,
    /// Nearest of `via_layers`.
    pub via_layer: Option<usize>,
    /// Upstream `precedence_distance`: 0 for direct, else hops to the nearest layer.
    pub distance: usize,
}

/// A decision inside a layer the node depends on (upstream `propagated_decisions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropagatedDecision {
    pub decision: usize,
    pub via_layers: Vec<usize>,
    pub distance: usize,
}

struct Index<'a> {
    g: &'a Graph,
    parents: Vec<Vec<usize>>,
    children: Vec<Vec<usize>>,
    depends: Vec<Vec<usize>>,
    supersedes: Vec<Vec<usize>>,
    constrainers_of: Vec<Vec<usize>>,
    guidance: RefCell<HashMap<usize, Rc<Guidance>>>,
}
#[derive(Default)]
struct Guidance {
    decisions: BTreeSet<usize>,
    /// constrainer -> shortest path `[constrainer, attach, .., layer]`.
    matches: HashMap<usize, Vec<usize>>,
}

struct Resolved {
    constraints: Vec<EffectiveConstraint>,
    decisions: Vec<PropagatedDecision>,
}

fn push_unique(v: &mut Vec<usize>, x: usize) {
    if !v.contains(&x) {
        v.push(x);
    }
}

impl<'a> Index<'a> {
    fn new(g: &'a Graph) -> Self {
        let n = g.nodes.len();
        let r = &g.rules;
        let mut ix = Index {
            g,
            parents: vec![vec![]; n],
            children: vec![vec![]; n],
            depends: vec![vec![]; n],
            supersedes: vec![vec![]; n],
            constrainers_of: vec![vec![]; n],
            guidance: RefCell::new(HashMap::new()),
        };
        for e in &g.edges {
            let t = e.ty.as_str();
            if !r.contains.is_empty() && t == r.contains {
                push_unique(&mut ix.parents[e.to], e.from);
                push_unique(&mut ix.children[e.from], e.to);
            } else if !r.constrains.is_empty() && t == r.constrains {
                push_unique(&mut ix.constrainers_of[e.to], e.from);
            } else if !r.depends.is_empty() && t == r.depends {
                push_unique(&mut ix.depends[e.from], e.to);
            } else if !r.supersedes.is_empty() && t == r.supersedes {
                push_unique(&mut ix.supersedes[e.from], e.to);
            }
        }
        ix
    }

    fn layers_enabled(&self) -> bool {
        let r = &self.g.rules;
        !r.layer_type.is_empty() && !r.constrains.is_empty()
    }

    /// BFS up `contains`: (visit order incl. `node`, `down[a]` = child of `a` towards `node`).
    fn ancestry(&self, node: usize) -> (Vec<usize>, HashMap<usize, usize>) {
        let mut down = HashMap::new();
        let mut seen = vec![false; self.g.nodes.len()];
        seen[node] = true;
        let mut q = VecDeque::from([node]);
        let mut order = vec![node];
        while let Some(u) = q.pop_front() {
            for &p in &self.parents[u] {
                if !seen[p] {
                    seen[p] = true;
                    down.insert(p, u);
                    order.push(p);
                    q.push_back(p);
                }
            }
        }
        (order, down)
    }

    /// Direct rule: `(constrainer, attach, path)`, nearest attach point per constrainer, sorted.
    fn direct(&self, node: usize) -> Vec<(usize, usize, Vec<usize>)> {
        let (order, down) = self.ancestry(node);
        let mut found: Vec<(usize, usize)> = Vec::new();
        for &a in &order {
            for &c in &self.constrainers_of[a] {
                if !found.iter().any(|f| f.0 == c) {
                    found.push((c, a));
                }
            }
        }
        found.sort();
        found
            .into_iter()
            .map(|(c, attach)| {
                let mut path = vec![c, attach];
                let mut cur = attach;
                while cur != node {
                    cur = down[&cur];
                    path.push(cur);
                }
                (c, attach, path)
            })
            .collect()
    }

    /// Upstream `resolveLayerDependencies`: `(layer, distance, path node..layer)`.
    fn layer_deps(&self, node: usize) -> Vec<(usize, usize, Vec<usize>)> {
        let g = self.g;
        let mut dist: HashMap<usize, usize> = HashMap::from([(node, 0)]);
        let mut prev: HashMap<usize, usize> = HashMap::new();
        let mut q = VecDeque::from([node]);
        while let Some(u) = q.pop_front() {
            let mut nb: Vec<usize> = self.depends[u].clone();
            for &p in &self.parents[u] {
                if g.rules.grouping_types.contains(&g.nodes[p].ty) {
                    push_unique(&mut nb, p);
                }
            }
            for v in nb {
                let nd = dist[&u] + 1;
                if dist.get(&v).is_some_and(|&d| d <= nd) {
                    continue;
                }
                dist.insert(v, nd);
                prev.insert(v, u);
                q.push_back(v);
            }
        }
        let mut out = Vec::new();
        for (&c, &d) in &dist {
            if c == node || g.nodes[c].ty != g.rules.layer_type {
                continue;
            }
            let mut path = vec![c];
            let mut cur = c;
            while cur != node {
                cur = prev[&cur];
                path.push(cur);
            }
            path.reverse();
            out.push((c, d, path));
        }
        out.sort_by(|a, b| (a.1, &g.nodes[a.0].id).cmp(&(b.1, &g.nodes[b.0].id)));
        out
    }

    /// Upstream `resolveLayerGuidance` (cached per layer).
    fn layer_guidance(&self, layer: usize) -> Rc<Guidance> {
        if let Some(x) = self.guidance.borrow().get(&layer) {
            return x.clone();
        }
        // closure of `contains` below the layer; `to_layer[c]` = next node towards the layer
        let mut to_layer: HashMap<usize, usize> = HashMap::new();
        let mut closure = vec![layer];
        let mut seen = HashSet::from([layer]);
        let mut q = VecDeque::from([layer]);
        while let Some(u) = q.pop_front() {
            for &c in &self.children[u] {
                if seen.insert(c) {
                    to_layer.insert(c, u);
                    closure.push(c);
                    q.push_back(c);
                }
            }
        }
        let mut gd = Guidance::default();
        for &c in &closure {
            if !self.g.rules.decision_type.is_empty() && self.g.nodes[c].ty == self.g.rules.decision_type {
                gd.decisions.insert(c);
            }
            let mut tail = vec![];
            let mut cur = c;
            while cur != layer {
                cur = to_layer[&cur];
                tail.push(cur);
            }
            for (t, _, p) in self.direct(c) {
                // p = [t, attach, .., c]; append c -> layer
                let mut full = p;
                full.extend(&tail);
                match gd.matches.get(&t) {
                    Some(old) if old.len() <= full.len() => {}
                    _ => {
                        gd.matches.insert(t, full);
                    }
                }
            }
        }
        let rc = Rc::new(gd);
        self.guidance.borrow_mut().insert(layer, rc.clone());
        rc
    }

    fn supersedes_closure(&self, s: usize) -> HashSet<usize> {
        let mut out = HashSet::new();
        let mut seen = HashSet::from([s]);
        let mut q = VecDeque::from([s]);
        while let Some(u) = q.pop_front() {
            for &t in &self.supersedes[u] {
                if seen.insert(t) {
                    out.insert(t);
                    q.push_back(t);
                }
            }
        }
        out
    }

    fn resolve(&self, node: usize) -> Resolved {
        let g = self.g;
        let r = &g.rules;
        let mut out = Vec::new();
        if !r.field.is_empty() {
            for s in g.nodes[node]
                .data
                .get(&r.field)
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
            {
                out.push(EffectiveConstraint {
                    source: node,
                    text: Some(s.to_owned()),
                    path: vec![node],
                    inherited: false,
                    origin: Origin::Direct,
                    via_layers: vec![],
                    via_layer: None,
                    distance: 0,
                });
            }
        }
        if r.constrains.is_empty() {
            return Resolved {
                constraints: out,
                decisions: vec![],
            };
        }
        let mut nodes_part: Vec<EffectiveConstraint> = self
            .direct(node)
            .into_iter()
            .map(|(c, attach, path)| EffectiveConstraint {
                source: c,
                text: None,
                inherited: attach != node,
                path,
                origin: Origin::Direct,
                via_layers: vec![],
                via_layer: None,
                distance: 0,
            })
            .collect();
        let mut decisions = Vec::new();
        if self.layers_enabled() {
            let deps = self.layer_deps(node);
            let dist_of: HashMap<usize, usize> = deps.iter().map(|d| (d.0, d.1)).collect();
            // constrainer -> layers; decision -> layers
            let mut prop: HashMap<usize, Vec<usize>> = HashMap::new();
            let mut dec: HashMap<usize, Vec<usize>> = HashMap::new();
            let gds: Vec<Rc<Guidance>> = deps.iter().map(|d| self.layer_guidance(d.0)).collect();
            for (d, gd) in deps.iter().zip(&gds) {
                for &x in &gd.decisions {
                    push_unique(dec.entry(x).or_default(), d.0);
                }
                for &c in gd.matches.keys() {
                    push_unique(prop.entry(c).or_default(), d.0);
                    if !r.decision_type.is_empty() && g.nodes[c].ty == r.decision_type {
                        push_unique(dec.entry(c).or_default(), d.0);
                    }
                }
            }
            let cand: HashSet<usize> = prop.keys().chain(dec.keys()).copied().collect();
            let mut superseded = HashSet::new();
            if !r.supersedes.is_empty() {
                for &s in &cand {
                    for t in self.supersedes_closure(s) {
                        if t != s && cand.contains(&t) {
                            superseded.insert(t);
                        }
                    }
                }
            }
            for (&c, layers) in &prop {
                if superseded.contains(&c) {
                    continue;
                }
                // nearest layer; shortest total path as tie-break
                let mut best: Option<(usize, usize, Vec<usize>)> = None;
                for &l in layers {
                    let (_, d, dp) = deps.iter().find(|x| x.0 == l).unwrap();
                    let gp = &self.layer_guidance(l).matches[&c];
                    let mut full = gp.clone();
                    full.extend(dp.iter().rev().skip(1));
                    if best.as_ref().is_none_or(|b| (*d, full.len()) < (b.0, b.1)) {
                        best = Some((*d, full.len(), full));
                    }
                }
                let (d, _, full) = best.unwrap();
                let mut vl = layers.clone();
                vl.sort_by(|a, b| (dist_of[a], &g.nodes[*a].id).cmp(&(dist_of[b], &g.nodes[*b].id)));
                if let Some(e) = nodes_part.iter_mut().find(|e| e.source == c) {
                    e.origin = Origin::DirectAndLayer;
                    e.via_layer = vl.first().copied();
                    e.via_layers = vl;
                } else {
                    nodes_part.push(EffectiveConstraint {
                        source: c,
                        text: None,
                        path: full,
                        inherited: true,
                        origin: Origin::Layer,
                        via_layer: vl.first().copied(),
                        via_layers: vl,
                        distance: d,
                    });
                }
            }
            for (&x, layers) in &dec {
                if superseded.contains(&x) {
                    continue;
                }
                let mut vl = layers.clone();
                vl.sort_by(|a, b| (dist_of[a], &g.nodes[*a].id).cmp(&(dist_of[b], &g.nodes[*b].id)));
                decisions.push(PropagatedDecision {
                    decision: x,
                    distance: dist_of[&vl[0]],
                    via_layers: vl,
                });
            }
            decisions.sort_by_key(|d| (d.distance, d.decision));
        }
        nodes_part.sort_by_key(|e| (e.distance, e.source));
        out.extend(nodes_part);
        Resolved {
            constraints: out,
            decisions,
        }
    }
}

/// Constraints on `node`: own strings first, then constraining nodes ordered by
/// (`distance`, node index).
pub fn effective_constraints(g: &Graph, node: usize) -> Vec<EffectiveConstraint> {
    Index::new(g).resolve(node).constraints
}

/// Layer-contained / layer-constraining decisions propagated to `node` (upstream `propagated_decisions`).
pub fn propagated_decisions(g: &Graph, node: usize) -> Vec<PropagatedDecision> {
    Index::new(g).resolve(node).decisions
}

/// Edge indices (into `g.edges`) forming the propagation paths of all node-constraints on
/// `node` (the `constrains` edge, the `contains` edges, and for layer constraints the
/// `depends_on` / grouping `contains` edges back to `node`), for highlighting.
pub fn constraint_edges(g: &Graph, node: usize) -> Vec<usize> {
    let r = &g.rules;
    let mut out = Vec::new();
    let find = |a: usize, b: usize, tys: &[&String]| {
        g.edges
            .iter()
            .position(|e| e.from == a && e.to == b && tys.contains(&&e.ty))
    };
    for c in effective_constraints(g, node).iter().filter(|c| c.text.is_none()) {
        for (k, w) in c.path.windows(2).enumerate() {
            let hit = if k == 0 {
                find(w[0], w[1], &[&r.constrains])
            } else {
                let tys = [&r.contains, &r.depends];
                find(w[0], w[1], &tys).or_else(|| find(w[1], w[0], &tys))
            };
            if let Some(i) = hit {
                if !out.contains(&i) {
                    out.push(i);
                }
            }
        }
    }
    out.sort();
    out
}

/// Mask of nodes with at least one effective constraint (own text or constraining node).
pub fn has_constraints_mask(g: &Graph) -> Vec<bool> {
    let ix = Index::new(g);
    (0..g.nodes.len())
        .map(|i| !ix.resolve(i).constraints.is_empty())
        .collect()
}

/// Mask of nodes on which node `id` is an effective constraint (itself excluded).
pub fn constrained_by_mask(g: &Graph, id: &str) -> Vec<bool> {
    let Some(x) = g.index_of(id) else {
        return vec![false; g.nodes.len()];
    };
    let ix = Index::new(g);
    (0..g.nodes.len())
        .map(|i| {
            ix.resolve(i)
                .constraints
                .iter()
                .any(|c| c.text.is_none() && c.source == x)
        })
        .collect()
}
