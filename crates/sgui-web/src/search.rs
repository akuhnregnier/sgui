//! Ctrl+K fuzzy search over nodes: id (highest weight), then title, then description (fallback). Choosing a
//! result selects and centres the node; "filter graph to matches" restricts the graph to all matches.
use crate::{ctx::Ctx, look::Glyph};
use leptos::{html, prelude::*};

const SHOWN: usize = 50;

#[component]
pub fn SearchButton() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <button class="search-btn" data-testid="search-button" title="Search nodes (Ctrl+K)" on:click=move |_| ctx.search_open.set(true)>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true">
                <circle cx="10" cy="10" r="6.5"/><line x1="15" y1="15" x2="21" y2="21"/></svg>
            <span>"Search nodes"</span><kbd>"Ctrl K"</kbd>
        </button>
        <span class="chip search-chip" data-testid="search-chip" hidden=move || ctx.search_filter.get().is_empty()>
            {move || format!("filter: \u{201C}{}\u{201D} ({})", ctx.search_filter.get(), ctx.search_count.get())}
            <button class="icon" data-testid="search-clear" title="Clear search filter" on:click=move |_| ctx.search_filter_on.set(false)>"\u{00D7}"</button>
        </span>
    }
}

#[component]
pub fn SearchModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let active = RwSignal::new(0usize);
    let input = NodeRef::<html::Input>::new();
    let results = Memo::new(move |_| {
        ctx.total.track();
        ctx.ready.track();
        let q = ctx.search_query.get();
        ctx.sim.with_value(|s| {
            s.index
                .query(&q)
                .into_iter()
                .filter(|(i, _)| s.filter_mask[*i])
                .collect::<Vec<_>>()
        })
    });
    // "Filter graph to matches": every match, not just the shown ones.
    Effect::new(move |_| {
        let (on, q, res) = (ctx.search_filter_on.get(), ctx.search_query.get(), results.get());
        if on && !q.trim().is_empty() {
            let mut mask = vec![false; ctx.sim.with_value(|s| s.graph.nodes.len())];
            for (i, _) in res {
                mask[i] = true;
            }
            ctx.set_search_filter(&q, Some(mask));
        } else if !ctx.search_filter.get_untracked().is_empty() {
            ctx.set_search_filter("", None);
        }
    });
    Effect::new(move |_| {
        if ctx.search_open.get() {
            active.set(0);
            request_animation_frame(move || {
                if let Some(i) = input.get_untracked() {
                    let _ = i.focus();
                    i.select();
                }
            });
        } else if let Some(i) = input.get_untracked() {
            // A hidden modal must not keep focus: the input would swallow the hotkeys.
            let _ = i.blur();
        }
    });
    let choose = move |i: usize| {
        ctx.search_open.set(false);
        ctx.select(Some(i));
        ctx.centre_on(i);
    };
    let key = move |ev: web_sys::KeyboardEvent| {
        let n = results.with(|r| r.len().min(SHOWN));
        match ev.key().as_str() {
            "ArrowDown" => {
                ev.prevent_default();
                active.update(|a| *a = (*a + 1).min(n.saturating_sub(1)));
            }
            "ArrowUp" => {
                ev.prevent_default();
                active.update(|a| *a = a.saturating_sub(1));
            }
            "Enter" => {
                if let Some(&(i, _)) = results.with(|r| r.get(active.get_untracked()).copied()).as_ref() {
                    choose(i);
                }
            }
            _ => {}
        }
    };
    view! {
        <div class="modal-back" data-testid="search-modal" hidden=move || !ctx.search_open.get()
            on:mousedown=move |_| ctx.search_open.set(false)>
            <div class="modal" on:mousedown=|ev| ev.stop_propagation()>
                <input type="text" node_ref=input data-testid="search-input" placeholder="Search nodes by id, title or description"
                    prop:value=move || ctx.search_query.get()
                    on:input=move |ev| { ctx.search_query.set(event_target_value(&ev)); active.set(0); }
                    on:keydown=key />
                <label class="inline"><input type="checkbox" data-testid="search-filter-toggle"
                    prop:checked=move || ctx.search_filter_on.get()
                    on:change=move |ev| ctx.search_filter_on.set(event_target_checked(&ev)) />
                    " filter graph to matches"</label>
                <div class="muted" data-testid="search-count">{move || format!("{} matches", results.with(Vec::len))}</div>
                <ul class="results" data-testid="search-results">
                    {move || ctx.sim.with_value(|s| {
                        results.get().into_iter().take(SHOWN).enumerate().map(|(r, (i, _))| {
                            let n = &s.graph.nodes[i];
                            let look = s.looks[s.node_style[i] as usize].clone();
                            let shape = look.shape;
                            view! { <li class:on=move || active.get() == r>
                                <button data-testid="search-result" data-id=n.id.clone() on:click=move |_| choose(i)
                                    on:mousemove=move |_| active.set(r)>
                                    <Glyph shape=shape color=Signal::derive(move || look.color(ctx.dark()))/>
                                    <span class="r-label">{n.label.clone()}</span><span class="muted id">{n.id.clone()}</span>
                                </button></li> }
                        }).collect_view()
                    })}
                </ul>
            </div>
        </div>
    }
}
