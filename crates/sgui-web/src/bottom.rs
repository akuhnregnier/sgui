//! Bottom bar: ancestors and descendants of the selected node (speedscope sandwich style), over edge types the
//! user picks (default: mapped contains + depends_on). Collapsible and maximisable (`data-state` min|mid|max).
use crate::{
    ctx::Ctx,
    graphops::closure,
    look::{Glyph, Look},
    ui,
};
use leptos::prelude::*;
use serde_json::json;

/// (node, hops, label, id, look, selectable)
type Row = (usize, usize, String, String, Look, bool);

const CAP: usize = 400;

fn rows(ctx: Ctx, forward: bool) -> (usize, Vec<Row>) {
    ctx.selected.track();
    let types = ctx.sandwich_types.get();
    ctx.sim.with_value(|s| {
        let Some(sel) = s.selected else { return (0, vec![]) };
        let all = closure(&s.graph, sel, &types, forward);
        let n = all.len();
        let rows = all
            .into_iter()
            .take(CAP)
            .map(|(j, h)| {
                let nd = &s.graph.nodes[j];
                (
                    j,
                    h,
                    nd.label.clone(),
                    nd.id.clone(),
                    s.looks[s.node_style[j] as usize].clone(),
                    s.filter_mask[j] && s.search_mask.as_ref().is_none_or(|m| m[j]),
                )
            })
            .collect();
        (n, rows)
    })
}

fn column(ctx: Ctx, title: &'static str, tid: &'static str, forward: bool) -> impl IntoView {
    let data = Memo::new(move |_| rows(ctx, forward));
    view! {
        <div class="sw-col" data-testid=tid>
            <h4>{title}" "<span class="pill" data-testid=format!("{tid}-count")>{move || data.get().0}</span></h4>
            <ul class="links">
                {move || {
                    let (n, rs) = data.get();
                    let more = (n > rs.len()).then(|| view! { <li class="muted">{format!("+{} more", n - rs.len())}</li> });
                    let items = rs.into_iter().map(|(j, h, label, id, look, ok)| {
                        let shape = look.shape;
                        let id2 = id.clone();
                        view! { <li><button data-testid="sandwich-item" data-id=id2 data-hops=h disabled=!ok
                            on:click=move |_| { ctx.select(Some(j)); ctx.centre_on(j); }>
                            <Glyph shape=shape color=Signal::derive(move || look.color(ctx.dark()))/>
                            <span class="et">{format!("{h} hop{}", if h == 1 { "" } else { "s" })}</span>
                            <span>{label}</span><span class="muted id">{id}</span></button></li> }
                    }).collect_view();
                    view! { {items}{more} }
                }}
            </ul>
        </div>
    }
}

#[component]
pub fn BottomBar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let state = RwSignal::new(
        ui::get_str("bottom")
            .filter(|s| ["min", "mid", "max"].contains(&s.as_str()))
            .unwrap_or_else(|| "mid".into()),
    );
    let height = ui::remembered_size("bottom", 230.0);
    ui::on_reset(move || state.set("mid".into()));
    let fs = ui::fullscreen();
    // Fullscreen shows the bar minimised without changing the remembered state.
    let shown = Signal::derive(move || if fs.get() { "min".to_owned() } else { state.get() });
    let set = move |v: &str| {
        if let Some(f) = use_context::<ui::Fullscreen>().filter(|f| f.0.get_untracked()) {
            f.0.set(false);
            return;
        }
        state.set(v.to_owned());
        ui::set("bottom", json!(v));
    };
    let toggle_types = move |t: String, on: bool| {
        ctx.sandwich_types.update(|l| {
            l.retain(|x| *x != t);
            if on {
                l.push(t);
            }
        })
    };
    let counts = move || {
        let (a, d) = (rows(ctx, false).0, rows(ctx, true).0);
        format!("{a} ancestors, {d} descendants")
    };
    view! {
        <div class="bottom" data-testid="bottom-bar" data-state=move || shown.get() style=move || format!("--bh:{}px", height.get())>
            <ui::Splitter id="bottom" vertical=false grow=-1.0 size=height default=230.0 min=80.0
                max=ui::viewport_max(false, 0.75, 4000.0)
                on_start=Callback::new(move |_| if state.get_untracked() != "mid" { set("mid") })/>
            <div class="bottom-head">
                <button class="icon" data-testid="bottom-toggle" title="Collapse / expand"
                    on:click=move |_| set(if state.get_untracked() == "min" { "mid" } else { "min" })>
                    {move || if shown.get() == "min" { "\u{25B4}" } else { "\u{25BE}" }}</button>
                <strong>"Ancestors / descendants"</strong>
                <span class="muted" data-testid="sandwich-summary">{move || if ctx.selected.get().is_empty() { String::new() } else { counts() }}</span>
                <span class="grow"></span>
                <details class="menu" data-testid="sandwich-types">
                    <summary>{move || format!("Edges: {}", ctx.sandwich_types.get().join(", "))}</summary>
                    <div class="menu-pop">
                        {move || ctx.edge_types.get().into_iter().map(|t| {
                            let t2 = t.clone();
                            let t3 = t.clone();
                            view! { <label><input type="checkbox" data-testid="sandwich-type" data-type=t.clone()
                                prop:checked=move || ctx.sandwich_types.get().contains(&t2)
                                on:change=move |ev| toggle_types(t3.clone(), event_target_checked(&ev)) />{t}</label> }
                        }).collect_view()}
                    </div>
                </details>
                <button class="icon" data-testid="bottom-max" title="Maximise / restore"
                    on:click=move |_| set(if state.get_untracked() == "max" { "mid" } else { "max" })>
                    {move || if state.get() == "max" { "\u{2921}" } else { "\u{2922}" }}</button>
            </div>
            <div class="bottom-body" hidden=move || shown.get() == "min">
                {move || ctx.selected.get().is_empty().then(|| view! { <div class="empty">"Select a node to see its ancestors and descendants."</div> })}
                <div class="sw" hidden=move || ctx.selected.get().is_empty()>
                    {column(ctx, "Ancestors", "sandwich-ancestors", false)}
                    {column(ctx, "Descendants", "sandwich-descendants", true)}
                </div>
            </div>
        </div>
    }
}
