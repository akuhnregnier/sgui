//! Right sidebar: details of the selected node (fields, links in/out, clickable). Schema and raw JSON are hidden.
use crate::{
    ctx::Ctx,
    look::{Glyph, Look},
    ui::Panel,
};
use leptos::prelude::*;
use serde_json::Value;

/// The node's data fields that are shown to the user (no `$`-keys, no mapped id/type/label/links fields).
pub fn shown_fields(data: &Value, skip: &[String]) -> Vec<(String, Value)> {
    match data {
        Value::Object(m) => m
            .iter()
            .filter(|(k, _)| !k.starts_with('$') && !skip.contains(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        _ => vec![],
    }
}

/// The mapped fields that are not data (id, type, label, links).
pub fn mapped_fields(m: &sgui_core::Mapping) -> [String; 4] {
    [
        m.id_field.clone(),
        m.type_field.clone(),
        m.label_field.clone(),
        m.links_field.clone(),
    ]
}

pub fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// (neighbour index, edge type, neighbour label, look, visible)
type Link = (usize, String, String, Look, bool);

fn links(ctx: Ctx, incoming: bool) -> Vec<Link> {
    ctx.sim.with_value(|s| {
        let Some(sel) = s.selected else { return vec![] };
        s.graph
            .edges
            .iter()
            .filter(|e| e.from != e.to && if incoming { e.to == sel } else { e.from == sel })
            .map(|e| {
                let j = if incoming { e.from } else { e.to };
                let n = &s.graph.nodes[j];
                (
                    j,
                    e.ty.clone(),
                    n.label.clone(),
                    s.looks[s.node_style[j] as usize].clone(),
                    s.filter_mask[j] && s.search_mask.as_ref().is_none_or(|m| m[j]),
                )
            })
            .collect()
    })
}

/// Verb labels per edge type: (outgoing, incoming). One place; unknown types fall back to the type name with an arrow.
const VERBS: [(&str, &str, &str); 7] = [
    ("contains", "contains", "is contained by"),
    ("depends_on", "depends on", "is depended on by"),
    ("constrains", "constrains", "is constrained by"),
    ("implements", "implements", "is implemented by"),
    ("derived_from", "is derived from", "is the source of"),
    ("verified_by", "is verified by", "verifies"),
    ("supersedes", "supersedes", "is superseded by"),
];

pub fn link_label(edge_type: &str, incoming: bool) -> String {
    match VERBS.iter().find(|v| v.0 == edge_type) {
        Some(v) => (if incoming { v.2 } else { v.1 }).to_string(),
        None => format!("{} {}", if incoming { "\u{2190}" } else { "\u{2192}" }, edge_type),
    }
}

fn link_list(tid: &'static str, ctx: Ctx, incoming: bool) -> impl IntoView {
    move || {
        ctx.selected.track();
        let ls = links(ctx, incoming);
        (!ls.is_empty()).then(|| {
            let mut groups: Vec<(String, Vec<Link>)> = vec![];
            for l in ls {
                match groups.iter_mut().find(|g| g.0 == l.1) {
                    Some(g) => g.1.push(l),
                    None => groups.push((l.1.clone(), vec![l])),
                }
            }
            let groups = groups
                .into_iter()
                .map(|(et, ls)| {
                    let title = link_label(&et, incoming);
                    let items = ls
                        .into_iter()
                        .map(|(j, _, label, look, vis)| {
                            let id = ctx.sim.with_value(|s| s.graph.nodes[j].id.clone());
                            let shape = look.shape;
                            view! { <li><button data-testid="link-item" data-id=id disabled=!vis on:click=move |_| { ctx.select(Some(j)); ctx.centre_on(j); }>
                                <Glyph shape=shape color=Signal::derive(move || look.color(ctx.dark()))/>
                                <span>{label}</span></button></li> }
                        })
                        .collect_view();
                    view! { <div data-testid="link-group" data-edge-type=et><h4>{title}</h4><ul class="links">{items}</ul></div> }
                })
                .collect_view();
            view! { <div data-testid=tid>{groups}</div> }
        })
    }
}

#[component]
pub fn Details() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let node = move || {
        ctx.selected.track();
        ctx.sim.with_value(|s| {
            s.selected.map(|i| {
                let n = &s.graph.nodes[i];
                let skip = mapped_fields(&s.mapping);
                (
                    n.label.clone(),
                    n.ty.clone(),
                    s.looks[s.node_style[i] as usize].clone(),
                    n.data.clone(),
                    skip,
                )
            })
        })
    };
    let head = move || match node() {
        Some((label, ty, look, _, _)) => {
            let shape = look.shape;
            view! {
                <div class="chip" data-testid="selected-type">
                    <Glyph shape=shape color=Signal::derive(move || look.color(ctx.dark()))/>{ty}</div>
                <div class="insp-title" data-testid="selected-title">{label}</div>
            }
            .into_any()
        }
        None => view! { <div class="empty" data-testid="details-empty">"Select a node to see its details."</div> }
            .into_any(),
    };
    let fields = move || match node() {
        Some((_, _, _, data, skip)) => shown_fields(&data, &skip)
            .into_iter()
            .map(|(k, v)| {
                let val = match v {
                    Value::Array(_) | Value::Object(_) => {
                        view! { <pre>{serde_json::to_string(&v).unwrap_or_default()}</pre> }.into_any()
                    }
                    _ => view! { {scalar(&v)} }.into_any(),
                };
                view! { <dt>{k}</dt><dd>{val}</dd> }
            })
            .collect_view()
            .into_any(),
        _ => ().into_any(),
    };
    view! {
        <Panel id="details" title="Node details">
            <div class="insp-head">
                {head}
                <div class="insp-id" data-testid="selected-node">{move || ctx.selected.get()}</div>
            </div>
            <dl data-testid="selected-fields">{fields}</dl>
            {link_list("links-out", ctx, false)}
            {link_list("links-in", ctx, true)}
        </Panel>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbs_cover_exactly_the_edge_vocabulary() {
        let verbs: Vec<&str> = VERBS.iter().map(|v| v.0).collect();
        assert_eq!(verbs, sgui_core::vocab::edge_names());
    }
}
