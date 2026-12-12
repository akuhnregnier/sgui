//! 06 Dense/Data: compact nodes, panels in a slim sidebar, sortable node table at the bottom synced with the selection.
use super::Variant;
use leptos::{html, prelude::*};
use sgui_web::{
    ctx::{Ctx, Labels, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
};

pub fn variant() -> Variant {
    Variant { id: "v06", name: "Dense / data", view }
}

#[derive(Clone)]
struct Row {
    i: usize,
    id: String,
    ty: String,
    color: String,
    label: String,
    deg: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Col {
    Id,
    Type,
    Label,
    Deg,
}

fn view() -> AnyView {
    let ctx = expect_context::<Ctx>();
    // Tight default layout (only applied while params are still the defaults; undone on leave if untouched).
    let dense = {
        let mut p = ctx.params.get_untracked();
        (p.node_radius, p.link_distance, p.charge, p.padding) = (4.0, 34.0, -45.0, 2.0);
        p
    };
    if ctx.params.get_untracked() == Default::default() {
        ctx.params.set(dense.clone());
    }
    on_cleanup(move || {
        if ctx.params.get_untracked() == dense {
            ctx.params.set(Default::default());
        }
    });
    let sort = RwSignal::new((Col::Id, true));
    let wrap = NodeRef::<html::Div>::new();

    let rows = move || {
        ctx.ready.track();
        ctx.total.track();
        ctx.visible.track();
        let (col, asc) = sort.get();
        let mut v: Vec<Row> = ctx.sim.with_value(|s| {
            let adj = s.graph.adjacency();
            s.graph
                .nodes
                .iter()
                .enumerate()
                .filter(|(i, _)| s.mask[*i])
                .map(|(i, n)| Row {
                    i,
                    id: n.id.clone(),
                    ty: n.ty.clone(),
                    color: s.mapping.style(&n.ty).color,
                    label: n.label.clone(),
                    deg: adj[i].len(),
                })
                .collect()
        });
        v.sort_by(|a, b| {
            let o = match col {
                Col::Id => a.id.cmp(&b.id),
                Col::Type => a.ty.cmp(&b.ty).then(a.id.cmp(&b.id)),
                Col::Label => a.label.cmp(&b.label).then(a.id.cmp(&b.id)),
                Col::Deg => a.deg.cmp(&b.deg).then(a.id.cmp(&b.id)),
            };
            if asc { o } else { o.reverse() }
        });
        v
    };

    // Selection (canvas or table) scrolls the table to the selected row.
    Effect::new(move |_| {
        ctx.selected.track();
        let (Some(w), Some(i)) = (wrap.get(), ctx.sim.with_value(|s| s.selected)) else { return };
        request_animation_frame(move || {
            if let Ok(Some(el)) = w.query_selector(&format!("[data-i=\"{i}\"]")) {
                let (wr, er) = (w.get_bounding_client_rect(), el.get_bounding_client_rect());
                if er.top() < wr.top() + 24.0 || er.bottom() > wr.bottom() {
                    w.set_scroll_top((w.scroll_top() as f64 + er.top() - wr.top() - wr.height() / 2.0) as i32);
                }
            }
        });
    });

    let pick = move |i: usize| {
        ctx.select(Some(i));
        ctx.sim.update_value(|s| {
            let (w, h) = s.canvas.as_ref().map(|c| (c.client_width() as f64, c.client_height() as f64)).unwrap_or((0.0, 0.0));
            let p = s.layout.pos[i];
            s.view.tx = w / 2.0 - p[0] * s.view.k;
            s.view.ty = h / 2.0 - p[1] * s.view.k;
            s.dirty = true;
        });
    };
    let head = move |col: Col, name: &'static str, class: &'static str| {
        view! {
            <th class=class on:click=move |_| sort.update(|(c, a)| if *c == col { *a = !*a } else { *c = col; *a = true })>
                {name}{move || { let (c, a) = sort.get(); if c == col { if a { " \u{25B2}" } else { " \u{25BC}" } } else { "" } }}
            </th>
        }
    };
    let style = Style { labels: Labels::Active, arrows: false, node_scale: 0.7, ..Style::default() };
    view! {
        <div class="body v06">
            <style>{CSS}</style>
            <div class="side">
                <FilterPanel/><PathPanel/><SelectionPanel/><ConstraintsPanel/><LlmPanel/><ParamsPanel/>
            </div>
            <div class="stage"><GraphCanvas style=style/></div>
            <div class="tablewrap" node_ref=wrap>
                <table>
                    <thead><tr>
                        {head(Col::Id, "id", "")}{head(Col::Type, "type", "")}{head(Col::Label, "label", "")}{head(Col::Deg, "degree", "num")}
                    </tr></thead>
                    <tbody>{move || rows().into_iter().map(|r| {
                        let id = r.id.clone();
                        let i = r.i;
                        view! {
                            <tr data-i=i.to_string() class:sel=move || ctx.selected.get() == id on:click=move |_| pick(i)>
                                <td class="mono">{r.id}</td>
                                <td><span class="dot" style=format!("background:{}", r.color)></span>{r.ty}</td>
                                <td>{r.label}</td>
                                <td class="num">{r.deg}</td>
                            </tr>
                        }
                    }).collect_view()}</tbody>
                </table>
            </div>
        </div>
    }
    .into_any()
}

const CSS: &str = r#"
.v06 { grid-template-columns: 240px 1fr; grid-template-rows: minmax(0, 1fr) 250px; }
.v06 .side { grid-row: 1 / 3; padding: 6px; font-size: 12px; }
.v06 .side details { margin-bottom: 5px; padding: 2px 6px; }
.v06 .side textarea { min-height: 48px; }
.v06 .side pre { max-height: 120px; font-size: 11px; }
.v06 .stage { min-height: 0; }
.v06 .tablewrap { overflow: auto; background: var(--panel); border-top: 1px solid var(--border); min-height: 0; }
.v06 table { width: 100%; border-collapse: collapse; font-size: 12px; }
.v06 th { position: sticky; top: 0; background: var(--panel); text-align: left; padding: 3px 8px; cursor: pointer; user-select: none; color: var(--muted); font-weight: 600; border-bottom: 1px solid var(--border); white-space: nowrap; }
.v06 th:hover { color: var(--accent); }
.v06 td { padding: 1px 8px; border-bottom: 1px solid color-mix(in srgb, var(--border) 55%, transparent); white-space: nowrap; max-width: 420px; overflow: hidden; text-overflow: ellipsis; }
.v06 tbody tr { cursor: pointer; }
.v06 tbody tr:nth-child(even) { background: color-mix(in srgb, var(--fg) 3%, transparent); }
.v06 tbody tr:hover { background: color-mix(in srgb, var(--accent) 12%, transparent); }
.v06 tbody tr.sel { background: color-mix(in srgb, var(--accent) 28%, transparent); font-weight: 600; }
.v06 .num { text-align: right; font-variant-numeric: tabular-nums; }
.v06 .mono { font-family: ui-monospace, monospace; }
.v06 .dot { display: inline-block; width: 8px; height: 8px; border-radius: 2px; margin-right: 6px; }
"#;
