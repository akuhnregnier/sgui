//! Reusable side panels. Variants compose these (or write their own) around `GraphCanvas`.
use crate::{api, ctx::Ctx};
use leptos::prelude::*;
use serde_json::{json, Value};
use sgui_core::{find_paths, Filter, PathOpts};

fn range(name: &str) -> (f64, f64, f64) {
    match name {
        "link_distance" => (10.0, 300.0, 1.0),
        "link_strength" | "center_strength" | "drag_coupling" => (0.0, 1.0, 0.01),
        "charge" => (-1000.0, 0.0, 5.0),
        "velocity_decay" | "alpha_decay" => (0.0, 0.2, 0.005),
        "node_radius" | "padding" | "drag_distance" => (0.0, 60.0, 1.0),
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
    let rows = names
        .into_iter()
        .map(|name| {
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
            let is_bool = serde_json::to_value(ctx.params.get_untracked())
                .is_ok_and(|v| v.get(&name).is_some_and(Value::is_boolean));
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
        })
        .collect_view();
    view! { <details open><summary>"Layout params"</summary><div data-testid="params">{rows}
    <button data-testid="params-reset" on:click=move |_| ctx.params.set(Default::default())>"Reset"</button></div></details> }
}

#[component]
pub fn FilterPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <details open><summary>"Filter (DSL)"</summary>
            <textarea data-testid="filter-input" placeholder=r#"{"op":"type","types":["behavior"]}"#
                prop:value=move || ctx.filter_text.get()
                on:input=move |ev| ctx.filter_text.set(event_target_value(&ev))></textarea>
            <button data-testid="filter-apply" on:click=move |_| ctx.apply_filter(&ctx.filter_text.get_untracked())>"Apply"</button>
            <button data-testid="filter-clear" on:click=move |_| { ctx.filter_text.set(String::new()); ctx.apply_filter(""); }>"Clear"</button>
            <div class="err" data-testid="filter-error">{move || ctx.filter_error.get()}</div>
        </details>
    }
}

const SYSTEM_PROMPT: &str = r#"You translate a natural-language request into a JSON graph filter. Reply with ONLY one JSON object.
Grammar (field "op"): {"op":"all"} | {"op":"type","types":[..]} | {"op":"text","text":".."} | {"op":"edge_type","types":[..]}
| {"op":"neighbourhood","id":"ID","depth":N} | {"op":"path","from":"ID","to":"ID","edge_types":[..],"max_len":N,"shortest_only":bool}
| {"op":"and","args":[..]} | {"op":"or","args":[..]} | {"op":"not","arg":{..}}."#;

#[component]
pub fn LlmPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let run = move |_| {
        let q = ctx.llm_input.get_untracked();
        if q.trim().is_empty() || ctx.llm_busy.get_untracked() {
            return;
        }
        ctx.llm_busy.set(true);
        ctx.llm_error.set(String::new());
        let system = format!(
            "{SYSTEM_PROMPT}\nNode types: {:?}\nEdge types: {:?}\nExample node ids: {:?}",
            ctx.node_types.get_untracked(),
            ctx.edge_types.get_untracked(),
            ctx.node_ids.get_untracked().into_iter().take(20).collect::<Vec<_>>()
        );
        let settings = ctx.llm.get_untracked();
        leptos::task::spawn_local(async move {
            match api::llm_complete(&settings, &system, &q).await {
                Err(e) => ctx.llm_error.set(e),
                Ok(text) => {
                    let json = extract_json(&text);
                    match Filter::parse(&json) {
                        Ok(_) => {
                            ctx.filter_text.set(json.clone());
                            ctx.apply_filter(&json);
                        }
                        Err(e) => ctx.llm_error.set(format!("invalid filter from LLM: {e}")),
                    }
                }
            }
            ctx.llm_busy.set(false);
        });
    };
    let field = |tid: &'static str,
                 label: &'static str,
                 get: fn(&api::LlmSettings) -> String,
                 set: fn(&mut api::LlmSettings, String),
                 secret: bool| {
        let ctx = expect_context::<Ctx>();
        view! { <label>{label}<input type=if secret { "password" } else { "text" } data-testid=tid
        prop:value=move || get(&ctx.llm.get())
        on:input=move |ev| ctx.llm.update(|s| set(s, event_target_value(&ev))) /></label> }
    };
    view! {
        <details open><summary>"Ask (LLM filter)"</summary>
            <textarea data-testid="llm-input" placeholder="e.g. all behaviors that depend on a decision"
                prop:value=move || ctx.llm_input.get() on:input=move |ev| ctx.llm_input.set(event_target_value(&ev))></textarea>
            <button data-testid="llm-run" on:click=run prop:disabled=move || ctx.llm_busy.get()>"Ask"</button>
            <div class="err" data-testid="llm-error">{move || ctx.llm_error.get()}</div>
            <details><summary>"LLM settings"</summary>
                {field("llm-endpoint", "Endpoint", |s| s.endpoint.clone(), |s, v| s.endpoint = v, false)}
                {field("llm-key", "API key", |s| s.key.clone(), |s, v| s.key = v, true)}
                {field("llm-model", "Model", |s| s.model.clone(), |s, v| s.model = v, false)}
            </details>
        </details>
    }
}

/// First `{...}` block of an LLM reply (tolerates code fences and prose).
fn extract_json(t: &str) -> String {
    match (t.find('{'), t.rfind('}')) {
        (Some(a), Some(b)) if b > a => t[a..=b].to_string(),
        _ => t.trim().to_string(),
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
        let text = serde_json::to_string(&filter).unwrap_or_default();
        ctx.filter_text.set(text.clone());
        ctx.apply_filter(&text);
    };
    let ids = move || {
        ctx.node_ids
            .get()
            .into_iter()
            .map(|id| view! { <option value=id.clone()>{id.clone()}</option> })
            .collect_view()
    };
    view! {
        <details open><summary>"Paths between nodes"</summary>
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
        </details>
    }
}

#[component]
pub fn SelectionPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! { <details open><summary>"Selection"</summary>
    <div data-testid="selected-node">{move || ctx.selected.get()}</div>
    <pre data-testid="selected-json">{move || ctx.selected_json.get()}</pre></details> }
}
