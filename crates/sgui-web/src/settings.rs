//! One fuzzy-filterable list over every setting, with effective value, origin and save actions.
//! Params and theme edit the live signals; everything else lives in `ctx.settings`.
use crate::{api, ctx::Ctx, ui::Panel};
use leptos::prelude::*;
use nucleo_matcher::{
    pattern::{CaseMatching, Normalization, Pattern},
    Config, Matcher,
};
use serde_json::{json, Value};

/// Fetch the effective config and apply theme/params. Without a backend the list stays empty.
pub const DEFAULT_MAX_NODES: usize = 1000;

/// `view.max_nodes` follows the settings list; a change re-trims the loaded graph live (0 = no limit).
fn follow_limit(ctx: Ctx) {
    Effect::new(move |_| {
        let l = ctx.settings.with(|l| {
            l.iter().find(|s| s.key == "view.max_nodes").map(|s| {
                s.value
                    .as_f64()
                    .filter(|n| n.is_finite())
                    .map_or(DEFAULT_MAX_NODES, |n| n.max(0.0) as usize)
            })
        });
        if l.is_some() && l != ctx.limit.get_untracked() {
            ctx.limit.set(l);
            ctx.apply_limit();
        }
    });
}

pub fn load(ctx: Ctx) {
    follow_limit(ctx);
    leptos::task::spawn_local(async move {
        match api::get_config().await {
            Err(e) => {
                ctx.settings_status.set(format!("config backend unavailable: {e}"));
                ctx.limit.set(Some(DEFAULT_MAX_NODES));
                ctx.apply_limit();
            }
            Ok(list) => {
                if let Some(t) = list.iter().find(|s| s.key == "theme").and_then(|s| s.value.as_str()) {
                    ctx.theme_pref.set(t.to_owned());
                }
                let mut p = serde_json::to_value(ctx.params.get_untracked()).unwrap_or_default();
                for s in &list {
                    if let (Some(f), Some(o)) = (s.key.strip_prefix("params."), p.as_object_mut()) {
                        o.insert(f.to_owned(), s.value.clone());
                    }
                }
                if let Ok(p) = serde_json::from_value(p) {
                    ctx.params.set(p);
                }
                // A backend that does not know `view.max_nodes` (version skew) must not leave the viewer blank.
                let missing = !list.iter().any(|s| s.key == "view.max_nodes");
                ctx.settings.set(list);
                if missing {
                    ctx.limit.set(Some(DEFAULT_MAX_NODES));
                    ctx.apply_limit();
                }
            }
        }
    });
}

fn get(ctx: Ctx, key: &str) -> Value {
    if key == "theme" {
        return json!(ctx.theme_pref.get());
    }
    if let Some(f) = key.strip_prefix("params.") {
        return serde_json::to_value(ctx.params.get())
            .ok()
            .and_then(|v| v.get(f).cloned())
            .unwrap_or_default();
    }
    ctx.settings.with(|l| {
        l.iter()
            .find(|s| s.key == key)
            .map(|s| s.value.clone())
            .unwrap_or_default()
    })
}

fn set(ctx: Ctx, key: &str, v: Value) {
    if key == "theme" {
        ctx.theme_pref.set(v.as_str().unwrap_or("auto").to_owned());
    } else if let Some(f) = key.strip_prefix("params.") {
        ctx.params.update(|p| {
            if let Ok(Value::Object(mut m)) = serde_json::to_value(&*p) {
                m.insert(f.to_owned(), v);
                if let Ok(np) = serde_json::from_value(Value::Object(m)) {
                    *p = np;
                }
            }
        });
    } else {
        ctx.settings
            .update(|l| l.iter_mut().filter(|s| s.key == key).for_each(|s| s.value = v.clone()));
    }
}

fn save(ctx: Ctx, key: String, scope: &'static str) {
    let value = get(ctx, &key);
    ctx.settings_status.set(String::new());
    leptos::task::spawn_local(async move {
        match api::put_config(scope, json!({ key.clone(): value })).await {
            Err(e) => ctx.settings_status.set(format!("error: {e}")),
            Ok(list) => {
                if let Some(new) = list.into_iter().find(|s| s.key == key) {
                    let live = key == "theme" || key.starts_with("params.");
                    ctx.settings.update(|l| {
                        for s in l.iter_mut().filter(|s| s.key == key) {
                            s.origin = new.origin.clone();
                            if !live {
                                s.value = new.value.clone(); // secrets come back masked
                            }
                        }
                    });
                    ctx.settings_status.set(format!("saved {key} ({scope})"));
                }
            }
        }
    });
}

/// Keys matching `query` (all, in order, when empty), best match first.
fn filter(keys: &[String], query: &str) -> Vec<String> {
    let hay: Vec<String> = keys.iter().map(|k| k.replace(['.', '_'], " ")).collect();
    let mut m = Matcher::new(Config::DEFAULT);
    Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart)
        .match_list(hay.iter().map(String::as_str), &mut m)
        .into_iter()
        .filter_map(|(h, _)| hay.iter().position(|x| x == h).map(|i| keys[i].clone()))
        .collect()
}

#[component]
fn Row(key: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let (k_val, k_origin) = (key.clone(), key.clone());
    let origin = move || {
        ctx.settings.with(|l| {
            l.iter()
                .find(|s| s.key == k_origin)
                .map(|s| s.origin.clone())
                .unwrap_or_default()
        })
    };
    let origin2 = origin.clone();
    let secret = key.ends_with(".api_key") || key.ends_with(".key");
    let k = StoredValue::new(key.clone());
    let input = match get(ctx, &key) {
        Value::Bool(_) => view! { <input type="checkbox" data-testid=format!("setting-input-{key}")
            prop:checked=move || get(ctx, &k.get_value()).as_bool().unwrap_or(false)
            on:change=move |ev| set(ctx, &k.get_value(), json!(event_target_checked(&ev))) /> }
        .into_any(),
        Value::Number(_) => {
            let commit = move |ev: leptos::ev::Event| {
                if let Ok(n) = event_target_value(&ev).parse::<f64>() {
                    set(ctx, &k.get_value(), if n.fract() == 0.0 && n.abs() < 1e15 { json!(n as i64) } else { json!(n) })
                }
            };
            // `view.max_nodes` rebuilds the whole graph: commit on Enter/blur (`change`), not on every keystroke.
            if key == "view.max_nodes" {
                view! { <input type="number" step="any" data-testid=format!("setting-input-{key}")
                    prop:value=move || get(ctx, &k.get_value()).as_f64().unwrap_or(0.0)
                    on:change=commit /> }
                .into_any()
            } else {
                view! { <input type="number" step="any" data-testid=format!("setting-input-{key}")
                    prop:value=move || get(ctx, &k.get_value()).as_f64().unwrap_or(0.0)
                    on:input=commit /> }
                .into_any()
            }
        }
        _ if key == "theme" => view! { <select data-testid=format!("setting-input-{key}")
            prop:value=move || get(ctx, &k.get_value()).as_str().unwrap_or("auto").to_owned()
            on:change=move |ev| set(ctx, &k.get_value(), json!(event_target_value(&ev)))>
            <option value="auto">"auto"</option><option value="light">"light"</option><option value="dark">"dark"</option></select> }
        .into_any(),
        _ => view! { <input type=if secret { "password" } else { "text" } data-testid=format!("setting-input-{key}")
            prop:value=move || get(ctx, &k.get_value()).as_str().unwrap_or_default().to_owned()
            on:input=move |ev| set(ctx, &k.get_value(), json!(event_target_value(&ev))) /> }
        .into_any(),
    };
    view! {
        <div class="setting" data-testid=format!("setting-{key}") data-origin=origin>
            <div class="setting-head"><span>{k_val}</span><span class="pill" data-testid=format!("setting-origin-{key}")>{origin2}</span></div>
            {input}
            <div class="setting-actions">
                <button data-testid=format!("setting-default-{key}") title="write to the global config (all projects)"
                    on:click=move |_| save(ctx, k.get_value(), "global")>"Set as default"</button>
                <button data-testid=format!("setting-project-{key}") title="write to this project's config"
                    on:click=move |_| save(ctx, k.get_value(), "project")>"Save for project"</button>
            </div>
        </div>
    }
}

#[component]
pub fn SettingsPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let query = ctx.settings_query;
    // Rows are created once per key (keys are fixed after load); only their visibility follows the filter.
    let keys = Memo::new(move |_| {
        ctx.settings
            .with(|l| l.iter().map(|s| s.key.clone()).collect::<Vec<_>>())
    });
    let shown = Memo::new(move |_| filter(&keys.get(), &query.get()));
    view! {
        <Panel id="settings" title="Settings" open=false>
            <input type="text" data-testid="settings-filter" placeholder="Filter settings (fuzzy)"
                prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
            <div class="pill" data-testid="settings-count">{move || shown.get().len()}</div>
            <div class="err" data-testid="settings-status">{move || ctx.settings_status.get()}</div>
            <div class="settings-list" data-testid="settings">
                <For each=move || shown.get() key=|k| k.clone() children=|k| view! { <Row key=k/> } />
            </div>
        </Panel>
    }
}
