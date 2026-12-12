//! 03 Inspector: canvas + right detail inspector (node fields, links in/out) with Query / Layout tabs.
use super::Variant;
use leptos::prelude::*;
use serde_json::Value;
use sgui_web::{
    ctx::{Ctx, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel},
    render::GraphCanvas,
};

const CSS: &str = include_str!("v03.css");

pub fn variant() -> Variant {
    Variant { id: "v03", name: "Inspector", view }
}

fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// (neighbour index, edge type, neighbour label, colour, visible)
type Link = (usize, String, String, String, bool);

fn links(ctx: Ctx, incoming: bool) -> Vec<Link> {
    ctx.sim.with_value(|s| {
        let Some(sel) = s.selected else { return vec![] };
        s.graph
            .edges
            .iter()
            .filter(|e| if incoming { e.to == sel } else { e.from == sel })
            .map(|e| {
                let j = if incoming { e.from } else { e.to };
                let n = &s.graph.nodes[j];
                (j, e.ty.clone(), n.label.clone(), s.mapping.style(&n.ty).color, s.mask[j])
            })
            .collect()
    })
}

fn link_list(title: &'static str, ctx: Ctx, incoming: bool) -> impl IntoView {
    move || {
        ctx.selected.track();
        let ls = links(ctx, incoming);
        (!ls.is_empty()).then(|| {
            let items = ls
                .into_iter()
                .map(|(j, et, label, color, vis)| {
                    view! { <li><button disabled=!vis on:click=move |_| ctx.select(Some(j))>
                        <span class="dot" style=format!("background:{color}")></span>
                        <span class="et">{et}</span><span>{label}</span></button></li> }
                })
                .collect_view();
            view! { <h4>{title}</h4><ul class="links">{items}</ul> }
        })
    }
}

fn view() -> AnyView {
    let ctx = expect_context::<Ctx>();
    let tab = RwSignal::new("query");
    let header = move || {
        ctx.selected.track();
        ctx.sim.with_value(|s| {
            s.selected.map(|i| {
                let n = &s.graph.nodes[i];
                (n.label.clone(), n.ty.clone(), s.mapping.style(&n.ty).color)
            })
        })
    };
    let fields = move || match serde_json::from_str::<Value>(&ctx.selected_json.get()) {
        Ok(Value::Object(m)) => m
            .into_iter()
            .filter(|(k, _)| k != "links")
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
    let tabbtn = move |id: &'static str, label: &'static str| {
        view! { <button class:on=move || tab.get() == id on:click=move |_| tab.set(id)>{label}</button> }
    };
    view! {
        <style>{CSS}</style>
        <div class="body v03">
            <div class="stage"><GraphCanvas style=Style { curved: true, ..Style::default() }/></div>
            <aside class="insp">
                <div class="insp-head">
                    {move || match header() {
                        Some((label, ty, color)) => view! {
                            <span class="chip" style=format!("background:{color}")>{ty}</span>
                            <div class="insp-title">{label}</div> }.into_any(),
                        None => view! { <div class="insp-title">"Inspector"</div> }.into_any(),
                    }}
                    <div class="insp-id" data-testid="selected-node">{move || ctx.selected.get()}</div>
                </div>
                <div class="insp-body">
                    {move || ctx.selected.get().is_empty().then(|| view! { <div class="empty">"Select a node to inspect it."</div> })}
                    <dl>{fields}</dl>
                    {link_list("Links out", ctx, false)}
                    {link_list("Links in", ctx, true)}
                    <ConstraintsPanel/>
                    <details class="raw"><summary>"Raw JSON"</summary><pre data-testid="selected-json">{move || ctx.selected_json.get()}</pre></details>
                </div>
                <div class="tabs">{tabbtn("query", "Filter / Ask / Paths")}{tabbtn("layout", "Layout")}</div>
                <div class="pane" hidden=move || tab.get() != "query"><FilterPanel/><LlmPanel/><PathPanel/></div>
                <div class="pane" hidden=move || tab.get() != "layout"><ParamsPanel/></div>
            </aside>
        </div>
    }
    .into_any()
}
