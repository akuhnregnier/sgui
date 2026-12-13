//! The `g` glossary overlay: node and edge types (specgraph's plus any present in the loaded graph) with usage
//! examples, and a short how-to for the UI. Test ids: `glossary` (overlay), `glossary-close`, `glossary-open`
//! (header button, in `app.rs`), `glossary-node-type` / `glossary-edge-type` (`data-type`, `data-present`),
//! `glossary-example`, `glossary-howto`, `glossary-hint`.
use crate::{
    ctx::Ctx,
    keys::{self, Action},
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
    (
        "implements",
        "From realises to: a contract or foundation implements a decision.",
    ),
    (
        "derived_from",
        "From was derived from to (pinned by sha256): a contract derived_from a decision.",
    ),
    (
        "verified_by",
        "From is checked by to: a behavior verified_by an artifact.",
    ),
    (
        "supersedes",
        "From replaces to: a newer decision supersedes an older one (the old one is pruned).",
    ),
];

struct Entry {
    ty: String,
    about: String,
    present: bool,
    example: String,
}

fn node_entries(ctx: Ctx) -> Vec<Entry> {
    ctx.sim.with_value(|s| {
        let known = Mapping::specgraph();
        let mut names: BTreeSet<String> = known.styles.keys().cloned().collect();
        names.extend(s.graph.node_types());
        names
            .into_iter()
            .map(|ty| {
                let n = s.graph.nodes.iter().find(|n| n.ty == ty);
                Entry {
                    about: NODE_TYPES
                        .iter()
                        .find(|(t, _)| *t == ty)
                        .map_or_else(|| "A node type of this graph.".to_owned(), |(_, d)| (*d).to_owned()),
                    present: n.is_some(),
                    example: n.map_or_else(|| "not in this graph".to_owned(), |n| format!("{} ({})", n.label, n.id)),
                    ty,
                }
            })
            .collect()
    })
}

fn edge_entries(ctx: Ctx) -> Vec<Entry> {
    ctx.sim.with_value(|s| {
        let mut names: BTreeSet<String> = EDGE_TYPES.iter().map(|(t, _)| (*t).to_owned()).collect();
        names.extend(s.graph.edge_types());
        names
            .into_iter()
            .map(|ty| {
                let e = s.graph.edges.iter().find(|e| e.ty == ty);
                Entry {
                    about: EDGE_TYPES
                        .iter()
                        .find(|(t, _)| *t == ty)
                        .map_or_else(|| "An edge type of this graph.".to_owned(), |(_, d)| (*d).to_owned()),
                    present: e.is_some(),
                    example: e.map_or_else(
                        || "not in this graph".to_owned(),
                        |e| format!("{} -> {}", s.graph.nodes[e.from].id, s.graph.nodes[e.to].id),
                    ),
                    ty,
                }
            })
            .collect()
    })
}

fn list(testid: &'static str, items: Vec<Entry>) -> impl IntoView {
    items
        .into_iter()
        .map(|e| {
            let ty = e.ty.clone();
            view! {
                <li data-testid=testid data-type=ty data-present=e.present.to_string()>
                    <strong>{e.ty}</strong>" - "{e.about}
                    <div class="muted" data-testid="glossary-example">"Example: "{e.example}</div></li>
            }
        })
        .collect_view()
}

#[component]
pub fn GlossaryOverlay() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <Overlay id="glossary" title="Glossary" open=ctx.glossary_open>
            <p class="muted" data-testid="glossary-hint">
                "Shortcuts: press "<kbd>{keys::label(Action::Help)}</kbd>" for the full list; "
                <kbd>{keys::label(Action::Glossary)}</kbd>" opens this glossary."</p>
            <h4>"How to use"</h4>
            <ul class="howto" data-testid="glossary-howto">
                <li>"Click a node to select it; its details, constraints, ancestors and descendants appear in the side and bottom panels."</li>
                <li>"Drag a node (Inspector) or the background to pan; scroll to zoom."</li>
                <li>"Switch layout with the mode buttons: Inspector (force), Radial (rings by hops), Hierarchical (ancestors above, descendants below)."</li>
                <li>"Search nodes, filter with the DSL or the Ask box, limit by depth; Reset graph clears all of it."</li>
                <li>"Back / Forward step through previously selected nodes."</li>
            </ul>
            <h4>"Node types"</h4>
            <ul class="gloss">{move || { ctx.looks.track(); list("glossary-node-type", node_entries(ctx)) }}</ul>
            <h4>"Edge types"</h4>
            <ul class="gloss">{move || { ctx.looks.track(); list("glossary-edge-type", edge_entries(ctx)) }}</ul>
        </Overlay>
    }
}
