//! Shared app state: reactive signals for UI, and a non-reactive `Sim` for the hot canvas path.
use crate::api::Setting;
use leptos::prelude::*;
use serde_json::Value;
use sgui_core::{load, Filter, Graph, Layout, Mapping, Origin, Params};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)] // `Active` is available to variants
pub enum Labels {
    Always,
    Active,
}

/// Per-variant renderer parameters.
#[derive(Clone, Copy)]
pub struct Style {
    pub labels: Labels,
    pub curved: bool,
    pub arrows: bool,
    pub node_scale: f64,
    pub grid: bool,
    pub painter: Painter,
    /// Draw non-matching (filtered-out) nodes/edges faded instead of hiding them. They are not hit-tested.
    pub dim: bool,
    /// Draw nodes as rounded-rect cards instead of mapping shapes.
    pub card: bool,
    /// Per-node metric in 0..=1 (see [`degree_metric`]); drives size and/or colour when enabled below.
    pub metric: Option<fn(&Graph) -> Vec<f64>>,
    pub size_by_metric: bool,
    pub color_by_metric: bool,
}

/// Normalised degree (0..=1) of every node; a ready-made `Style::metric`.
pub fn degree_metric(g: &Graph) -> Vec<f64> {
    let mut d = vec![0.0; g.nodes.len()];
    for e in &g.edges {
        d[e.from] += 1.0;
        d[e.to] += 1.0;
    }
    let m = d.iter().cloned().fold(1.0, f64::max);
    d.iter().map(|x| x / m).collect()
}

/// One constraint on a node, with provenance (`origin`: own | direct | inherited | layer | direct+layer).
#[derive(Clone, Debug)]
pub struct ConstraintView {
    pub label: String,
    pub source: String,
    pub path: Vec<String>,
    pub inherited: bool,
    pub origin: &'static str,
    pub layer: Option<String>,
    pub distance: usize,
}

pub type Ctx2d = web_sys::CanvasRenderingContext2d;

/// `(sim, ctx, edge, from_px, to_px, highlighted)`
pub type EdgePaint = fn(&Sim, &Ctx2d, &sgui_core::Edge, (f64, f64), (f64, f64), bool);
/// `(sim, ctx, node index, x, y, radius_px, active)`
pub type NodePaint = fn(&Sim, &Ctx2d, usize, f64, f64, f64, bool);

/// Optional paint overrides for a variant. A set edge/node hook replaces the default drawing of that element
/// (including highlight; `active` = selected or hovered; positions/radius in screen px). Hooks must leave the
/// context state as they found it (use save/restore). `animate` redraws every frame.
#[derive(Clone, Copy, Default)]
pub struct Painter {
    pub backdrop: Option<fn(&Sim, &Ctx2d, f64, f64)>,
    pub edge: Option<EdgePaint>,
    pub node: Option<NodePaint>,
    pub label_font: Option<&'static str>,
    pub animate: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            labels: Labels::Always,
            curved: false,
            arrows: true,
            node_scale: 1.0,
            grid: false,
            painter: Painter::default(),
            dim: false,
            card: false,
            metric: None,
            size_by_metric: false,
            color_by_metric: false,
        }
    }
}

pub struct View {
    pub k: f64,
    pub tx: f64,
    pub ty: f64,
}

pub struct Press {
    pub node: Option<usize>,
    pub last: (f64, f64),
    pub moved: bool,
}

pub struct Sim {
    pub graph: Graph,
    pub mapping: Mapping,
    pub layout: Layout,
    pub mask: Vec<bool>,
    pub view: View,
    pub selected: Option<usize>,
    pub hover: Option<usize>,
    pub dark: bool,
    pub style: Style,
    /// Constraint-propagation highlight (per node / per edge), empty = off.
    pub hl_nodes: Vec<bool>,
    pub hl_edges: Vec<bool>,
    /// Cached `Style::metric` values.
    pub metric: Vec<f64>,
    pub dirty: bool,
    pub needs_fit: bool,
    pub press: Option<Press>,
    pub canvas: Option<web_sys::HtmlCanvasElement>,
    /// Per-node index into `styles` (distinct type styles), cached.
    pub styles: Vec<sgui_core::TypeStyle>,
    pub node_style: Vec<u16>,
    /// Keep the view fitted while the layout settles (until the user pans, zooms or drags).
    pub auto_fit: bool,
    /// Only the live (locally simulated) region changed.
    pub dirty_live: bool,
    /// Smoothed draw time (ms), used to size the simulation slice.
    pub draw_ms: f64,
    /// Offscreen copy of the frozen part of the scene while dragging.
    pub cache: Option<(web_sys::HtmlCanvasElement, Ctx2d)>,
    pub cache_ok: bool,
    pub cache_epoch: u64,
}

impl Sim {
    pub fn new(graph: Graph, mapping: Mapping, params: Params) -> Self {
        // The layout settles incrementally in the frame loop (time-sliced), so loading never blocks the page.
        let layout = Layout::new(&graph, params);
        let mut sim = Sim {
            mask: vec![true; graph.nodes.len()],
            graph,
            mapping,
            layout,
            view: View {
                k: 1.0,
                tx: 0.0,
                ty: 0.0,
            },
            selected: None,
            hover: None,
            dark: false,
            style: Style::default(),
            hl_nodes: vec![],
            hl_edges: vec![],
            metric: vec![],
            dirty: true,
            needs_fit: true,
            press: None,
            canvas: None,
            styles: vec![],
            node_style: vec![],
            auto_fit: true,
            dirty_live: false,
            draw_ms: 0.0,
            cache: None,
            cache_ok: false,
            cache_epoch: 0,
        };
        sim.refresh_styles();
        sim
    }
    /// Cache per-node type styles (avoids per-frame lookups/allocations in the renderer).
    pub fn refresh_styles(&mut self) {
        let mut styles: Vec<sgui_core::TypeStyle> = vec![];
        let mut names: Vec<&str> = vec![];
        let mut idx = Vec::with_capacity(self.graph.nodes.len());
        for n in &self.graph.nodes {
            let t = match names.iter().position(|&x| x == n.ty) {
                Some(t) => t,
                None => {
                    names.push(&n.ty);
                    styles.push(self.mapping.style(&n.ty));
                    names.len() - 1
                }
            };
            idx.push(t as u16);
        }
        self.styles = styles;
        self.node_style = idx;
    }
    /// The layout moved: redraw only the live region while a local simulation runs, else everything.
    pub fn mark_moved(&mut self) {
        if self.layout.live().is_empty() {
            self.dirty = true;
        } else {
            self.dirty_live = true;
        }
    }
    pub fn to_screen(&self, p: [f64; 2]) -> (f64, f64) {
        (p[0] * self.view.k + self.view.tx, p[1] * self.view.k + self.view.ty)
    }
    pub fn to_world(&self, x: f64, y: f64) -> [f64; 2] {
        [(x - self.view.tx) / self.view.k, (y - self.view.ty) / self.view.k]
    }
    pub fn radius(&self, i: usize) -> f64 {
        let m = if self.style.size_by_metric {
            0.7 + 1.3 * self.metric.get(i).copied().unwrap_or(0.0)
        } else {
            1.0
        };
        self.layout.radii[i] * self.style.node_scale * m
    }
    /// Recompute the cached metric from `style.metric` (call after the graph or style changed).
    pub fn refresh_metric(&mut self) {
        self.metric = self.style.metric.map(|f| f(&self.graph)).unwrap_or_default();
        self.refresh_styles();
        self.dirty = true;
    }
    /// Topmost visible node under canvas-relative pixel (x, y).
    pub fn hit(&self, x: f64, y: f64) -> Option<usize> {
        let w = self.to_world(x, y);
        (0..self.graph.nodes.len()).rev().filter(|&i| self.mask[i]).find(|&i| {
            let p = self.layout.pos[i];
            let r = self.radius(i) + 3.0 / self.view.k;
            (p[0] - w[0]).powi(2) + (p[1] - w[1]).powi(2) <= r * r
        })
    }
    pub fn fit(&mut self, w: f64, h: f64) {
        let pts: Vec<[f64; 2]> = (0..self.graph.nodes.len())
            .filter(|&i| self.mask[i])
            .map(|i| self.layout.pos[i])
            .collect();
        if pts.is_empty() || w <= 0.0 || h <= 0.0 {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in &pts {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
        let (bw, bh) = ((x1 - x0).max(1.0) + 80.0, (y1 - y0).max(1.0) + 80.0);
        let k = (w / bw).min(h / bh).clamp(0.05, 1.5);
        self.view = View {
            k,
            tx: w / 2.0 - k * (x0 + x1) / 2.0,
            ty: h / 2.0 - k * (y0 + y1) / 2.0,
        };
        self.dirty = true;
    }
}

#[derive(Clone, Copy)]
pub struct Ctx {
    pub sim: StoredValue<Sim, LocalStorage>,
    pub theme_pref: RwSignal<String>,
    pub system_dark: RwSignal<bool>,
    pub ready: RwSignal<bool>,
    pub total: RwSignal<usize>,
    pub visible: RwSignal<usize>,
    pub selected: RwSignal<String>,
    pub selected_json: RwSignal<String>,
    pub params: RwSignal<Params>,
    pub node_ids: RwSignal<Vec<String>>,
    pub edge_types: RwSignal<Vec<String>>,
    pub node_types: RwSignal<Vec<String>>,
    pub filter_text: RwSignal<String>,
    pub filter_error: RwSignal<String>,
    pub settings: RwSignal<Vec<Setting>>,
    pub settings_status: RwSignal<String>,
    pub llm_input: RwSignal<String>,
    pub llm_busy: RwSignal<bool>,
    pub llm_error: RwSignal<String>,
    pub path_info: RwSignal<String>,
    /// Graph has any constraint (own strings or `constrains` edges).
    pub has_constraints: RwSignal<bool>,
    /// Highlight the propagation path of the selected node's constraints on the canvas.
    pub constraint_hl: RwSignal<bool>,
}

impl Default for Ctx {
    fn default() -> Self {
        Self::new()
    }
}

impl Ctx {
    pub fn new() -> Self {
        let sim = Sim::new(Graph::default(), Mapping::generic(), Params::default());
        Ctx {
            sim: StoredValue::new_local(sim),
            theme_pref: RwSignal::new("auto".to_owned()),
            system_dark: RwSignal::new(false),
            ready: RwSignal::new(false),
            total: RwSignal::new(0),
            visible: RwSignal::new(0),
            selected: RwSignal::new(String::new()),
            selected_json: RwSignal::new(String::new()),
            params: RwSignal::new(Params::default()),
            node_ids: RwSignal::new(vec![]),
            edge_types: RwSignal::new(vec![]),
            node_types: RwSignal::new(vec![]),
            filter_text: RwSignal::new(String::new()),
            filter_error: RwSignal::new(String::new()),
            settings: RwSignal::new(vec![]),
            settings_status: RwSignal::new(String::new()),
            llm_input: RwSignal::new(String::new()),
            llm_busy: RwSignal::new(false),
            llm_error: RwSignal::new(String::new()),
            path_info: RwSignal::new(String::new()),
            has_constraints: RwSignal::new(false),
            constraint_hl: RwSignal::new(false),
        }
    }

    pub fn dark(&self) -> bool {
        match self.theme_pref.get().as_str() {
            "dark" => true,
            "light" => false,
            _ => self.system_dark.get(),
        }
    }

    /// Replace the loaded graph from raw JSON text.
    pub fn set_graph(&self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mapping = if v.get("graph").is_some() {
            Mapping::specgraph()
        } else {
            Mapping::generic()
        };
        let g = load(&v, &mapping)?;
        let (style, dark, canvas) = self.sim.with_value(|s| (s.style, s.dark, s.canvas.clone()));
        let mut sim = Sim::new(g, mapping, self.params.get_untracked());
        sim.style = style;
        sim.dark = dark;
        sim.canvas = canvas;
        sim.refresh_metric();
        let r = &sim.graph.rules;
        let has = (!r.constrains.is_empty() && sim.graph.edges.iter().any(|e| e.ty == r.constrains))
            || (!r.field.is_empty()
                && sim.graph.nodes.iter().any(|n| {
                    n.data
                        .get(&r.field)
                        .and_then(|v| v.as_array())
                        .is_some_and(|a| !a.is_empty())
                }));
        self.has_constraints.set(has);
        self.total.set(sim.graph.nodes.len());
        self.visible.set(sim.graph.nodes.len());
        self.node_ids
            .set(sim.graph.nodes.iter().map(|n| n.id.clone()).collect());
        self.edge_types.set(
            sim.graph
                .edge_types()
                .into_iter()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
        );
        self.node_types.set(sim.graph.node_types().into_iter().collect());
        self.sim.set_value(sim);
        self.filter_text.set(String::new());
        self.filter_error.set(String::new());
        self.path_info.set(String::new());
        self.select(None);
        self.ready.set(true);
        Ok(())
    }

    /// Constraints on node `id`, resolved to ids/labels for the UI.
    pub fn constraints_of(&self, id: &str) -> Vec<ConstraintView> {
        self.sim.with_value(|s| {
            let g = &s.graph;
            let Some(i) = g.index_of(id) else { return vec![] };
            sgui_core::effective_constraints(g, i)
                .into_iter()
                .map(|c| {
                    let src = &g.nodes[c.source];
                    let origin = match (c.text.is_some(), c.origin, c.inherited) {
                        (true, _, _) => "own",
                        (_, Origin::Layer, _) => "layer",
                        (_, Origin::DirectAndLayer, _) => "direct+layer",
                        (_, _, true) => "inherited",
                        _ => "direct",
                    };
                    ConstraintView {
                        label: c.text.unwrap_or_else(|| src.label.clone()),
                        source: src.id.clone(),
                        path: c.path.iter().map(|&p| g.nodes[p].id.clone()).collect(),
                        inherited: c.inherited,
                        origin,
                        layer: c.via_layer.map(|l| g.nodes[l].id.clone()),
                        distance: c.distance,
                    }
                })
                .collect()
        })
    }

    /// Recompute the constraint highlight for the current selection and `constraint_hl`.
    pub fn refresh_constraint_hl(&self) {
        let on = self.constraint_hl.get_untracked();
        self.sim.update_value(|s| {
            s.hl_nodes.clear();
            s.hl_edges.clear();
            s.dirty = true;
            let Some(i) = s.selected.filter(|_| on) else { return };
            let g = &s.graph;
            let mut nodes = vec![false; g.nodes.len()];
            for c in sgui_core::effective_constraints(g, i)
                .iter()
                .filter(|c| c.text.is_none())
            {
                for &p in &c.path {
                    nodes[p] = true;
                }
            }
            let mut edges = vec![false; g.edges.len()];
            for e in sgui_core::constraint_edges(g, i) {
                edges[e] = true;
            }
            s.hl_nodes = nodes;
            s.hl_edges = edges;
        });
    }

    pub fn select(&self, i: Option<usize>) {
        let (id, json) = self
            .sim
            .try_update_value(|s| {
                s.selected = i;
                s.dirty = true;
                i.map(|i| {
                    (
                        s.graph.nodes[i].id.clone(),
                        serde_json::to_string_pretty(&s.graph.nodes[i].data).unwrap_or_default(),
                    )
                })
            })
            .flatten()
            .unwrap_or_default();
        self.selected.set(id);
        self.selected_json.set(json);
        self.refresh_constraint_hl();
    }

    /// Apply a DSL filter given as JSON text (empty = clear).
    pub fn apply_filter(&self, text: &str) {
        self.filter_error.set(String::new());
        let filter = if text.trim().is_empty() {
            Ok(Filter::All)
        } else {
            Filter::parse(text)
        };
        match filter {
            Err(e) => self.filter_error.set(e),
            Ok(f) => {
                let n = self.sim.try_update_value(|s| {
                    s.mask = f.eval(&s.graph);
                    s.layout.set_visible(&s.mask);
                    if s.selected.is_some_and(|i| !s.mask[i]) {
                        s.selected = None;
                    }
                    s.dirty = true;
                    s.needs_fit = true;
                    s.mask.iter().filter(|&&b| b).count()
                });
                self.visible.set(n.unwrap_or(0));
                if self.sim.with_value(|s| s.selected.is_none()) {
                    self.select(None);
                }
            }
        }
    }
}
