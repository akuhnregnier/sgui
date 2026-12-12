//! Path explorer: path-finding first. Pickers sit on top, found paths are listed beside the canvas.
use super::Variant;
use leptos::prelude::*;
use sgui_core::{find_paths, Filter};
use sgui_web::{
    ctx::{Ctx, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
};

const CSS: &str = "
.v09 { display: grid; grid-template-rows: auto 1fr; min-height: 0; }
.v09 .top { display: grid; grid-template-columns: minmax(260px, 420px) 1fr; gap: 12px; padding: 8px 12px;
  background: var(--panel); border-bottom: 2px solid var(--accent); align-items: start; max-height: 45vh; overflow: auto; }
.v09 .top details { margin: 0; }
.v09 .main { display: grid; grid-template-columns: 290px 1fr 340px; min-height: 0; }
.v09 .paths { overflow: auto; background: var(--panel); border-left: 1px solid var(--border); padding: 8px; }
.v09 .main .side:not(.right) { padding-left: 46px; }
.v09 .main .side.right { padding-right: 0; }
.v09 .paths { padding-right: 46px; }
.v09 .paths h3{ margin: 4px 0 8px; font-size: 13px; }
.v09 .path { display: flex; flex-wrap: wrap; gap: 2px; align-items: center; padding: 4px 6px; margin-bottom: 6px;
  border: 1px solid var(--border); border-left: 4px solid var(--accent); border-radius: 4px; }
.v09 .path button { border: 0; background: transparent; padding: 0 3px; color: var(--accent); }
.v09 .path .sep { color: var(--muted); }
.v09 .hint { color: var(--muted); margin-bottom: 6px; }
";

#[component]
fn PathList() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let paths = move || {
        let Ok(Filter::Path { from, to, opts }) = Filter::parse(&ctx.filter_text.get()) else {
            return None;
        };
        ctx.sim.with_value(|s| {
            let (a, b) = (s.graph.index_of(&from)?, s.graph.index_of(&to)?);
            let mut ps = find_paths(&s.graph, a, b, &opts);
            ps.sort_by_key(Vec::len);
            let total = ps.len();
            let rows: Vec<Vec<(usize, String)>> = ps
                .into_iter()
                .take(60)
                .map(|p| p.into_iter().map(|i| (i, s.graph.nodes[i].label.clone())).collect())
                .collect();
            Some((total, rows))
        })
    };
    view! {
        <div class="paths">
            <h3>"Paths"</h3>
            {move || match paths() {
                None => view! { <div class="hint">"Pick From and To, then Show paths. Everything off the paths is hidden."</div> }.into_any(),
                Some((total, rows)) => view! {
                    <div class="hint">{format!("{total} path(s), shortest first{}", if total > rows.len() { ", first 60 shown" } else { "" })}</div>
                    {rows.into_iter().map(|p| {
                        let n = p.len();
                        view! { <div class="path">{p.into_iter().enumerate().map(|(k, (i, label))| view! {
                            <button on:click=move |_| ctx.select(Some(i))>{label}</button>
                            {(k + 1 < n).then(|| view! { <span class="sep">"→"</span> })}
                        }).collect_view()}</div> }
                    }).collect_view()}
                }.into_any(),
            }}
        </div>
    }
}

pub fn variant() -> Variant {
    Variant {
        id: "v09",
        name: "Path explorer",
        view: || {
            view! {
                <style>{CSS}</style>
                <div class="v09">
                    <div class="top"><PathPanel/><FilterPanel/></div>
                    <div class="main">
                        <div class="side"><ParamsPanel/><LlmPanel/></div>
                        <div class="stage"><GraphCanvas style=Style { curved: true, dim: true, node_scale: 1.2, ..Style::default() }/></div>
                        <div class="side right" style="padding:0"><PathList/><div style="padding:8px"><SelectionPanel/><ConstraintsPanel/></div></div>
                    </div>
                </div>
            }
            .into_any()
        },
    }
}
