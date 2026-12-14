//! Reusable side panels. Variants compose these (or write their own) around `GraphCanvas`.
use crate::{
    api,
    ctx::Ctx,
    ui::{self, AutoTextarea, Panel},
};
use leptos::prelude::*;
use serde_json::{json, Value};
use sgui_core::nl_filter::{Session, Step};
use sgui_core::{find_paths, Filter, Params, PathOpts};

fn range(name: &str) -> (f64, f64, f64) {
    match name {
        "link_distance" => (10.0, 300.0, 1.0),
        "link_strength" | "center_strength" | "drag_coupling" => (0.0, 1.0, 0.01),
        "charge" => (-1000.0, 0.0, 5.0),
        "velocity_decay" | "alpha_decay" => (0.0, 0.2, 0.005),
        "node_radius" | "padding" | "drag_distance" => (0.0, 60.0, 1.0),
        "arrow_size" => (0.0, 40.0, 1.0),
        _ => (0.0, 100.0, 1.0),
    }
}

#[component]
pub fn ParamsPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let names: Vec<String> = match serde_json::to_value(ctx.params.get_untracked()) {
        Ok(Value::Object(m)) => m.keys().cloned().collect(),
        _ => vec![],
    };
    let row = move |name: String| {
        let (lo, hi, step) = range(&name);
        let n1 = name.clone();
        let n2 = name.clone();
        let set = move |v: Value| {
            ctx.params.update(|p| {
                if let Ok(Value::Object(mut m)) = serde_json::to_value(&*p) {
                    m.insert(n2.clone(), v);
                    if let Ok(np) = serde_json::from_value(Value::Object(m)) {
                        *p = np;
                    }
                }
            })
        };
        let cur = move || {
            serde_json::to_value(ctx.params.get())
                .ok()
                .and_then(|v| v.get(&n1).cloned())
                .unwrap_or(Value::Null)
        };
        let tid = format!("param-{name}");
        let label = name.replace('_', " ");
        let cur2 = cur.clone();
        let is_bool =
            serde_json::to_value(ctx.params.get_untracked()).is_ok_and(|v| v.get(&name).is_some_and(Value::is_boolean));
        let input = if is_bool {
            view! { <input type="checkbox" data-testid=tid prop:checked=move || cur().as_bool().unwrap_or(false)
            on:change=move |ev| set(json!(event_target_checked(&ev))) /> }
            .into_any()
        } else {
            view! { <input type="range" data-testid=tid min=lo max=hi step=step
            prop:value=move || cur().as_f64().unwrap_or(0.0)
            on:input=move |ev| set(json!(event_target_value(&ev).parse::<f64>().unwrap_or(0.0))) /> }
            .into_any()
        };
        view! { <label>{label}{input}<span class="pill">{move || cur2().to_string()}</span></label> }
    };
    // Rendered from `Params::kind`: fixed layouts show only the non-physics fields.
    let rows = move || {
        let fixed = ctx.mode.get().fixed();
        names
            .iter()
            .filter(|n| !fixed || Params::kind(n).in_fixed())
            .cloned()
            .map(row)
            .collect_view()
    };
    // Reset restores ALL params (also the ones hidden in the current mode).
    view! { <Panel id="params" title="Layout params" open=false><div data-testid="params">{rows}
    <button data-testid="params-reset" on:click=move |_| ctx.params.set(Default::default())>"Reset"</button></div></Panel> }
}

/// Delay before a hand-edited filter is applied (only the latest edit applies).
const FILTER_DEBOUNCE_MS: u64 = 400;

#[component]
pub fn FilterPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let edits = StoredValue::new(0u32);
    // Hand edits re-apply after a short pause; invalid JSON shows an error and keeps the last good filter.
    let on_input = move |text: String| {
        ctx.filter_text.set(text);
        let n = edits.get_value() + 1;
        edits.set_value(n);
        set_timeout(
            move || {
                if edits.get_value() == n {
                    ctx.apply_filter(&ctx.filter_text.get_untracked());
                }
            },
            std::time::Duration::from_millis(FILTER_DEBOUNCE_MS),
        );
    };
    view! {
        <Panel id="filter" title="Filter (DSL)">
            <AutoTextarea testid="filter-input" placeholder=r#"{"op":"type","types":["behavior"]}"#
                rows=3 value=Signal::derive(move || ctx.filter_text.get()) on_input=Callback::new(on_input)/>
            <div class="muted ta-hint">"Filter JSON; applies as you type."</div>
            <button data-testid="filter-apply" on:click=move |_| ctx.apply_filter(&ctx.filter_text.get_untracked())>"Apply"</button>
            <button data-testid="filter-clear" on:click=move |_| { edits.update_value(|n| *n += 1); ctx.filter_text.set(String::new()); ctx.apply_filter(""); }>"Clear"</button>
            <div class="err" data-testid="filter-error">{move || ctx.filter_error.get()}</div>
        </Panel>
    }
}

/// Repairs allowed after the first model call (so up to 3 calls).
const MAX_REPAIRS: usize = 2;

#[component]
pub fn LlmPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    // idle | thinking | repairing | failed | done
    let state = RwSignal::new("idle");
    let status = RwSignal::new(String::new());
    let model = RwSignal::new(String::new());
    leptos::task::spawn_local(async move {
        if let Ok(s) = api::get_config().await {
            let get = |k: &str| {
                s.iter()
                    .find(|x| x.key == k)
                    .and_then(|x| x.value.as_str().map(str::to_owned))
                    .unwrap_or_default()
            };
            let m = get("llm.model");
            model.set(if m.is_empty() { get("llm.provider") } else { m });
        }
    });
    let submit = move || {
        let q = ctx.llm_input.get_untracked();
        if q.trim().is_empty() || ctx.llm_busy.get_untracked() {
            return;
        }
        ctx.llm_busy.set(true);
        ctx.llm_error.set(String::new());
        state.set("thinking");
        status.set("Thinking\u{2026}".into());
        let mut session = ctx.sim.with_value(|s| Session::new(&s.graph, &q, MAX_REPAIRS));
        leptos::task::spawn_local(async move {
            loop {
                let reply = api::llm_complete(session.system(), session.messages()).await;
                let reply = reply.map(|(text, m)| {
                    if !m.is_empty() {
                        model.set(m);
                    }
                    text
                });
                match ctx.sim.with_value(|s| session.feed(&s.graph, reply)) {
                    Step::Retry { errors } => {
                        state.set("repairing");
                        status.set(format!(
                            "Attempt {}/{}: repairing, the model is told: {}",
                            session.attempts() + 1,
                            session.max_attempts(),
                            errors.join("; ")
                        ));
                    }
                    Step::Done(r) => {
                        ctx.filter_text.set(r.json.clone());
                        ctx.apply_filter(&r.json);
                        state.set("done");
                        status.set(format!("Applied (attempt {}/{})", r.attempts, session.max_attempts()));
                        break;
                    }
                    Step::Failed(f) => {
                        state.set("failed");
                        status.set(format!(
                            "Failed after {} attempt(s): {}",
                            f.attempts,
                            f.errors.join("; ")
                        ));
                        ctx.llm_error.set(f.errors.join("; "));
                        break;
                    }
                }
            }
            ctx.llm_busy.set(false);
        });
    };
    let run = move |_| submit();
    let clear = move |_| {
        ctx.llm_input.set(String::new());
        ctx.llm_error.set(String::new());
        state.set("idle");
        status.set(String::new());
    };
    view! {
        <Panel id="llm" title="Ask (LLM filter)" open=false>
            <AutoTextarea testid="llm-input" placeholder="Ask in plain English\u{2026}"
                rows=3 value=Signal::derive(move || ctx.llm_input.get()) on_input=Callback::new(move |t| ctx.llm_input.set(t))
                on_keydown=Callback::new(move |ev: web_sys::KeyboardEvent| {
                    if ev.key() == "Enter" && (ev.ctrl_key() || ev.meta_key()) {
                        ev.prevent_default();
                        submit();
                    }
                })/>
            <div class="muted ta-hint" data-testid="llm-hint">{format!("{}+Enter to run, Ctrl+J to focus.", ui::mod_key())}</div>
            <button data-testid="llm-run" on:click=run prop:disabled=move || ctx.llm_busy.get()>"Ask"</button>
            <button data-testid="llm-clear" on:click=clear>"Clear"</button>
            <div class="muted" data-testid="llm-model">{move || model.get()}</div>
            <div class="muted" data-testid="llm-status" data-state=move || state.get()>{move || status.get()}</div>
            <div class="err" data-testid="llm-error">{move || ctx.llm_error.get()}</div>
        </Panel>
    }
}

#[component]
pub fn PathPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let (from, to, et) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let (shortest, max_len) = (RwSignal::new(false), RwSignal::new(6usize));
    let apply = move |_| {
        let (f, t) = (from.get_untracked(), to.get_untracked());
        if f.is_empty() || t.is_empty() {
            return;
        }
        let edge_types = if et.get_untracked().is_empty() {
            vec![]
        } else {
            vec![et.get_untracked()]
        };
        let opts = PathOpts {
            edge_types,
            max_len: max_len.get_untracked(),
            shortest_only: shortest.get_untracked(),
            ..Default::default()
        };
        let n = ctx
            .sim
            .with_value(|s| match (s.graph.index_of(&f), s.graph.index_of(&t)) {
                (Some(a), Some(b)) => find_paths(&s.graph, a, b, &opts).len(),
                _ => 0,
            });
        ctx.path_info.set(n.to_string());
        let filter = Filter::Path { from: f, to: t, opts };
        ctx.set_filter(&filter);
    };
    let ids = move || {
        ctx.node_ids
            .get()
            .into_iter()
            .map(|id| view! { <option value=id.clone()>{id.clone()}</option> })
            .collect_view()
    };
    view! {
        <Panel id="paths" title="Paths between nodes" open=false>
            <label>"From"<select data-testid="path-from" on:change=move |ev| from.set(event_target_value(&ev))>
                <option value="">"-"</option>{ids}</select></label>
            <label>"To"<select data-testid="path-to" on:change=move |ev| to.set(event_target_value(&ev))>
                <option value="">"-"</option>{ids}</select></label>
            <label>"Edge type"<select data-testid="path-edge-type" on:change=move |ev| et.set(event_target_value(&ev))>
                <option value="">"any"</option>
                {move || ctx.edge_types.get().into_iter().map(|t| view! { <option value=t.clone()>{t.clone()}</option> }).collect_view()}
            </select></label>
            <label>"Max length"<input type="number" min="1" max="20" data-testid="path-max-len" prop:value=move || max_len.get()
                on:input=move |ev| max_len.set(event_target_value(&ev).parse().unwrap_or(6)) /></label>
            <label><input type="checkbox" data-testid="path-shortest" on:change=move |ev| shortest.set(event_target_checked(&ev)) />" shortest only"</label>
            <button data-testid="path-apply" on:click=apply>"Show paths"</button>
            <span class="pill" data-testid="path-count">{move || ctx.path_info.get()}</span>
        </Panel>
    }
}

/// Constraints of the selected node: own and inherited (via `contains`) with provenance. Muted note when
/// the graph has none. Clicking a source selects it; the toggle highlights the propagation path on the canvas.
#[component]
pub fn ConstraintsPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let select_id = move |id: &str| {
        let i = ctx.sim.with_value(|s| s.graph.index_of(id));
        ctx.select(i);
    };
    let filter = move |f: Filter| ctx.set_filter(&f);
    view! {
        <Panel id="constraints" title="Constraints">
        {move || if !ctx.has_constraints.get() {
            view! { <div class="muted" data-testid="constraints-none">"No constraints in this graph"</div> }.into_any()
        } else {
            let sel = ctx.selected.get();
            let items = if sel.is_empty() { vec![] } else { ctx.constraints_of(&sel) };
            let body = if sel.is_empty() {
                view! { <div class="muted" data-testid="constraints-empty">"Select a node"</div> }.into_any()
            } else if items.is_empty() {
                view! { <div class="muted" data-testid="constraints-empty">"No constraints on this node"</div> }.into_any()
            } else {
                items.into_iter().map(|c| {
                    let label = c.text.unwrap_or(c.title);
                    let (src, inherited) = (c.source, c.inherited);
                    let (src2, src3) = (src.clone(), src.clone());
                    let route = (c.path.len() > 1).then(|| c.path.join(" \u{2192} "));
                    let (origin, layer) = (c.origin, c.layer.unwrap_or_default());
                    let how = match origin {
                        "inherited" => "inherited from ".to_string(),
                        "layer" => format!("via layer {layer} (distance {}) from ", c.distance),
                        "direct+layer" => format!("direct and via layer {layer} from "),
                        _ => "from ".to_string(),
                    };
                    view! {
                        <div class="constraint" data-testid="constraint-item" data-inherited=inherited.to_string() data-origin=origin data-layer=layer data-source=src3>
                            <div>{label}</div>
                            <div class="muted">
                                {how}
                                <button data-testid="constraint-source" on:click=move |_| select_id(&src2)>{src}</button>
                            </div>
                            {route.map(|r| view! { <div class="muted" data-testid="constraint-path">{r}</div> })}
                        </div>
                    }
                }).collect_view().into_any()
            };
            let sel2 = sel.clone();
            view! {
                <div data-testid="constraints">
                    {body}
                    <label><input type="checkbox" data-testid="constraint-highlight"
                        prop:checked=move || ctx.constraint_hl.get()
                        on:change=move |ev| { ctx.constraint_hl.set(event_target_checked(&ev)); ctx.refresh_constraint_hl(); } />
                        " highlight propagation path"</label>
                    <button data-testid="constraint-filter-by" prop:disabled=sel.is_empty()
                        on:click=move |_| filter(Filter::ConstrainedBy { id: sel2.clone() })>"Nodes constrained by this"</button>
                    <button data-testid="constraint-filter-has" on:click=move |_| filter(Filter::HasConstraints)>"Nodes with constraints"</button>
                </div>
            }.into_any()
        }}
        </Panel>
    }
}
