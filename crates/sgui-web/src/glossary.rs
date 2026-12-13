//! The `g` glossary overlay: node and edge types (specgraph's plus any present in the loaded graph) with usage
//! examples, and a short how-to for the UI. Test ids: `glossary` (overlay), `glossary-close`, `glossary-open`
//! (header button, in `app.rs`), `glossary-node-type` / `glossary-edge-type` (`data-type`, `data-present`),
//! `glossary-glyph` (node types: `data-shape`/`data-color` of the current theme, same `look::Glyph` as the legend; absent types via `look::extend`), `glossary-example` (`data-kind` node|edge, `data-type`; an inline SVG mini-diagram), `glossary-diagram-node` (`data-type`, `data-shape`, `data-color`, drawn with `look::glyph_body`), `glossary-diagram-edge` (`data-type`), `glossary-howto`, `glossary-hint`.
use crate::{
    ctx::{Ctx, Mode},
    keys::{self, Action},
    look::{self, glyph_body, Glyph, Look},
    ui::Overlay,
};
use leptos::prelude::*;
use sgui_core::Mapping;
use std::collections::BTreeSet;

/// What a specgraph node type means, with a typical usage.
const NODE_TYPES: &[(&str, &str)] = &[
    ("feature", "A user-visible capability that groups behaviours (it `contains` them). E.g. TODO contains TODO-01."),
    ("layer", "An architectural layer. Decisions attached to a layer propagate to everything that depends on it."),
    ("foundation", "Scaffolding the system stands on (tooling, runtime, repo layout). May depend on decisions, policies, foundations."),
    ("behavior", "One trigger, one behaviour, one outcome, with a verification. E.g. 'Complete Todo Item'."),
    ("decision", "A technology or design choice where two implementers could diverge. Constrains what it applies to."),
    ("domain", "A domain concept (glossary term, entity) the other nodes refer to."),
    ("policy", "A cross-cutting rule. Uses `constrains` edges; constraints flow down through `contains`."),
    ("data_model", "A schema or entity shape (contract)."),
    ("api_contract", "An API surface other parts rely on (contract)."),
    ("ui_contract", "A UI surface or interaction rule (contract)."),
    ("design_token", "A design value such as a colour or spacing step (contract)."),
    ("artifact", "A produced file or deliverable the spec must result in."),
    ("equivalence_contract", "States that two implementations must behave identically."),
    ("pipeline", "A build, data or release pipeline description."),
];

/// The seven specgraph edge types: meaning and usage, directed `from -> to`.
const EDGE_TYPES: &[(&str, &str)] = &[
    (
        "contains",
        "Parent holds child: feature contains behavior. Constraints on the parent propagate down.",
    ),
    (
        "depends_on",
        "From needs to: behavior depends_on behavior. Must stay acyclic.",
    ),
    (
        "constrains",
        "From restricts to: policy constrains feature. Shows up as a constraint on the target.",
    ),
    ("implements", "From realises to."),
    (
        "derived_from",
        "From was derived from to (pinned by sha256): a contract derived_from a decision.",
    ),
    ("verified_by", "From is checked by to."),
    (
        "supersedes",
        "From replaces to: a newer decision supersedes an older one (the old one is pruned).",
    ),
];

/// A mini-diagram: nodes `(type, col, row)` and edges `(from, to, edge type)` on a grid.
struct Spec {
    nodes: Vec<(&'static str, f64, f64)>,
    edges: Vec<(usize, usize, &'static str)>,
}

fn spec(nodes: &[(&'static str, f64, f64)], edges: &[(usize, usize, &'static str)]) -> Spec {
    Spec {
        nodes: nodes.to_vec(),
        edges: edges.to_vec(),
    }
}

/// Typical neighbours of a node type, following ursus' edge rules (docs/edge-types.md, layers.md).
fn node_spec(ty: &str) -> Spec {
    match ty {
        "feature" => spec(
            &[("layer", 0., 0.), ("feature", 1., 0.), ("behavior", 2., 0.)],
            &[(0, 1, "contains"), (1, 2, "contains")],
        ),
        "layer" => spec(
            &[("layer", 0., 0.), ("decision", 1., 0.), ("feature", 0., 1.)],
            &[(0, 1, "contains"), (2, 0, "depends_on")],
        ),
        "foundation" => spec(
            &[("foundation", 0., 0.), ("decision", 1., 0.), ("policy", 1., 1.)],
            &[(0, 1, "depends_on"), (0, 2, "depends_on")],
        ),
        "behavior" => spec(
            &[
                ("feature", 0., 0.5),
                ("behavior", 1., 0.5),
                ("domain", 2., 0.),
                ("pipeline", 2., 1.),
            ],
            &[(0, 1, "contains"), (1, 2, "implements"), (1, 3, "verified_by")],
        ),
        "decision" => spec(
            &[("layer", 0., 0.), ("decision", 1., 0.), ("decision", 1., 1.)],
            &[(0, 1, "contains"), (1, 2, "supersedes")],
        ),
        "domain" => spec(
            &[("behavior", 0., 0.), ("domain", 1., 0.5), ("api_contract", 0., 1.)],
            &[(0, 1, "implements"), (2, 1, "implements")],
        ),
        "policy" => spec(
            &[("policy", 0., 0.), ("feature", 1., 0.), ("behavior", 2., 0.)],
            &[(0, 1, "constrains"), (1, 2, "contains")],
        ),
        "data_model" => spec(&[("data_model", 0., 0.), ("domain", 1., 0.)], &[(0, 1, "derived_from")]),
        "api_contract" => spec(
            &[("behavior", 0., 0.), ("api_contract", 1., 0.), ("domain", 2., 0.)],
            &[(0, 1, "implements"), (1, 2, "implements")],
        ),
        "ui_contract" => spec(
            &[("behavior", 0., 0.), ("ui_contract", 1., 0.), ("design_token", 2., 0.)],
            &[(0, 1, "implements"), (1, 2, "derived_from")],
        ),
        "design_token" => spec(
            &[("ui_contract", 0., 0.), ("design_token", 1., 0.)],
            &[(0, 1, "derived_from")],
        ),
        "artifact" => spec(
            &[("artifact", 0., 0.), ("data_model", 1., 0.)],
            &[(0, 1, "derived_from")],
        ),
        "equivalence_contract" => spec(
            &[
                ("behavior", 0., 0.),
                ("equivalence_contract", 1., 0.),
                ("pipeline", 2., 0.),
            ],
            &[(0, 1, "verified_by"), (1, 2, "verified_by")],
        ),
        "pipeline" => spec(
            &[
                ("behavior", 0., 0.),
                ("pipeline", 1., 0.5),
                ("equivalence_contract", 0., 1.),
            ],
            &[(0, 1, "verified_by"), (2, 1, "verified_by")],
        ),
        other => spec(&[(leak(other), 0., 0.)], &[]),
    }
}

/// Unknown (graph-specific) type names live for the whole session anyway; leak them to keep `Spec` simple.
fn leak(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

fn edge_spec(ty: &str) -> Spec {
    match ty {
        "contains" => spec(
            &[("layer", 0., 0.), ("feature", 1., 0.), ("behavior", 2., 0.)],
            &[(0, 1, "contains"), (1, 2, "contains")],
        ),
        "depends_on" => spec(&[("behavior", 0., 0.), ("behavior", 1., 0.)], &[(0, 1, "depends_on")]),
        "constrains" => spec(
            &[("policy", 0., 0.), ("feature", 1., 0.), ("behavior", 2., 0.)],
            &[(0, 1, "constrains"), (1, 2, "contains")],
        ),
        "implements" => spec(&[("behavior", 0., 0.), ("domain", 1., 0.)], &[(0, 1, "implements")]),
        "derived_from" => spec(&[("data_model", 0., 0.), ("domain", 1., 0.)], &[(0, 1, "derived_from")]),
        "verified_by" => spec(&[("behavior", 0., 0.), ("pipeline", 1., 0.)], &[(0, 1, "verified_by")]),
        "supersedes" => spec(&[("decision", 0., 0.), ("decision", 1., 0.)], &[(0, 1, "supersedes")]),
        other => spec(&[("", 0., 0.), ("", 1., 0.)], &[(0, 1, leak(other))]),
    }
}

const CELL_W: f64 = 100.0;
const CELL_H: f64 = 56.0;
const NODE_R: f64 = 8.0;

/// Draws `spec` as inline SVG with the canvas' own glyphs (`look::glyph_body`, colours from `looks` for the
/// current theme) and its edge style: a straight line with a filled arrowhead (half-angle 0.4 rad) at the target.
/// Edges are not styled per type, so those of type `focus` are only emphasised (heavier, text colour). Lines use
/// `--muted` rather than the canvas' fainter edge colour so labels and lines keep AA contrast. `sel` rings a node.
fn diagram(
    kind: &'static str,
    ty: &str,
    sp: &Spec,
    looks: &[Look],
    dark: bool,
    focus: &str,
    sel: Option<usize>,
) -> impl IntoView {
    let pos = |i: usize| (CELL_W / 2.0 + sp.nodes[i].1 * CELL_W, 16.0 + sp.nodes[i].2 * CELL_H);
    let w = sp.nodes.iter().fold(0.0f64, |m, n| m.max(n.1 + 1.0)) * CELL_W;
    let h = sp.nodes.iter().fold(0.0f64, |m, n| m.max(n.2)) * CELL_H + 52.0;
    let edges = sp
        .edges
        .iter()
        .map(|&(a, b, ety)| {
            let ((ax, ay), (bx, by)) = (pos(a), pos(b));
            let ang = (by - ay).atan2(bx - ax);
            let (sx, sy) = (ax + (NODE_R + 3.0) * ang.cos(), ay + (NODE_R + 3.0) * ang.sin());
            let (tx, ty) = (bx - (NODE_R + 2.0) * ang.cos(), by - (NODE_R + 2.0) * ang.sin());
            let asz = 7.0;
            let head = format!(
                "{tx:.1},{ty:.1} {:.1},{:.1} {:.1},{:.1}",
                tx - asz * (ang - 0.4).cos(),
                ty - asz * (ang - 0.4).sin(),
                tx - asz * (ang + 0.4).cos(),
                ty - asz * (ang + 0.4).sin()
            );
            let (col, sw) = if ety == focus { ("var(--fg)", 2.0) } else { ("var(--muted)", 1.2) };
            view! {
                <g data-testid="glossary-diagram-edge" data-type=ety>
                    <line x1=sx y1=sy x2=tx y2=ty stroke=col stroke-width=sw/>
                    <polygon points=head fill=col/>
                    <text x=(ax + bx) / 2.0 y=(ay + by) / 2.0 - 5.0 text-anchor="middle" font-size="10" fill="var(--muted)">{ety}</text>
                </g>
            }
        })
        .collect_view();
    let nodes = sp
        .nodes
        .iter()
        .enumerate()
        .map(|(i, &(nty, ..))| {
            let (x, y) = pos(i);
            let (shape, color) = looks
                .iter()
                .find(|l| l.name == nty)
                .map_or(("circle", "var(--muted)"), |l| (l.shape, l.color(dark)));
            let ring = (sel == Some(i)).then(|| view! { <circle cx=x cy=y r=NODE_R + 4.0 fill="none" stroke="var(--accent)" stroke-width="2"/> });
            view! {
                {ring}
                <g transform=format!("translate({x},{y}) scale({NODE_R})") data-testid="glossary-diagram-node" data-type=nty data-shape=shape data-color=color>
                    {glyph_body(shape, Signal::stored(color))}</g>
                <text x=x y=y + 22.0 text-anchor="middle" font-size="10" fill="var(--fg)">{nty}</text>
            }
        })
        .collect_view();
    view! {
        <div data-testid="glossary-example" data-kind=kind data-type=ty.to_owned()>
            <svg class="diagram" role="img" aria-label=format!("{kind} {ty}: example") width=w height=h viewBox=format!("0 0 {w} {h}")>
                {edges}{nodes}</svg></div>
    }
}

struct Entry {
    ty: String,
    about: String,
    present: bool,
    look: Option<Look>,
    kind: &'static str,
}

/// Looks for every listed node type: present types keep the legend's look, absent ones follow `look::extend`.
fn all_looks(ctx: Ctx) -> Vec<Look> {
    ctx.sim.with_value(|s| {
        let mut names: BTreeSet<String> = Mapping::specgraph().styles.keys().cloned().collect();
        names.extend(s.graph.node_types());
        let names: Vec<String> = names.into_iter().collect();
        look::extend(&s.looks, &names, &Mapping::specgraph())
    })
}

fn node_entries(ctx: Ctx) -> Vec<Entry> {
    let looks = all_looks(ctx);
    ctx.sim.with_value(|s| {
        looks
            .into_iter()
            .map(|lk| Entry {
                about: NODE_TYPES
                    .iter()
                    .find(|(t, _)| *t == lk.name)
                    .map_or_else(|| "A node type of this graph.".to_owned(), |(_, d)| (*d).to_owned()),
                present: s.graph.nodes.iter().any(|n| n.ty == lk.name),
                ty: lk.name.clone(),
                look: Some(lk),
                kind: "node",
            })
            .collect()
    })
}

/// The edge-type text; for `implements` / `verified_by` the allowed source -> target pairs come from ursus' checker
/// tables (`vocab::IMPLEMENTS_ALLOWED` / `VERIFIED_BY_ALLOWED`), so the help can never disagree with `check`.
fn edge_about(ty: &str) -> Option<String> {
    let pairs: &[(&str, &str)] = match ty {
        "implements" => &sgui_core::vocab::IMPLEMENTS_ALLOWED,
        "verified_by" => &sgui_core::vocab::VERIFIED_BY_ALLOWED,
        _ => &[],
    };
    let base = EDGE_TYPES.iter().find(|(t, _)| *t == ty).map(|(_, d)| *d)?;
    if pairs.is_empty() {
        return Some(base.to_owned());
    }
    let list: Vec<String> = pairs.iter().map(|(a, b)| format!("{a} -> {b}")).collect();
    Some(format!("{base} Allowed: {}.", list.join(", ")))
}

fn edge_entries(ctx: Ctx) -> Vec<Entry> {
    ctx.sim.with_value(|s| {
        let mut names: BTreeSet<String> = EDGE_TYPES.iter().map(|(t, _)| (*t).to_owned()).collect();
        names.extend(s.graph.edge_types());
        names
            .into_iter()
            .map(|ty| Entry {
                about: edge_about(&ty).unwrap_or_else(|| "An edge type of this graph.".to_owned()),
                present: s.graph.edges.iter().any(|e| e.ty == ty),
                look: None,
                kind: "edge",
                ty,
            })
            .collect()
    })
}

fn list(testid: &'static str, items: Vec<Entry>, looks: &[Look], dark: bool) -> impl IntoView {
    items
        .into_iter()
        .map(|e| {
            let ty = e.ty.clone();
            let sp = if e.kind == "node" {
                node_spec(&e.ty)
            } else {
                edge_spec(&e.ty)
            };
            let focus = if e.kind == "node" { "" } else { e.ty.as_str() };
            let sel = (e.kind == "node")
                .then(|| sp.nodes.iter().position(|n| n.0 == e.ty))
                .flatten();
            let ex = diagram(e.kind, &e.ty, &sp, looks, dark, focus, sel);
            let mark = e.look.map(|l| {
                let (shape, color) = (l.shape, l.color(dark));
                view! { <span data-testid="glossary-glyph" data-shape=shape data-color=color>
                <Glyph shape=shape color=Signal::stored(color)/></span> }
            });
            view! {
                <li data-testid=testid data-type=ty data-present=e.present.to_string()>
                    {mark}<strong>{e.ty}</strong>" - "{e.about}{ex}</li>
            }
        })
        .collect_view()
}

/// One how-to mockup. A miniature of the real layout built from the real stylesheet classes (`header`, `seg`,
/// `on`, `kbd`), the real labels (`Mode`, `keys::label`) and the real glyphs; NOT the live components, because
/// those are interactive and carry the stable test ids (which must stay unique on the page). Everything is inert
/// (`aria-hidden`, no `data-testid` except the figure and its callouts, prefixed `glossary-mock-`).
/// `marks` maps a region to its callout number; regions: history search mode fullscreen help canvas depth filter
/// details bottom.
fn mock(
    id: &'static str,
    caption: String,
    marks: &'static [(&'static str, u8)],
    looks: &[Look],
    dark: bool,
) -> impl IntoView {
    let mark = move |region: &str| {
        marks.iter().find(|m| m.0 == region).map(|&(_, n)| {
            view! { <span class="mock-n" data-testid=format!("glossary-mock-{id}-{n}") data-n=n>{n}</span> }
        })
    };
    let sp = spec(
        &[
            ("feature", 0.0, 0.5),
            ("behavior", 1.0, 0.0),
            ("behavior", 1.0, 1.0),
            ("decision", 2.0, 0.5),
        ],
        &[
            (0, 1, "contains"),
            (0, 2, "contains"),
            (1, 3, "depends_on"),
            (2, 3, "depends_on"),
        ],
    );
    let canvas = diagram("mock", "canvas", &sp, looks, dark, "", Some(1));
    let caption2 = caption.clone();
    let on = |m: Mode| m == Mode::Inspector;
    view! {
        <figure class="mock" data-testid=format!("glossary-mock-{id}") aria-label=caption.clone() role="img">
            <div class="mock-frame" aria-hidden="true">
                <div class="header mock-head">
                    <strong>"sgui"</strong>
                    <span class="mock-at"><span class="seg"><button tabindex="-1">"\u{25C0}"</button><button tabindex="-1">"\u{25B6}"</button></span>{mark("history")}</span>
                    <span class="mock-at"><button tabindex="-1">"Search "<kbd>{keys::label(Action::Search)}</kbd></button>{mark("search")}</span>
                    <span class="mock-at"><span class="seg">
                        {Mode::ALL.map(|m| view! { <button tabindex="-1" class:on=on(m)><kbd>{m.key()}</kbd>" "{m.short()}</button> })}
                    </span>{mark("mode")}</span>
                    <span class="grow"></span>
                    <span class="mock-at"><button tabindex="-1">"Fullscreen"</button>{mark("fullscreen")}</span>
                    <span class="mock-at"><button tabindex="-1">"?"</button>{mark("help")}</span>
                </div>
                <div class="mock-body">
                    <div class="mock-side">
                        <div class="mock-panel mock-at">"View: depth"{mark("depth")}</div>
                        <div class="mock-panel mock-at">"Filter / Ask"{mark("filter")}</div>
                        <div class="mock-panel">"Legend"</div>
                    </div>
                    <div class="mock-canvas mock-at">{canvas}{mark("canvas")}</div>
                    <div class="mock-side"><div class="mock-panel mock-at">"Details"{mark("details")}</div></div>
                </div>
                <div class="mock-bottom mock-at">"Ancestors | Descendants"{mark("bottom")}</div>
            </div>
            <figcaption class="muted">{caption2}</figcaption>
        </figure>
    }
}

#[component]
pub fn GlossaryOverlay() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let mode_keys = Mode::ALL.map(|m| format!("{} {}", m.key(), m.short())).join(", ");
    let mocks = move || {
        ctx.looks.track();
        let (looks, dark) = (all_looks(ctx), ctx.dark());
        let k = |a| keys::label(a);
        view! {
            {mock("select", "1 Click a node to select it. 2 Its details and constraints appear on the right. 3 Its ancestors and descendants appear below.".into(), &[("canvas", 1), ("details", 2), ("bottom", 3)], &looks, dark)}
            {mock("modes", format!("1 Switch the layout with the mode buttons or keys ({mode_keys}); drag to pan, scroll to zoom."), &[("mode", 1)], &looks, dark)}
            {mock("search", format!("1 Search nodes ({}). 2 Filter with the DSL or the Ask box ({}); Reset graph clears all of it.", k(Action::Search), k(Action::Ask)), &[("search", 1), ("filter", 2)], &looks, dark)}
            {mock("depth", "1 The depth slider shows only nodes within N hops of the selection. 2 The canvas keeps just those.".into(), &[("depth", 1), ("canvas", 2)], &looks, dark)}
            {mock("history", format!("1 Back / Forward step through previously selected nodes ({} / {}).", k(Action::Back), k(Action::Forward)), &[("history", 1)], &looks, dark)}
            {mock("fullscreen", format!("1 Fullscreen hides the sidebars and bottom bar ({}).", k(Action::Fullscreen)), &[("fullscreen", 1)], &looks, dark)}
            {mock("keymap", format!("1 The ? button opens every shortcut ({}).", k(Action::Help)), &[("help", 1)], &looks, dark)}
        }
    };
    view! {
        <Overlay id="glossary" title="Glossary" open=ctx.glossary_open>
            <p class="muted" data-testid="glossary-hint">
                "Shortcuts: press "<kbd>{keys::label(Action::Help)}</kbd>" for the full list; "
                <kbd>{keys::label(Action::Glossary)}</kbd>" opens this glossary."</p>
            <h4>"How to use"</h4>
            <div class="howto" data-testid="glossary-howto">{mocks}</div>
            <h4>"Node types"</h4>
            <ul class="gloss">{move || { ctx.looks.track(); list("glossary-node-type", node_entries(ctx), &all_looks(ctx), ctx.dark()) }}</ul>
            <h4>"Edge types"</h4>
            <ul class="gloss">{move || { ctx.looks.track(); list("glossary-edge-type", edge_entries(ctx), &all_looks(ctx), ctx.dark()) }}</ul>
        </Overlay>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sgui_core::vocab;

    #[test]
    fn glossary_lists_exactly_the_vocabulary() {
        let mut nodes: Vec<&str> = NODE_TYPES.iter().map(|(t, _)| *t).collect();
        let mut want: Vec<&str> = vocab::NODE_TYPES.iter().map(|t| t.name).collect();
        nodes.sort_unstable();
        want.sort_unstable();
        assert_eq!(nodes, want);
        let edges: Vec<&str> = EDGE_TYPES.iter().map(|(t, _)| *t).collect();
        assert_eq!(edges, vocab::edge_names());
    }
}
