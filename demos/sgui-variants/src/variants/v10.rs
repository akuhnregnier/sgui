//! Heatmap/Metrics: degree metrics sidebar with a degree histogram, hub list and per-type counts.
use super::Variant;
use leptos::prelude::*;
use sgui_web::{
    ctx::{degree_metric, Ctx, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
};

const CSS: &str = "
.body.v10 { grid-template-columns: 290px 1fr 330px; }
.body.v10 .side { padding-left: 46px; padding-right: 46px; }
.body.v10 .side.right { padding-left: 8px; }
.body.v10 .side:not(.right) { padding-right: 8px; }
.v10 .bar { display: flex; align-items: center; gap: 6px; font-size: 11px; margin: 1px 0; }
.v10 .bar .lbl { width: 34px; text-align: right; color: var(--muted); }
.v10 .bar .fill { height: 10px; border-radius: 2px; min-width: 2px; }
.v10 .bar .n { color: var(--muted); }
.v10 .kpis { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; margin-bottom: 8px; }
.v10 .kpi { border: 1px solid var(--border); border-radius: 6px; padding: 4px 8px; }
.v10 .kpi b { display: block; font-size: 18px; }
.v10 .kpi span { color: var(--muted); font-size: 11px; }
.v10 .hub { display: flex; justify-content: space-between; width: 100%; border: 0; background: transparent; padding: 2px 4px; text-align: left; }
.v10 .hub:hover { background: var(--bg); }
.v10 .swatch { display: inline-block; width: 10px; height: 10px; border-radius: 50%; margin-right: 6px; }
";

struct Metrics {
    nodes: usize,
    edges: usize,
    max_deg: usize,
    avg_deg: f64,
    hist: Vec<(String, usize, f64)>,
    hubs: Vec<(usize, String, usize)>,
    types: Vec<(String, String, usize)>,
}

/// Degree metrics over the currently visible subgraph.
fn compute(ctx: Ctx) -> Metrics {
    ctx.visible.track();
    ctx.total.track();
    ctx.filter_text.track();
    ctx.sim.with_value(|s| {
        let n = s.graph.nodes.len();
        let mut deg = vec![0usize; n];
        let mut edges = 0;
        for e in s.graph.edges.iter().filter(|e| s.mask[e.from] && s.mask[e.to] && e.from != e.to) {
            deg[e.from] += 1;
            deg[e.to] += 1;
            edges += 1;
        }
        let vis: Vec<usize> = (0..n).filter(|&i| s.mask[i]).collect();
        let max_deg = vis.iter().map(|&i| deg[i]).max().unwrap_or(0);
        let avg_deg = if vis.is_empty() { 0.0 } else { 2.0 * edges as f64 / vis.len() as f64 };
        // 8 equal-width degree buckets.
        let w = (max_deg / 8 + 1).max(1);
        let mut b = vec![0usize; max_deg / w + 1];
        for &i in &vis {
            b[deg[i] / w] += 1;
        }
        let top = b.iter().copied().max().unwrap_or(1).max(1) as f64;
        let hist = b
            .iter()
            .enumerate()
            .map(|(k, &c)| {
                let lbl = if w == 1 { format!("{k}") } else { format!("{}-{}", k * w, (k + 1) * w - 1) };
                (lbl, c, c as f64 / top)
            })
            .collect();
        let mut by_deg = vis.clone();
        by_deg.sort_by_key(|&i| std::cmp::Reverse(deg[i]));
        let hubs = by_deg.into_iter().take(10).map(|i| (i, s.graph.nodes[i].label.clone(), deg[i])).collect();
        let mut types: Vec<(String, String, usize)> = s
            .graph
            .node_types()
            .into_iter()
            .map(|t| {
                let c = vis.iter().filter(|&&i| s.graph.nodes[i].ty == t).count();
                let col = s.mapping.style(&t).color.clone();
                (t, col, c)
            })
            .collect();
        types.sort_by_key(|t| std::cmp::Reverse(t.2));
        Metrics { nodes: vis.len(), edges, max_deg, avg_deg, hist, hubs, types }
    })
}

#[component]
fn MetricsPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        {move || {
            let m = compute(ctx);
            view! {
                <details open><summary>"Metrics (visible nodes)"</summary>
                    <div class="kpis">
                        <div class="kpi"><b>{m.nodes}</b><span>"nodes"</span></div>
                        <div class="kpi"><b>{m.edges}</b><span>"edges"</span></div>
                        <div class="kpi"><b>{format!("{:.2}", m.avg_deg)}</b><span>"avg degree"</span></div>
                        <div class="kpi"><b>{m.max_deg}</b><span>"max degree"</span></div>
                    </div>
                </details>
                <details open><summary>"Degree histogram"</summary>
                    {m.hist.into_iter().map(|(l, c, f)| view! {
                        <div class="bar"><span class="lbl">{l}</span>
                            <span class="fill" style=format!("width:{}%;background:var(--accent)", (f * 70.0).max(0.5))></span>
                            <span class="n">{c}</span></div>
                    }).collect_view()}
                </details>
                <details open><summary>"Top hubs"</summary>
                    {m.hubs.into_iter().map(|(i, l, d)| view! {
                        <button class="hub" on:click=move |_| ctx.select(Some(i))><span>{l}</span><span class="pill">{d}</span></button>
                    }).collect_view()}
                </details>
                <details open><summary>"Node types"</summary>
                    {m.types.into_iter().map(|(t, col, c)| view! {
                        <div class="bar"><span class="swatch" style=format!("background:{col}")></span><span>{t}</span>
                            <span class="n">{c}</span></div>
                    }).collect_view()}
                </details>
            }
        }}
    }
}

pub fn variant() -> Variant {
    Variant {
        id: "v10",
        name: "Metrics",
        view: || {
            view! {
                <style>{CSS}</style>
                <div class="body v10">
                    <div class="side"><ParamsPanel/><FilterPanel/><LlmPanel/></div>
                    <div class="stage"><GraphCanvas style=Style { node_scale: 1.1, metric: Some(degree_metric), size_by_metric: true, color_by_metric: true, ..Style::default() }/></div>
                    <div class="side right"><MetricsPanel/><PathPanel/><SelectionPanel/><ConstraintsPanel/></div>
                </div>
            }
            .into_any()
        },
    }
}
