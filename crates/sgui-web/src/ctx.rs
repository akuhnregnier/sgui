//! Shared app state: reactive signals for UI, and a non-reactive `Sim` for the hot canvas path.
use crate::{
    api::Setting,
    bundle::{Bundle, Bundler},
    graphops::{self, SearchIndex},
    hier::{self, Hier},
    look::{self, Look},
    radial::{self, Radial},
    ui,
};
use leptos::prelude::*;
use serde_json::{json, Value};
use sgui_core::limit::Trim;
use sgui_core::{load, Filter, Graph, Layout, Mapping, Origin, Params};

/// App mode: both modes share the renderer, sidebars and bars; they differ in how the graph is laid out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Force layout, node details in the right sidebar.
    Inspector,
    /// The selected node in the centre, neighbours on concentric rings by hop distance.
    Radial,
    /// The selected node on the middle row, ancestors above, descendants below.
    Hierarchical,
}

impl Mode {
    /// Every mode in header order; the digit key of a mode is its position + 1 (`Mode::key`).
    pub const ALL: [Mode; 3] = [Mode::Inspector, Mode::Radial, Mode::Hierarchical];
    pub fn key(self) -> usize {
        Mode::ALL.iter().position(|&m| m == self).unwrap_or(0) + 1
    }
    /// The layout this mode owns (the ONLY mode -> layout mapping; `Sim::layout_kind` reports what is active).
    pub fn layout(self) -> &'static str {
        match self {
            Mode::Inspector => "force",
            Mode::Radial => "radial",
            Mode::Hierarchical => "hierarchical",
        }
    }
    /// Radial and hierarchical lay the selection out themselves (fixed, no drag; only non-physics params apply, see `Params::kind`).
    pub fn fixed(self) -> bool {
        self != Mode::Inspector
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Inspector => "inspector",
            Mode::Radial => "radial",
            Mode::Hierarchical => "hierarchical",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Mode::Inspector => "Inspector",
            Mode::Radial => "Radial focus",
            Mode::Hierarchical => "Hierarchical",
        }
    }
    /// Short name for the header buttons: the first word of the label.
    pub fn short(self) -> &'static str {
        self.label().split(' ').next().unwrap_or_default()
    }
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "inspector" => Some(Mode::Inspector),
            "radial" => Some(Mode::Radial),
            "hierarchical" => Some(Mode::Hierarchical),
            _ => None,
        }
    }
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

/// Estimated pixel width of a node label (11px sans-serif); cheap stand-in for `measureText`.
pub fn label_width(label: &str) -> f64 {
    label.chars().count() as f64 * 5.8
}

pub struct View {
    pub k: f64,
    pub tx: f64,
    pub ty: f64,
}

pub struct Press {
    /// The node being dragged (never set in radial mode, where the layout is fixed and a press pans).
    pub node: Option<usize>,
    /// The press started on empty canvas (a click without movement deselects).
    pub on_bg: bool,
    pub last: (f64, f64),
    pub moved: bool,
}

pub struct Sim {
    pub graph: Graph,
    pub mapping: Mapping,
    pub layout: Layout,
    /// Undirected adjacency (cached).
    pub adj: Vec<Vec<usize>>,
    /// Visible nodes = `filter_mask` AND `search_mask` AND the depth restriction.
    pub mask: Vec<bool>,
    /// Mask of the DSL filter.
    pub filter_mask: Vec<bool>,
    /// Search matches when "filter to matches" is on.
    pub search_mask: Option<Vec<bool>>,
    /// Depth filter: only nodes within this many hops of the selection (0 = off; ignored without selection).
    pub depth: usize,
    /// The depth was set by the radial auto rule (not by the user).
    pub depth_auto: bool,
    pub depth_manual: bool,
    /// Hop distance from the selection (`usize::MAX` = unreached); empty when not needed.
    pub hop: Vec<usize>,
    pub hop_parent: Vec<usize>,
    pub mode: Mode,
    pub radial: Radial,
    pub hier: Hier,
    pub view: View,
    pub selected: Option<usize>,
    pub hover: Option<usize>,
    pub dark: bool,
    /// Constraint-propagation highlight (per node / per edge), empty = off.
    pub hl_nodes: Vec<bool>,
    pub hl_edges: Vec<bool>,
    /// The force layout was settled before a fixed layout (radial / hierarchical) took over, so its saved positions
    /// are put back as final (`restore_force`). Sampled while no fixed layout is active.
    pub calm: bool,
    pub dirty: bool,
    pub needs_fit: bool,
    /// A fit is wanted as soon as no pointer is pressed.
    pub fit_pending: bool,
    pub press: Option<Press>,
    pub canvas: Option<web_sys::HtmlCanvasElement>,
    /// Looks (colour + shape) of the node types present, and the per-node index into it.
    pub looks: Vec<Look>,
    pub node_style: Vec<u16>,
    /// Keep the view fitted while the layout settles (until the user pans, zooms or drags).
    pub auto_fit: bool,
    /// The user panned or zoomed since the last fit: canvas resizes then keep the view instead of refitting.
    pub user_view: bool,
    /// Canvas CSS size at the last frame (to detect splitter / window resizes).
    pub canvas_size: (f64, f64),
    /// Only the live (locally simulated) region changed.
    pub dirty_live: bool,
    /// Smoothed draw time (ms), used to size the simulation slice.
    pub draw_ms: f64,
    /// Offscreen copy of the frozen part of the scene while dragging.
    pub cache: Option<(web_sys::HtmlCanvasElement, Ctx2d)>,
    pub cache_ok: bool,
    pub cache_epoch: u64,
    /// Edge bundling on/off, and the cached routes (`None` = stale, edges are drawn straight meanwhile).
    pub bundle_on: bool,
    pub bundle: Option<Bundle>,
    /// In-progress (time-sliced) bundling of the current settled layout.
    pub bundle_job: Option<Bundler>,
    pub index: SearchIndex,
}

impl Sim {
    pub fn new(graph: Graph, mapping: Mapping, params: Params) -> Self {
        // The layout settles incrementally in the frame loop (time-sliced), so loading never blocks the page.
        let layout = Layout::new(&graph, params);
        let n = graph.nodes.len();
        let (looks, node_style) = look::assign(&graph, &mapping);
        Sim {
            adj: graph.adjacency(),
            index: SearchIndex::new(&graph, &mapping),
            mask: vec![true; n],
            filter_mask: vec![true; n],
            search_mask: None,
            depth: 0,
            depth_auto: false,
            depth_manual: false,
            hop: vec![],
            hop_parent: vec![],
            mode: Mode::Inspector,
            radial: Radial::default(),
            hier: Hier::new(),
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
            hl_nodes: vec![],
            hl_edges: vec![],
            calm: false,
            dirty: true,
            needs_fit: true,
            fit_pending: false,
            press: None,
            canvas: None,
            looks,
            node_style,
            auto_fit: true,
            user_view: false,
            canvas_size: (0.0, 0.0),
            dirty_live: false,
            draw_ms: 0.0,
            cache: None,
            cache_ok: false,
            cache_epoch: 0,
            bundle_on: true,
            bundle: None,
            bundle_job: None,
        }
    }
    /// The layout moved: redraw only the live region while a local simulation runs, else everything.
    pub fn mark_moved(&mut self) {
        self.bundle = None;
        self.bundle_job = None;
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
        self.layout.radii[i]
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
    /// Fit the visible nodes (incl. their radius and, when labels are drawn, their label extents) into the
    /// `w` x `h` canvas, which is exactly the free area between the panels.
    pub fn fit(&mut self, w: f64, h: f64) {
        let idx: Vec<usize> = (0..self.graph.nodes.len()).filter(|&i| self.mask[i]).collect();
        if idx.is_empty() || w <= 0.0 || h <= 0.0 {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let rmax = idx.iter().map(|&i| self.radius(i)).fold(0.0, f64::max);
        for &i in &idx {
            let p = self.layout.pos[i];
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
        let (bw, bh) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
        const PAD: f64 = 14.0;
        // Screen-pixel margins (left, right, top, bottom); start with the node radius only.
        let mut m = [PAD + rmax * 0.5; 4];
        let solve = |m: &[f64; 4]| {
            ((w - m[0] - m[1]).max(1.0) / bw)
                .min((h - m[2] - m[3]).max(1.0) / bh)
                .clamp(0.05, 1.5)
        };
        let mut k = solve(&m);
        if k > 0.5 {
            // Labels are drawn (centred under the node): widen the margins by how far each label sticks out.
            for _ in 0..3 {
                m = [PAD; 4];
                for &i in &idx {
                    let p = self.layout.pos[i];
                    let (r, hw) = (self.radius(i) * k, label_width(&self.graph.nodes[i].label) / 2.0);
                    let (dl, dr) = ((p[0] - x0) * k, (x1 - p[0]) * k);
                    m[0] = m[0].max(PAD + hw - dl).max(PAD + r - dl);
                    m[1] = m[1].max(PAD + hw - dr).max(PAD + r - dr);
                    m[2] = m[2].max(PAD + r - (p[1] - y0) * k);
                    m[3] = m[3].max(PAD + r + 14.0 - (y1 - p[1]) * k);
                }
                let k2 = solve(&m);
                if (k2 - k).abs() < 1e-3 {
                    break;
                }
                k = k2;
            }
            k = k.min(solve(&m));
        }
        let (fw, fh) = (w - m[0] - m[1], h - m[2] - m[3]);
        self.view = View {
            k,
            tx: m[0] + (fw - bw * k) / 2.0 - k * x0,
            ty: m[2] + (fh - bh * k) / 2.0 - k * y0,
        };
        self.user_view = false;
        self.dirty = true;
    }

    /// Node `i` passes the DSL filter and the search filter (the base of the visible set, and what history
    /// navigation may jump to).
    pub fn passes_filters(&self, i: usize) -> bool {
        self.filter_mask[i] && self.search_mask.as_ref().is_none_or(|m| m[i])
    }

    /// Recompute the visible set from filter, search and depth; re-layout if it changed. Returns whether the
    /// visible set changed. A selection hidden by filter/search is dropped.
    pub fn recompute(&mut self) -> bool {
        let n = self.graph.nodes.len();
        let base: Vec<bool> = (0..n).map(|i| self.passes_filters(i)).collect();
        if self.selected.is_some_and(|i| !base[i]) {
            self.selected = None;
        }
        self.hop.clear();
        self.hop_parent.clear();
        self.hier.plan.clear();
        let mut mask = base.clone();
        if let Some(c) = self.selected.filter(|_| self.mode == Mode::Hierarchical) {
            mask = hier::visible(self, c, &base);
        } else if let Some(c) = self.selected {
            if self.depth > 0 || self.mode == Mode::Radial {
                let (d, p) = graphops::hops(&self.adj, c, &base);
                if self.depth > 0 {
                    for i in 0..n {
                        mask[i] = base[i] && d[i] <= self.depth;
                    }
                }
                self.hop = d;
                self.hop_parent = p;
            }
        }
        let changed = mask != self.mask;
        self.mask = mask;
        if !self.fixed() {
            self.calm = self.layout.is_settled();
        }
        if changed {
            self.layout.set_visible(&self.mask);
            self.bundle = None;
            self.bundle_job = None;
            self.fit_pending = true;
            self.dirty = true;
        }
        self.apply_layout();
        self.dirty = true;
        changed
    }

    /// Bring the layout in line with the mode: every layout module checks `self.mode` itself and deactivates when
    /// it is not its mode, so exactly one layout is active. The single entry point for all re-layouts.
    pub fn apply_layout(&mut self) {
        radial::update(self);
        hier::update(self);
    }

    /// Leave a fixed layout: put the saved force-layout positions back exactly (as final when they were settled).
    pub fn restore_force(&mut self, saved: Vec<[f64; 2]>) {
        if saved.len() == self.layout.pos.len() {
            self.layout.pos = saved;
            if self.calm {
                self.layout.calm();
            }
        }
    }

    /// The layout currently in effect (`Mode::layout` of the mode, or "force" while nothing is selected).
    pub fn layout_kind(&self) -> &'static str {
        match (self.radial.fx.active, self.hier.fx.active) {
            (true, _) => Mode::Radial.layout(),
            (_, true) => Mode::Hierarchical.layout(),
            _ => Mode::Inspector.layout(),
        }
    }

    /// A fixed layout is in effect: nodes cannot be dragged, presses pan.
    pub fn fixed(&self) -> bool {
        self.radial.fx.active || self.hier.fx.active
    }

    /// Radial auto depth: the deepest ring count (1..=4) that keeps the focus view to <= 70 nodes.
    fn auto_depth(&self) -> usize {
        let within = |d: usize| self.hop.iter().filter(|&&x| x <= d).count();
        let deepest = self
            .hop
            .iter()
            .filter(|&&x| x != usize::MAX)
            .max()
            .copied()
            .unwrap_or(1);
        (1..=4.min(deepest.max(1)))
            .rev()
            .find(|&d| within(d) <= 70)
            .unwrap_or(1)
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
    pub mode: RwSignal<Mode>,
    pub depth: RwSignal<usize>,
    /// Hierarchical mode: rows shown above / below the selection, and whether siblings share its row. Mirrors
    /// `Sim.hier` (the hot-path copy); written only by `set_hier`.
    pub hier_up: RwSignal<usize>,
    pub hier_down: RwSignal<usize>,
    pub hier_siblings: RwSignal<bool>,
    pub bundle: RwSignal<bool>,
    pub looks: RwSignal<Vec<Look>>,
    /// Edge types used for ancestors/descendants.
    pub sandwich_types: RwSignal<Vec<String>>,
    pub search_open: RwSignal<bool>,
    /// Active "filter to matches" query (empty = none) and its match count.
    pub search_filter: RwSignal<String>,
    pub search_count: RwSignal<usize>,
    pub search_query: RwSignal<String>,
    pub search_filter_on: RwSignal<bool>,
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
    /// Back/forward history of the selected node (ids, so it survives nothing but the loaded graph).
    pub history: RwSignal<History>,
    /// Keymap (`?`) and glossary (`g`) overlays.
    pub help_open: RwSignal<bool>,
    pub glossary_open: RwSignal<bool>,
    /// Transient message (`toast`), cleared by `Ctx::toast`.
    pub toast: RwSignal<String>,
    /// Node under the pointer (all modes), with its canvas-relative card anchor.
    pub hover: RwSignal<Option<Hover>>,
    /// `view.max_nodes` (None until the settings arrived; 0 = no limit).
    pub limit: RwSignal<Option<usize>>,
    /// Settings-panel filter text (the node-limit banner pre-fills it).
    pub settings_query: RwSignal<String>,
    /// Set when the loaded graph was trimmed to the node limit.
    pub trim: RwSignal<Option<Trim>>,
    /// The untrimmed graph, kept so a limit change re-trims without a reload.
    full: StoredValue<Option<(Graph, Mapping)>, LocalStorage>,
}

/// Selected-node history: `ids[pos]` is the current entry. Selecting a new node truncates the forward part and
/// appends; back/forward only move `pos`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    pub ids: Vec<String>,
    pub pos: usize,
}

/// Hover card anchor: node index, canvas-relative pixel position of the node, node radius in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hover {
    pub node: usize,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

impl Default for Ctx {
    fn default() -> Self {
        Self::new()
    }
}

impl Ctx {
    pub fn new() -> Self {
        let mut sim = Sim::new(Graph::default(), Mapping::generic(), Params::default());
        let mode = ui::get_str("mode")
            .and_then(|m| Mode::parse(&m))
            .unwrap_or(Mode::Inspector);
        let bundle = ui::get_bool("bundle").unwrap_or(true);
        sim.mode = mode;
        sim.bundle_on = bundle;
        Ctx {
            sim: StoredValue::new_local(sim),
            theme_pref: RwSignal::new("auto".to_owned()),
            system_dark: RwSignal::new(false),
            ready: RwSignal::new(false),
            total: RwSignal::new(0),
            visible: RwSignal::new(0),
            selected: RwSignal::new(String::new()),
            mode: RwSignal::new(mode),
            depth: RwSignal::new(0),
            hier_up: RwSignal::new(Hier::DEFAULT_ROWS),
            hier_down: RwSignal::new(Hier::DEFAULT_ROWS),
            hier_siblings: RwSignal::new(false),
            bundle: RwSignal::new(bundle),
            looks: RwSignal::new(vec![]),
            sandwich_types: RwSignal::new(vec![]),
            search_open: RwSignal::new(false),
            search_filter: RwSignal::new(String::new()),
            search_count: RwSignal::new(0),
            search_query: RwSignal::new(String::new()),
            search_filter_on: RwSignal::new(false),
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
            history: RwSignal::new(History::default()),
            help_open: RwSignal::new(false),
            glossary_open: RwSignal::new(false),
            toast: RwSignal::new(String::new()),
            hover: RwSignal::new(None),
            limit: RwSignal::new(None),
            settings_query: RwSignal::new(String::new()),
            trim: RwSignal::new(None),
            full: StoredValue::new_local(None),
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
        self.full.set_value(Some((g, mapping)));
        self.apply_limit();
        Ok(())
    }

    /// Build the simulation from the stored full graph, trimmed to `limit` (waits until the limit is known).
    pub fn apply_limit(&self) {
        let Some(limit) = self.limit.get_untracked() else {
            return;
        };
        let Some((g, mapping)) = self.full.with_value(Clone::clone) else {
            return;
        };
        let (g, trim) = sgui_core::limit::trim_graph(g, limit);
        self.trim.set(trim);
        let (dark, canvas, mode, bundle_on) = self.sim.with_value(|s| (s.dark, s.canvas.clone(), s.mode, s.bundle_on));
        let mut sim = Sim::new(g, mapping, self.params.get_untracked());
        sim.dark = dark;
        sim.canvas = canvas;
        sim.mode = mode;
        sim.bundle_on = bundle_on;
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
        self.edge_types.set(sim.graph.edge_types().into_iter().collect());
        self.node_types.set(sim.graph.node_types().into_iter().collect());
        self.sandwich_types
            .set(graphops::default_sandwich_types(&sim.graph, &sim.mapping));
        self.looks.set(sim.looks.clone());
        self.sim.set_value(sim);
        self.filter_text.set(String::new());
        self.filter_error.set(String::new());
        self.path_info.set(String::new());
        self.depth.set(0);
        self.search_filter.set(String::new());
        self.search_count.set(0);
        self.search_query.set(String::new());
        self.search_filter_on.set(false);
        self.history.set(History::default());
        self.hover.set(None);
        self.select(None);
        self.ready.set(true);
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

    /// Re-derive the visible set (filter AND search AND depth) and re-layout; syncs the UI signals.
    pub fn refresh_mask(&self) {
        let (visible, sel, depth) = self
            .sim
            .try_update_value(|s| {
                s.recompute();
                if s.mode == Mode::Radial && s.selected.is_some() && s.depth == 0 && !s.depth_manual {
                    s.depth = s.auto_depth();
                    s.depth_auto = true;
                    s.recompute();
                }
                (
                    s.mask.iter().filter(|&&b| b).count(),
                    s.selected.map(|i| s.graph.nodes[i].id.clone()).unwrap_or_default(),
                    s.depth,
                )
            })
            .unwrap_or_default();
        self.visible.set(visible);
        self.depth.set(depth);
        if self.selected.get_untracked() != sel {
            self.selected.set(sel);
        }
        self.refresh_constraint_hl();
    }

    /// Select `i` (every selection source goes through here) and record it in the history.
    pub fn select(&self, i: Option<usize>) {
        self.select_inner(i, true);
    }

    fn select_inner(&self, i: Option<usize>, record: bool) {
        let same = self.sim.with_value(|s| {
            s.selected == i
                && s.selected.map(|i| s.graph.nodes[i].id.as_str()).unwrap_or_default() == self.selected.get_untracked()
        });
        if same {
            return;
        }
        self.sim.update_value(|s| {
            s.selected = i;
            s.hover = None;
        });
        self.hover.set(None);
        self.refresh_mask();
        // Only a selection that survived the filters is history (a hidden node is dropped by `refresh_mask`).
        let id = self.selected.get_untracked();
        if record && !id.is_empty() {
            self.history.update(|h| {
                if h.ids.get(h.pos) != Some(&id) {
                    h.ids.truncate(h.pos + usize::from(!h.ids.is_empty()));
                    h.ids.push(id);
                    h.pos = h.ids.len() - 1;
                }
            });
        }
    }

    /// Step through the selection history by `delta` (-1 back, +1 forward) without recording. Entries hidden by
    /// the filter or search are skipped. Returns whether anything changed.
    pub fn go_history(&self, delta: isize) -> bool {
        let h = self.history.get_untracked();
        let none_selected = self.selected.get_untracked().is_empty();
        let target = self.sim.with_value(|s| {
            let ok = |id: &String| s.graph.index_of(id).filter(|&j| s.passes_filters(j));
            // With the selection cleared, "back" first returns to the current entry.
            let mut p = h.pos as isize + if none_selected && delta < 0 { delta + 1 } else { delta };
            while p >= 0 && (p as usize) < h.ids.len() {
                if let Some(j) = ok(&h.ids[p as usize]) {
                    return Some((p as usize, j));
                }
                p += delta;
            }
            None
        });
        let Some((pos, j)) = target else { return false };
        self.select_inner(Some(j), false);
        self.history.update(|h| h.pos = pos);
        self.centre_on(j);
        true
    }

    /// Show a transient message for a moment.
    pub fn toast(&self, msg: &str) {
        let msg = msg.to_owned();
        self.toast.set(msg.clone());
        let t = self.toast;
        set_timeout(
            move || {
                if t.get_untracked() == msg {
                    t.set(String::new());
                }
            },
            std::time::Duration::from_millis(2500),
        );
    }

    /// Copy the selected node's id to the clipboard (toast tells the outcome).
    pub fn copy_id(&self) {
        let id = self.selected.get_untracked();
        if id.is_empty() {
            self.toast("Select a node to copy its id");
            return;
        }
        let ctx = *self;
        wasm_bindgen_futures::spawn_local(async move {
            let ok = match web_sys::window().map(|w| w.navigator().clipboard()) {
                Some(c) => wasm_bindgen_futures::JsFuture::from(c.write_text(&id)).await.is_ok(),
                None => false,
            };
            ctx.toast(&if ok {
                format!("Copied {id}")
            } else {
                "Copy failed (clipboard not available)".to_owned()
            });
        });
    }

    /// Set (or clear) the hover card for node `i` at its current screen position. The render loop calls this every
    /// frame with the hovered node, so the anchor is always derived from live state; a node that is gone or
    /// filtered out hides the card.
    pub fn set_hover(&self, i: Option<usize>) {
        let i = i.filter(|&n| self.sim.with_value(|s| s.mask.get(n).copied().unwrap_or(false)));
        let h = i.map(|node| {
            self.sim.with_value(|s| {
                let (x, y) = s.to_screen(s.layout.pos[node]);
                Hover {
                    node,
                    x,
                    y,
                    r: s.radius(node) * s.view.k,
                }
            })
        });
        if self.hover.get_untracked() != h {
            self.hover.set(h);
        }
    }

    /// Clear every filter (DSL, search, depth, paths) so all nodes are shown; the layout and selection stay.
    pub fn reset_graph(&self) {
        self.filter_text.set(String::new());
        self.search_filter_on.set(false);
        self.search_query.set(String::new());
        self.path_info.set(String::new());
        self.sim.update_value(|s| {
            s.depth = 0;
            s.depth_manual = false;
            s.depth_auto = false;
        });
        // Also drop a search mask at once (the search effect would do it a tick later).
        self.sim.update_value(|s| s.search_mask = None);
        self.search_filter.set(String::new());
        self.search_count.set(0);
        self.apply_filter("");
    }

    /// Pan so node `i` is in the middle of the canvas (keeps the zoom, at least 0.6).
    pub fn centre_on(&self, i: usize) {
        self.sim.update_value(|s| {
            if s.needs_fit || s.fit_pending {
                return;
            }
            let Some(c) = s.canvas.clone() else { return };
            let (w, h) = (c.client_width() as f64, c.client_height() as f64);
            s.auto_fit = false;
            s.user_view = true;
            s.view.k = s.view.k.max(0.6);
            let p = s.layout.pos[i];
            s.view.tx = w / 2.0 - p[0] * s.view.k;
            s.view.ty = h / 2.0 - p[1] * s.view.k;
            s.dirty = true;
        });
    }

    pub fn set_mode(&self, m: Mode) {
        self.sim.update_value(|s| {
            s.mode = m;
            if m != Mode::Radial && s.depth_auto {
                s.depth = 0;
                s.depth_auto = false;
            }
            s.fit_pending = true;
        });
        self.mode.set(m);
        ui::set("mode", json!(m.as_str()));
        self.refresh_mask();
    }

    /// Hierarchical mode view controls (`None` keeps the current value).
    pub fn set_hier(&self, up: Option<usize>, down: Option<usize>, siblings: Option<bool>) {
        self.sim.update_value(|s| {
            s.hier.up = up.unwrap_or(s.hier.up).min(Hier::ALL);
            s.hier.down = down.unwrap_or(s.hier.down).min(Hier::ALL);
            s.hier.siblings = siblings.unwrap_or(s.hier.siblings);
        });
        let (u, d, sb) = self.sim.with_value(|s| (s.hier.up, s.hier.down, s.hier.siblings));
        self.hier_up.set(u);
        self.hier_down.set(d);
        self.hier_siblings.set(sb);
        self.refresh_mask();
    }

    pub fn set_depth(&self, n: usize) {
        self.sim.update_value(|s| {
            s.depth = n;
            s.depth_manual = true;
            s.depth_auto = false;
        });
        self.refresh_mask();
    }

    pub fn set_bundle(&self, on: bool) {
        self.sim.update_value(|s| {
            s.bundle_on = on;
            s.bundle = None;
            s.bundle_job = None;
            s.dirty = true;
        });
        self.bundle.set(on);
        ui::set("bundle", json!(on));
    }

    /// Restrict the graph to `matches` (`None` = clear); `query` is shown in the toolbar chip.
    pub fn set_search_filter(&self, query: &str, matches: Option<Vec<bool>>) {
        self.search_count
            .set(matches.as_ref().map_or(0, |m| m.iter().filter(|&&b| b).count()));
        self.search_filter.set(if matches.is_some() {
            query.to_owned()
        } else {
            String::new()
        });
        self.sim.update_value(|s| s.search_mask = matches);
        self.refresh_mask();
    }

    /// Show `f` in the filter box and apply it.
    pub fn set_filter(&self, f: &Filter) {
        let text = serde_json::to_string(f).unwrap_or_default();
        self.filter_text.set(text.clone());
        self.apply_filter(&text);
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
                self.sim.update_value(|s| {
                    s.filter_mask = f.eval(&s.graph);
                    s.fit_pending = true;
                });
                self.refresh_mask();
            }
        }
    }
}
