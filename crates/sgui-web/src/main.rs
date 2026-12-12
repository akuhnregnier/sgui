//! Runtime viewer: loads one graph from `?graph=<url>` or a file picker. No variants, no sample data.
use leptos::prelude::*;
use sgui_web::{
    api,
    chrome::{init, StatusControls},
    ctx::Ctx,
    ctx::Style,
    shell::default_shell,
};
use wasm_bindgen::JsCast;

#[component]
fn Viewer() -> impl IntoView {
    let ctx: Ctx = init();
    let error = RwSignal::new(String::new());
    let load = move |text: Result<String, String>| {
        if let Err(e) = text.and_then(|t| ctx.set_graph(&t)) {
            error.set(e);
        }
    };
    let url = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|q| {
            q.trim_start_matches('?')
                .split('&')
                .find_map(|kv| kv.strip_prefix("graph=").map(str::to_owned))
        });
    if let Some(u) = url {
        leptos::task::spawn_local(async move { load(api::fetch_text(&u).await) });
    } else {
        // Served by `sgui serve <specgraph>`: auto-load it; the file picker stays as the fallback.
        leptos::task::spawn_local(async move {
            match api::get_graph().await {
                Ok(Some(t)) => load(Ok(t)),
                Ok(None) => {}
                Err(e) => error.set(e),
            }
        });
    }
    let on_file = move |ev: web_sys::Event| {
        let input = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok());
        let Some(file) = input.and_then(|i| i.files()).and_then(|f| f.get(0)) else {
            return;
        };
        leptos::task::spawn_local(async move {
            load(
                wasm_bindgen_futures::JsFuture::from(file.text())
                    .await
                    .map(|v| v.as_string().unwrap_or_default())
                    .map_err(|_| "cannot read file".into()),
            )
        });
    };
    view! {
        <div class="app">
            <div class="header">
                <strong>"sgui"</strong>
                <label>"Open graph "<input type="file" accept=".json" data-testid="graph-file" on:change=on_file/></label>
                <span class="err">{move || error.get()}</span>
                <span class="grow"></span>
                <StatusControls/>
            </div>
            {default_shell(Style::default())}
        </div>
    }
}

fn main() {
    leptos::mount::mount_to_body(Viewer);
}
