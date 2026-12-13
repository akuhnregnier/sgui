//! Small UI kit: remembered UI state (localStorage `sgui-ui`, view state only; settings live on the server)
//! and the one collapsible [`Panel`] used by every sidebar section, legend and bar.
use leptos::prelude::*;
use serde_json::{json, Value};
use wasm_bindgen::JsCast;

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

/// Forget every remembered layout item (panel/sidebar/bottom states and sizes); other view state stays.
fn clear_layout() {
    let mut all = read();
    if let Some(o) = all.as_object_mut() {
        o.retain(|k, _| {
            !(k.starts_with("panel.") || k.starts_with("sidebar.") || k.starts_with("size.") || k == "bottom")
        });
    }
    if let Some(s) = storage() {
        let _ = s.set_item(KEY, &all.to_string());
    }
}

/// Layout reset epoch: bump it (see [`reset_layout`]) and every layout component returns to its default.
#[derive(Clone, Copy)]
pub struct LayoutEpoch(pub RwSignal<u32>);

pub fn reset_layout() {
    clear_layout();
    if let Some(e) = use_context::<LayoutEpoch>() {
        e.0.update(|n| *n += 1);
    }
}

/// Fullscreen flag (context): while on, every sidebar and the bottom bar render collapsed WITHOUT touching their own
/// remembered collapsed state, so leaving fullscreen restores exactly the ones that were open.
#[derive(Clone, Copy)]
pub struct Fullscreen(pub RwSignal<bool>);

/// A click in fullscreen leaves it instead of acting; returns whether it did.
pub fn leave_fullscreen() -> bool {
    match use_context::<Fullscreen>().filter(|f| f.0.get_untracked()) {
        Some(f) => {
            f.0.set(false);
            true
        }
        None => false,
    }
}

pub fn fullscreen() -> Signal<bool> {
    let f = use_context::<Fullscreen>().map(|f| f.0);
    Signal::derive(move || f.is_some_and(|f| f.get()))
}

/// Run `f` whenever the layout is reset (not on creation).
pub fn on_reset(f: impl Fn() + 'static) {
    if let Some(e) = use_context::<LayoutEpoch>() {
        Effect::new(move |prev: Option<()>| {
            e.0.track();
            if prev.is_some() {
                f();
            }
        });
    }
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
    on_reset(move || state.set(open));
    view! {
        <section class=format!("panel {class}") data-testid=format!("panel-{id}") data-open=move || state.get().to_string()>
            <button class="panel-head" data-testid=format!("panel-toggle-{id}") aria-expanded=move || state.get().to_string() on:click=toggle>
                <span class="chev">{move || if state.get() { "\u{25BE}" } else { "\u{25B8}" }}</span>{title}
            </button>
            <div class="panel-body" hidden=move || !state.get()>{children()}</div>
        </section>
    }
}

/// A pointer/keyboard separator that resizes its parent element along one axis. `size` is the parent's width
/// (`vertical`: a column edge, cursor col-resize) or height in px; `grow` is +1 when a positive pointer delta
/// (right/down) enlarges it, -1 otherwise. Drag with pointer capture, arrow keys when focused (Shift = big steps),
/// double-click resets to `default`. The size is remembered under `size.<id>`. Test id `splitter-<id>`.
#[component]
pub fn Splitter(
    id: &'static str,
    vertical: bool,
    grow: f64,
    size: RwSignal<f64>,
    default: f64,
    min: f64,
    max: Signal<f64>,
    /// Called when a drag/key starts (e.g. leave a collapsed or maximised state).
    #[prop(optional, into)]
    on_start: Option<Callback<()>>,
) -> impl IntoView {
    let key = StoredValue::new(format!("size.{id}"));
    let start = StoredValue::new(None::<(f64, f64)>);
    let clamp = move |v: f64| v.clamp(min, max.get_untracked().max(min));
    let measure = move |ev: &web_sys::Event| -> f64 {
        ev.current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .and_then(|e| e.parent_element())
            .map(|p| {
                let r = p.get_bounding_client_rect();
                if vertical {
                    r.width()
                } else {
                    r.height()
                }
            })
            .unwrap_or(default)
    };
    let pos = move |ev: &web_sys::PointerEvent| {
        if vertical {
            ev.client_x() as f64
        } else {
            ev.client_y() as f64
        }
    };
    let on_down = move |ev: web_sys::PointerEvent| {
        if ev.button() != 0 {
            return;
        }
        ev.prevent_default();
        let cur = measure(&ev);
        if let Some(t) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let _ = t.set_pointer_capture(ev.pointer_id());
        }
        if let Some(cb) = on_start {
            cb.run(());
        }
        start.set_value(Some((pos(&ev), cur)));
    };
    let on_move = move |ev: web_sys::PointerEvent| {
        if let Some((p0, s0)) = start.get_value() {
            size.set(clamp(s0 + grow * (pos(&ev) - p0)));
        }
    };
    let on_up = move |ev: web_sys::PointerEvent| {
        if start.get_value().is_some() {
            start.set_value(None);
            if let Some(t) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                let _ = t.release_pointer_capture(ev.pointer_id());
            }
            set(&key.get_value(), json!(size.get_untracked()));
        }
    };
    // Resize to `v` (leaving any collapsed/maximised state first) and remember it.
    let commit = move |v: f64| {
        if let Some(cb) = on_start {
            cb.run(());
        }
        size.set(v);
        set(&key.get_value(), json!(size.get_untracked()));
    };
    let on_key = move |ev: web_sys::KeyboardEvent| {
        let step = if ev.shift_key() { 64.0 } else { 16.0 };
        let dir = match (vertical, ev.key().as_str()) {
            (true, "ArrowRight") | (false, "ArrowDown") => 1.0,
            (true, "ArrowLeft") | (false, "ArrowUp") => -1.0,
            _ => return,
        };
        ev.prevent_default();
        commit(clamp(measure(&ev) + grow * dir * step));
    };
    let on_dbl = move |_| commit(default);
    view! {
        <div class=if vertical { "splitter v" } else { "splitter h" } data-testid=format!("splitter-{id}") role="separator"
            tabindex="0" aria-orientation=if vertical { "vertical" } else { "horizontal" }
            aria-valuenow=move || size.get().round().to_string() aria-valuemin=min.to_string()
            title="Drag to resize (arrow keys when focused, double-click resets)"
            on:pointerdown=on_down on:pointermove=on_move on:pointerup=on_up on:pointercancel=on_up
            on:keydown=on_key on:dblclick=on_dbl></div>
    }
}

/// Remembered size (px) for `size.<id>`, else `default`; resets with the layout.
pub fn remembered_size(id: &str, default: f64) -> RwSignal<f64> {
    let key = format!("size.{id}");
    let sig = RwSignal::new(get(&key).and_then(|v| v.as_f64()).unwrap_or(default));
    on_reset(move || sig.set(default));
    sig
}

/// Viewport-relative upper bound for a splitter (`frac` of the window width or height).
pub fn viewport_max(vertical: bool, frac: f64, cap: f64) -> Signal<f64> {
    Signal::derive(move || {
        let w = web_sys::window();
        let v = w
            .and_then(|w| if vertical { w.inner_width() } else { w.inner_height() }.ok())
            .and_then(|v| v.as_f64())
            .unwrap_or(1200.0);
        (v * frac).min(cap)
    })
}

/// Cmd on macOS, Ctrl elsewhere (for hint texts).
pub fn mod_key() -> &'static str {
    let mac = web_sys::window()
        .map(|w| w.navigator())
        .and_then(|n| n.platform().ok())
        .is_some_and(|p| p.to_ascii_lowercase().contains("mac"));
    if mac {
        "Cmd"
    } else {
        "Ctrl"
    }
}

/// The one text box used by the Ask and Filter panels: full width of its container, not user-resizable, `rows`
/// tall when empty, grows with its content (pure CSS: a hidden replica of the text sizes the grid cell, so it also
/// re-wraps when the sidebar width changes) up to `max_rows`, then scrolls. Test id goes on the `<textarea>`.
#[component]
pub fn AutoTextarea(
    testid: &'static str,
    #[prop(into)] placeholder: String,
    value: Signal<String>,
    on_input: Callback<String>,
    #[prop(optional, into)] on_keydown: Option<Callback<web_sys::KeyboardEvent>>,
    #[prop(default = 3)] rows: u32,
    #[prop(default = 10)] max_rows: u32,
) -> impl IntoView {
    view! {
        <div class="autota" style=format!("--rows:{rows};--max-rows:{max_rows}") data-replica=move || format!("{} ", value.get())>
            <textarea data-testid=testid rows=rows placeholder=placeholder spellcheck="false"
                prop:value=move || value.get()
                on:input=move |ev| on_input.run(event_target_value(&ev))
                on:keydown=move |ev| if let Some(cb) = on_keydown { cb.run(ev) }></textarea>
        </div>
    }
}

/// A whole sidebar that collapses to a thin rail and is resizable by its inner edge. Test ids: `sidebar-<id>`
/// (`data-collapsed`), `sidebar-toggle-<id>`, `splitter-<id>`.
#[component]
pub fn Sidebar(id: &'static str, right: bool, children: Children) -> impl IntoView {
    let key = format!("sidebar.{id}");
    let own = RwSignal::new(get_bool(&key).unwrap_or(false));
    on_reset(move || own.set(false));
    let fs = fullscreen();
    let collapsed = Signal::derive(move || own.get() || fs.get());
    let default = if right { 340.0 } else { 290.0 };
    let width = remembered_size(id, default);
    let toggle = move |_| {
        // A click in fullscreen leaves it (everything that was open comes back) instead of flipping state.
        if leave_fullscreen() {
            return;
        }
        own.update(|o| *o = !*o);
        set(&key, json!(own.get_untracked()));
    };
    let arrow = move || {
        if collapsed.get() == right {
            "\u{25C0}"
        } else {
            "\u{25B6}"
        }
    };
    view! {
        <aside class=format!("side {}", if right { "right" } else { "left" }) data-testid=format!("sidebar-{id}")
            data-collapsed=move || collapsed.get().to_string() style=move || format!("--w:{}px", width.get())>
            <button class="side-toggle" data-testid=format!("sidebar-toggle-{id}") title="Collapse / expand" on:click=toggle>{arrow}</button>
            <div class="side-body" hidden=move || collapsed.get()>{children()}</div>
            <Show when=move || !collapsed.get()>
                <Splitter id=id vertical=true grow=if right { -1.0 } else { 1.0 } size=width default=default min=200.0
                    max=viewport_max(true, 0.45, 640.0)/>
            </Show>
        </aside>
    }
}

/// A modal overlay (the `?` keymap and the glossary): `data-testid=<id>`, closes with its `<id>-close` button, a
/// click on the backdrop, or `Esc` (handled by the hotkeys, which close every overlay first).
#[component]
pub fn Overlay(id: &'static str, title: &'static str, open: RwSignal<bool>, children: Children) -> impl IntoView {
    view! {
        <div class="modal-back" data-testid=id hidden=move || !open.get() on:mousedown=move |_| open.set(false)>
            <div class="modal overlay" role="dialog" aria-label=title on:mousedown=|ev| ev.stop_propagation()>
                <div class="overlay-head"><strong>{title}</strong>
                    <button class="icon" data-testid=format!("{id}-close") title="Close (Esc)" on:click=move |_| open.set(false)>"\u{2715}"</button></div>
                <div class="overlay-body">{children()}</div>
            </div>
        </div>
    }
}
