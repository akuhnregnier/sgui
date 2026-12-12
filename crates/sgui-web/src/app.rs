//! App chrome: header, variant arrows, graph select, theme, persistence, graph loading.
use crate::{
    api::{self, Settings},
    ctx::{Ctx, GraphEntry},
    render::install_debug_hook,
    variants,
};
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::{prelude::*, JsCast};

const EMBEDDED: [(&str, &str, &str); 2] = [
    (
        "fixture-spec",
        "Fixture (specgraph)",
        include_str!("../fixtures/fixture-spec.json"),
    ),
    (
        "fixture-generic",
        "Fixture (generic)",
        include_str!("../fixtures/fixture-generic.json"),
    ),
];

/// Accepts `[..]` or `{"graphs":[..]}`; entries are strings or objects with id/name/title and file/path/url.
fn parse_manifest(text: &str) -> Option<Vec<GraphEntry>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let arr = v.as_array().or_else(|| v.get("graphs").and_then(Value::as_array))?;
    let get = |e: &Value, keys: &[&str]| {
        keys.iter()
            .find_map(|k| e.get(*k).and_then(Value::as_str))
            .map(str::to_owned)
    };
    let list: Vec<GraphEntry> = arr
        .iter()
        .filter_map(|e| {
            let file = e
                .as_str()
                .map(str::to_owned)
                .or_else(|| get(e, &["file", "path", "url", "bundle"]))?;
            let base = file.rsplit('/').next().unwrap_or(&file).to_string();
            let id = get(e, &["id", "slug"]).unwrap_or_else(|| base.trim_end_matches(".json").to_string());
            let name = get(e, &["name", "title", "label"]).unwrap_or_else(|| id.clone());
            let url = if file.starts_with("http") {
                file
            } else {
                format!("/graphs/{base}")
            };
            Some(GraphEntry { id, name, url })
        })
        .collect();
    (!list.is_empty()).then_some(list)
}

async fn load_manifest() -> Vec<GraphEntry> {
    if let Ok(t) = api::fetch_text("/graphs/manifest.json").await {
        if let Some(l) = parse_manifest(&t) {
            return l;
        }
    }
    EMBEDDED
        .iter()
        .map(|(id, name, _)| GraphEntry {
            id: id.to_string(),
            name: name.to_string(),
            url: format!("embedded:{id}"),
        })
        .collect()
}

fn hash_variant(n: usize) -> Option<usize> {
    let h = web_sys::window()?.location().hash().ok()?;
    let reg = variants::registry();
    let h = h.trim_start_matches('#');
    reg.iter().position(|v| v.id == h).filter(|&i| i < n)
}

#[component]
pub fn App() -> impl IntoView {
    let settings = api::load_settings();
    let reg = variants::registry();
    let n = reg.len();
    let ctx = Ctx::new(settings);
    ctx.variant.update(|v| *v %= n);
    if let Some(i) = hash_variant(n) {
        ctx.variant.set(i);
    }
    provide_context(ctx);
    install_debug_hook(ctx);
    let ids: Vec<&'static str> = reg.iter().map(|v| v.id).collect();
    let names: Vec<&'static str> = reg.iter().map(|v| v.name).collect();

    // System colour scheme.
    if let Some(mq) = web_sys::window().and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten()) {
        ctx.system_dark.set(mq.matches());
        let cb = Closure::<dyn Fn(web_sys::MediaQueryListEvent)>::new(move |e: web_sys::MediaQueryListEvent| {
            ctx.system_dark.set(e.matches())
        });
        let _ = mq.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }
    Effect::new(move |_| {
        let dark = ctx.dark();
        if let Some(el) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        {
            let _ = el.set_attribute("data-theme", if dark { "dark" } else { "light" });
            let _ = el.set_attribute("data-theme-pref", &ctx.theme_pref.get());
        }
        ctx.sim.update_value(|s| {
            s.dark = dark;
            s.dirty = true;
        });
    });

    // Variant <-> URL hash.
    let hash_ids = ids.clone();
    Effect::new(move |_| {
        let v = ctx.variant.get();
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_hash(hash_ids[v]);
        }
    });
    if let Some(w) = web_sys::window() {
        let cb = Closure::<dyn Fn()>::new(move || {
            if let Some(i) = hash_variant(n) {
                if i != ctx.variant.get_untracked() {
                    ctx.variant.set(i);
                }
            }
        });
        let _ = w.add_event_listener_with_callback("hashchange", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // Persist.
    Effect::new(move |_| {
        api::save_settings(&Settings {
            llm: ctx.llm.get(),
            theme: ctx.theme_pref.get(),
            variant: Some(ctx.variant.get()),
            graph: ctx.graph_id.get(),
            params: Some(ctx.params.get()),
        });
    });

    // Params -> layout.
    Effect::new(move |_| {
        let p = ctx.params.get();
        ctx.sim.update_value(|s| {
            s.layout.params = p;
            s.layout.reheat();
            s.dirty = true;
        });
    });

    // Manifest, then graph on selection.
    leptos::task::spawn_local(async move {
        let list = load_manifest().await;
        let cur = ctx.graph_id.get_untracked();
        if !list.iter().any(|g| g.id == cur) {
            ctx.graph_id.set(list[0].id.clone());
        }
        ctx.graphs.set(list);
    });
    Effect::new(move |_| {
        let id = ctx.graph_id.get();
        let Some(entry) = ctx.graphs.get().into_iter().find(|g| g.id == id) else {
            return;
        };
        ctx.ready.set(false);
        leptos::task::spawn_local(async move {
            let text = match entry.url.strip_prefix("embedded:") {
                Some(k) => EMBEDDED
                    .iter()
                    .find(|e| e.0 == k)
                    .map(|e| e.2.to_string())
                    .ok_or("unknown embedded graph".to_string()),
                None => api::fetch_text(&entry.url).await,
            };
            if let Err(e) = text.and_then(|t| ctx.set_graph(&t)) {
                ctx.filter_error.set(format!("graph load failed: {e}"));
            }
        });
    });

    let step = move |d: isize| {
        ctx.variant
            .update(|v| *v = (*v as isize + d).rem_euclid(n as isize) as usize)
    };
    view! {
        <div class="app" data-testid="app" data-variant=move || ids[ctx.variant.get()] data-graph=move || ctx.graph_id.get()>
            <button class="arrow prev" data-testid="variant-prev" aria-label="previous variant" on:click=move |_| step(-1)>"\u{25C0}"</button>
            <button class="arrow next" data-testid="variant-next" aria-label="next variant" on:click=move |_| step(1)>"\u{25B6}"</button>
            <div class="header">
                <strong>"sgui"</strong>
                <span data-testid="variant-name" data-variant=move || ids_name(ctx.variant.get())>{move || names[ctx.variant.get()]}</span>
                <select data-testid="graph-select" prop:value=move || ctx.graph_id.get()
                    on:change=move |ev| ctx.graph_id.set(event_target_value(&ev))>
                    {move || ctx.graphs.get().into_iter().map(|g| view! {
                        <option value=g.id.clone() selected=move || g.id == ctx.graph_id.get()>{g.name.clone()}</option>
                    }).collect_view()}
                </select>
                <span class="grow"></span>
                <span class="pill" data-testid="node-count" data-ready=move || ctx.ready.get().to_string()
                    data-total=move || ctx.total.get() data-visible=move || ctx.visible.get()>
                    {move || format!("{} / {} nodes", ctx.visible.get(), ctx.total.get())}</span>
                <button data-testid="theme-toggle" on:click=move |_| {
                    let dark = ctx.dark();
                    ctx.theme_pref.set(if dark { "light" } else { "dark" }.into());
                }>{move || if ctx.dark() { "Dark" } else { "Light" }}</button>
                <button data-testid="theme-auto" on:click=move |_| ctx.theme_pref.set("auto".into())>"Auto"</button>
            </div>
            {move || (variants::registry()[ctx.variant.get()].view)()}
        </div>
    }
}

fn ids_name(i: usize) -> &'static str {
    variants::registry()[i].id
}
