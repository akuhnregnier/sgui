//! Classic: one left sidebar (type legend chips + all panels), canvas on the right.
use super::Variant;
use leptos::prelude::*;
use sgui_web::{
    ctx::{Ctx, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
};

const CSS: &str = "
.v01 { display: grid; grid-template-columns: 350px 1fr; min-height: 0; }
.v01 .side { padding: 12px 12px 12px 52px; border-right: 1px solid var(--border); box-shadow: 2px 0 8px rgba(0,0,0,.05); }
.v01 details { border-radius: 10px; background: var(--bg); padding: 6px 10px; }
.v01 details[open] > summary { margin-bottom: 6px; }
.v01 summary { letter-spacing: .02em; }
.v01 button { border-radius: 6px; padding: 4px 12px; }
.v01 button:hover { background: var(--panel); }
.v01 .legend { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 10px; }
.v01 .chip { display: inline-flex; align-items: center; gap: 6px; padding: 2px 10px; border-radius: 999px;
  border: 1px solid var(--border); background: var(--bg); color: var(--fg); font-size: 12px; }
.v01 .chip i { width: 10px; height: 10px; border-radius: 3px; display: inline-block; }
";

#[component]
fn Legend() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="legend">
            {move || {
                ctx.node_types
                    .get()
                    .into_iter()
                    .map(|t| {
                        let color = ctx.sim.with_value(|s| s.mapping.style(&t).color.clone());
                        view! { <span class="chip"><i style=format!("background:{color}")></i>{t}</span> }
                    })
                    .collect_view()
            }}
        </div>
    }
}

fn body() -> AnyView {
    view! {
        <style>{CSS}</style>
        <div class="body v01">
            <div class="side">
                <Legend/><FilterPanel/><LlmPanel/><PathPanel/><SelectionPanel/><ConstraintsPanel/><ParamsPanel/>
            </div>
            <div class="stage">
                <GraphCanvas style=Style { curved: true, card: true, node_scale: 1.15, ..Style::default() }/>
            </div>
        </div>
    }
    .into_any()
}

pub fn variant() -> Variant {
    Variant { id: "v01", name: "Classic", view: body }
}
