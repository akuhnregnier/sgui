//! Demo chrome: variant arrows + URL hash, example-graph picker, shared status/theme controls.
use crate::variants;
use leptos::prelude::*;
use serde_json::Value;
use sgui_web::{
    api,
    chrome::{init, StatusControls},
};
use wasm_bindgen::{prelude::*, JsCast};

const DEMO_KEY: &str = "sgui-demo"; // localStorage: {"variant": "v03", "graph": "02-auth"}

#[derive(Clone)]
struct GraphEntry {
    id: String,
    name: String,
    url: String,
    notes: String,
}

fn demo_get(field: &str) -> Option<String> {
    let t = web_sys::window()?.local_storage().ok()??.get_item(DEMO_KEY).ok()??;
    serde_json::from_str::<Value>(&t)
        .ok()?
        .get(field)?
        .as_str()
        .map(str::to_owned)
}

fn demo_save(variant: &str, graph: &str) {
    if let Some(st) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = st.set_item(
            DEMO_KEY,
            &serde_json::json!({"variant": variant, "graph": graph}).to_string(),
        );
    }
}

/// Accepts `[..]` or `{"graphs":[..]}`; entries are strings or objects with id/title|name and file.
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
                .or_else(|| get(e, &["file", "path", "url"]))?;
            let base = file.rsplit('/').next().unwrap_or(&file).to_string();
            let id = get(e, &["id"]).unwrap_or_else(|| base.trim_end_matches(".json").to_string());
            let name = get(e, &["title", "name"]).unwrap_or_else(|| id.clone());
            Some(GraphEntry {
                id,
                name,
                url: format!("/example-graphs/{base}"),
                notes: get(e, &["notes"]).unwrap_or_default(),
            })
        })
        .collect();
    (!list.is_empty()).then_some(list)
}

fn hash_variant() -> Option<usize> {
    let h = web_sys::window()?.location().hash().ok()?;
    variants::registry()
        .iter()
        .position(|v| v.id == h.trim_start_matches('#'))
}

#[component]
pub fn App() -> impl IntoView {
    let ctx = init();
    let reg = variants::registry();
    let n = reg.len();
    let ids: Vec<&'static str> = reg.iter().map(|v| v.id).collect();
    let names: Vec<&'static str> = reg.iter().map(|v| v.name).collect();
    let stored_variant = demo_get("variant").and_then(|v| ids.iter().position(|i| *i == v));
    let variant = RwSignal::new(hash_variant().or(stored_variant).unwrap_or(0));
    let graph_id = RwSignal::new(demo_get("graph").unwrap_or_default());
    let graphs = RwSignal::new(Vec::<GraphEntry>::new());
    let load_error = RwSignal::new(String::new());

    // Variant <-> URL hash, and persistence.
    let hash_ids = ids.clone();
    Effect::new(move |_| {
        let v = variant.get();
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_hash(hash_ids[v]);
        }
        demo_save(hash_ids[v], &graph_id.get());
    });
    if let Some(w) = web_sys::window() {
        let cb = Closure::<dyn Fn()>::new(move || {
            if let Some(i) = hash_variant() {
                if i != variant.get_untracked() {
                    variant.set(i);
                }
            }
        });
        let _ = w.add_event_listener_with_callback("hashchange", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // Manifest, then the selected graph.
    leptos::task::spawn_local(async move {
        let list = api::fetch_text("/example-graphs/manifest.json")
            .await
            .ok()
            .and_then(|t| parse_manifest(&t));
        let Some(list) = list else {
            load_error.set("example-graphs/manifest.json missing (run `just stage`)".into());
            return;
        };
        if !list.iter().any(|g| g.id == graph_id.get_untracked()) {
            graph_id.set(list[0].id.clone());
        }
        graphs.set(list);
    });
    Effect::new(move |_| {
        let id = graph_id.get();
        let Some(entry) = graphs.get().into_iter().find(|g| g.id == id) else {
            return;
        };
        ctx.ready.set(false);
        leptos::task::spawn_local(async move {
            if let Err(e) = api::fetch_text(&entry.url).await.and_then(|t| ctx.set_graph(&t)) {
                load_error.set(format!("graph load failed: {e}"));
            }
        });
    });

    let graph_notes = move || {
        let id = graph_id.get();
        graphs
            .get()
            .into_iter()
            .find(|g| g.id == id)
            .map(|g| g.notes)
            .unwrap_or_default()
    };
    let step = move |d: isize| variant.update(|v| *v = (*v as isize + d).rem_euclid(n as isize) as usize);
    view! {
        <div class="app" data-testid="app" data-variant=move || ids[variant.get()] data-graph=move || graph_id.get()>
            <button class="arrow prev" data-testid="variant-prev" aria-label="previous variant" on:click=move |_| step(-1)>"\u{25C0}"</button>
            <button class="arrow next" data-testid="variant-next" aria-label="next variant" on:click=move |_| step(1)>"\u{25B6}"</button>
            <div class="header">
                <strong>"sgui"</strong>
                <span data-testid="variant-name" data-variant=move || variants::registry()[variant.get()].id>{move || names[variant.get()]}</span>
                <select data-testid="graph-select" prop:value=move || graph_id.get()
                    on:change=move |ev| graph_id.set(event_target_value(&ev))>
                    {move || graphs.get().into_iter().map(|g| view! {
                        <option value=g.id.clone() title=g.notes.clone() selected=move || g.id == graph_id.get()>{g.name.clone()}</option>
                    }).collect_view()}
                </select>
                <span class="notes" style="max-width:32ch;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:var(--muted);font-size:12px" data-testid="graph-notes" title=graph_notes>{graph_notes}</span>
                <span class="err">{move || load_error.get()}</span>
                <span class="grow"></span>
                <StatusControls/>
            </div>
            {move || (variants::registry()[variant.get()].view)()}
        </div>
    }
}
