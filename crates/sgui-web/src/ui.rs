//! Small UI kit: remembered UI state (localStorage `sgui-ui`, view state only; settings live on the server)
//! and the one collapsible [`Panel`] used by every sidebar section, legend and bar.
use leptos::prelude::*;
use serde_json::{json, Value};

const KEY: &str = "sgui-ui";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn read() -> Value {
    storage()
        .and_then(|s| s.get_item(KEY).ok().flatten())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}))
}

pub fn get(key: &str) -> Option<Value> {
    read().get(key).cloned()
}

pub fn get_str(key: &str) -> Option<String> {
    get(key).and_then(|v| v.as_str().map(str::to_owned))
}

pub fn get_bool(key: &str) -> Option<bool> {
    get(key).and_then(|v| v.as_bool())
}

pub fn set(key: &str, v: Value) {
    let mut all = read();
    if let Some(o) = all.as_object_mut() {
        o.insert(key.to_owned(), v);
    }
    if let Some(s) = storage() {
        let _ = s.set_item(KEY, &all.to_string());
    }
}

/// A collapsible section; open/closed is remembered per `id`. Content stays mounted while collapsed.
/// Test ids: `panel-<id>` (`data-open`), `panel-toggle-<id>`.
#[component]
pub fn Panel(
    id: &'static str,
    title: &'static str,
    #[prop(default = true)] open: bool,
    #[prop(optional)] class: &'static str,
    children: Children,
) -> impl IntoView {
    let key = format!("panel.{id}");
    let state = RwSignal::new(get_bool(&key).unwrap_or(open));
    let toggle = move |_| {
        state.update(|o| *o = !*o);
        set(&key, json!(state.get_untracked()));
    };
    view! {
        <section class=format!("panel {class}") data-testid=format!("panel-{id}") data-open=move || state.get().to_string()>
            <button class="panel-head" data-testid=format!("panel-toggle-{id}") aria-expanded=move || state.get().to_string() on:click=toggle>
                <span class="chev">{move || if state.get() { "\u{25BE}" } else { "\u{25B8}" }}</span>{title}
            </button>
            <div class="panel-body" hidden=move || !state.get()>{children()}</div>
        </section>
    }
}

/// A whole sidebar that collapses to a thin rail. Test ids: `sidebar-<id>` (`data-collapsed`), `sidebar-toggle-<id>`.
#[component]
pub fn Sidebar(id: &'static str, right: bool, children: Children) -> impl IntoView {
    let key = format!("sidebar.{id}");
    let collapsed = RwSignal::new(get_bool(&key).unwrap_or(false));
    let toggle = move |_| {
        collapsed.update(|o| *o = !*o);
        set(&key, json!(collapsed.get_untracked()));
    };
    let arrow = move || {
        if collapsed.get() == right {
            "\u{25C0}"
        } else {
            "\u{25B6}"
        }
    };
    view! {
        <aside class=format!("side {}", if right { "right" } else { "left" }) data-testid=format!("sidebar-{id}") data-collapsed=move || collapsed.get().to_string()>
            <button class="side-toggle" data-testid=format!("sidebar-toggle-{id}") title="Collapse / expand" on:click=toggle>{arrow}</button>
            <div class="side-body" hidden=move || collapsed.get()>{children()}</div>
        </aside>
    }
}
