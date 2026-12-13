//! Hover card: details of the node under the pointer, in every mode. It never takes pointer events, so it cannot
//! interfere with select / drag / pan. Test ids `hover-card` (`data-id`), `hover-title`, `hover-type`.
use crate::{
    ctx::Ctx,
    details::{mapped_fields, scalar, shown_fields},
    look::Glyph,
};
use leptos::prelude::*;
use serde_json::Value;

const MAX_FIELDS: usize = 3;
const MAX_CHARS: usize = 140;
/// Card width bound (CSS `.hover-card { max-width }`), used to keep it inside the canvas.
const CARD_W: f64 = 300.0;

fn clip(s: String) -> String {
    if s.chars().count() > MAX_CHARS {
        format!("{}\u{2026}", s.chars().take(MAX_CHARS).collect::<String>())
    } else {
        s
    }
}

#[component]
pub fn HoverCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    move || {
        let h = ctx.hover.get()?;
        let (id, label, ty, look, fields) = ctx.sim.with_value(|s| {
            let n = &s.graph.nodes[h.node];
            let fields: Vec<(String, String)> = shown_fields(&n.data, &mapped_fields(&s.mapping))
                .into_iter()
                .filter(|(_, v)| !matches!(v, Value::Array(_) | Value::Object(_) | Value::Null))
                .take(MAX_FIELDS)
                .map(|(k, v)| (k, clip(scalar(&v))))
                .collect();
            (
                n.id.clone(),
                n.label.clone(),
                n.ty.clone(),
                s.looks[s.node_style[h.node] as usize].clone(),
                fields,
            )
        });
        let width = ctx
            .sim
            .with_value(|s| s.canvas.as_ref().map(|c| c.client_width() as f64))
            .unwrap_or(f64::MAX);
        let left = (h.x + h.r + 10.0).min(width - CARD_W - 8.0).max(4.0);
        let top = (h.y + h.r + 6.0).max(4.0);
        let shape = look.shape;
        Some(view! {
            <div class="hover-card" data-testid="hover-card" data-id=id.clone() style=format!("left:{left}px;top:{top}px")>
                <div class="chip" data-testid="hover-type">
                    <Glyph shape=shape color=Signal::derive(move || look.color(ctx.dark()))/>{ty}</div>
                <div class="insp-title" data-testid="hover-title">{label}</div>
                <div class="insp-id">{id.clone()}</div>
                <dl>{fields.into_iter().map(|(k, v)| view! { <dt>{k}</dt><dd>{v}</dd> }).collect_view()}</dl>
            </div>
        })
    }
}
