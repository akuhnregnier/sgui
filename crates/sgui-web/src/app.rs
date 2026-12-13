//! The app: header (search, mode toggle, bundling, theme), left sidebar (view/filter/tools), the canvas, the legend (a left-sidebar panel, never over the graph), the right details sidebar, the bottom ancestors/descendants bar, hotkeys. Both modes live here.
use crate::{
    bottom::BottomBar,
    chrome::StatusControls,
    ctx::{Ctx, Mode},
    details::Details,
    look::Glyph,
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel},
    render::GraphCanvas,
    search::{SearchButton, SearchModal},
    settings::SettingsPanel,
    ui::{self, Panel, Sidebar},
};
use leptos::prelude::*;
use wasm_bindgen::{prelude::*, JsCast};

/// True when the focused element takes text (so plain keys belong to it). Sliders, checkboxes, buttons, the canvas
/// and `body` are NOT text entry: hotkeys must work with focus on them.
fn is_text_entry(e: &web_sys::Element) -> bool {
    match e.tag_name().as_str() {
        "TEXTAREA" | "SELECT" => true,
        "INPUT" => !matches!(
            e.get_attribute("type")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "range" | "checkbox" | "radio" | "button" | "submit" | "reset" | "image" | "file" | "color"
        ),
        _ => e
            .get_attribute("contenteditable")
            .is_some_and(|v| !v.eq_ignore_ascii_case("false")),
    }
}

/// Click the element with `data-testid=id` when its `attr` equals `val` (used to un-collapse sidebar / panel).
fn click_if(doc: &web_sys::Document, id: &str, attr: &str, val: &str, toggle_id: &str) {
    let hit = doc
        .query_selector(&format!("[data-testid=\"{id}\"]"))
        .ok()
        .flatten()
        .is_some_and(|e| e.get_attribute(attr).as_deref() == Some(val));
    if hit {
        if let Ok(Some(b)) = doc.query_selector(&format!("[data-testid=\"{toggle_id}\"]")) {
            if let Some(b) = b.dyn_ref::<web_sys::HtmlElement>() {
                b.click();
            }
        }
    }
}

/// `Ctrl+J`: reveal the Ask panel (un-collapse its sidebar and the panel) and focus its input.
fn focus_ask() {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    click_if(&doc, "sidebar-left", "data-collapsed", "true", "sidebar-toggle-left");
    click_if(&doc, "panel-llm", "data-open", "false", "panel-toggle-llm");
    // The reveal is applied by the reactive runtime; focus once the textarea is no longer `hidden`.
    request_animation_frame(move || {
        if let Ok(Some(i)) = doc.query_selector("[data-testid=\"llm-input\"]") {
            if let Some(i) = i.dyn_ref::<web_sys::HtmlElement>() {
                let _ = i.focus();
            }
        }
    });
}

/// Hotkeys (window, capture phase): `Ctrl+J` focuses the Ask input from any focus state (Ctrl on every platform:
/// Cmd+J is the browser downloads shortcut), `Ctrl/Cmd+K` search, `1` / `2` pick the mode (also numpad), `Esc` closes search.
/// Plain digits are ignored only while typing in a text-entry element or with Ctrl/Cmd/Alt.
fn install_hotkeys(ctx: Ctx) {
    let Some(w) = web_sys::window() else { return };
    let cb = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
        let (key, code) = (ev.key(), ev.code());
        if ev.ctrl_key() && !ev.meta_key() && !ev.alt_key() && key.eq_ignore_ascii_case("j") {
            ev.prevent_default();
            ctx.search_open.set(false);
            focus_ask();
        } else if (ev.ctrl_key() || ev.meta_key()) && key.eq_ignore_ascii_case("k") {
            ev.prevent_default();
            ctx.search_open.update(|o| *o = !*o);
        } else if key == "Escape" {
            ctx.search_open.set(false);
        } else if !(ev.ctrl_key() || ev.meta_key() || ev.alt_key()) {
            let digit = match (key.as_str(), code.as_str()) {
                ("1", _) | (_, "Digit1" | "Numpad1") => 1,
                ("2", _) | (_, "Digit2" | "Numpad2") => 2,
                _ => return,
            };
            // Shift+digit gives "!" / "@": only accept it via `key`, not `code`, to keep it a plain press.
            if ev.shift_key() && !matches!(key.as_str(), "1" | "2") {
                return;
            }
            let editing = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|e| is_text_entry(&e));
            if !editing {
                ctx.set_mode(if digit == 1 { Mode::Inspector } else { Mode::Radial });
            }
        }
    });
    let _ = w.add_event_listener_with_callback_and_bool("keydown", cb.as_ref().unchecked_ref(), true);
    cb.forget();
}

/// Depth slider: leftmost = 1 hop, rightmost (`DEPTH_MAX`) = no limit, which is depth 0 in `Ctx::depth` / `data-depth`.
const DEPTH_MAX: usize = 11;

fn depth_from_slider(v: usize) -> usize {
    if v >= DEPTH_MAX {
        0
    } else {
        v.max(1)
    }
}

fn slider_value(depth: usize) -> usize {
    if depth == 0 {
        DEPTH_MAX
    } else {
        depth.min(DEPTH_MAX - 1)
    }
}

#[component]
fn ViewPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let none = move || ctx.selected.get().is_empty();
    view! {
        <Panel id="view" title="View">
            <label>"Depth filter: within N hops of the selection"
                <input type="range" min="1" max=DEPTH_MAX step="1" data-testid="depth-slider"
                    prop:disabled=none prop:value=move || slider_value(ctx.depth.get())
                    on:input=move |ev| ctx.set_depth(depth_from_slider(event_target_value(&ev).parse().unwrap_or(DEPTH_MAX))) /></label>
            <div class="muted" data-testid="depth-value" data-depth=move || ctx.depth.get()>
                {move || if none() { "select a node to enable".to_string() } else if ctx.depth.get() == 0 { "no limit (all nodes)".to_string() } else { format!("{} hop(s)", ctx.depth.get()) }}
            </div>
        </Panel>
    }
}

#[component]
fn Legend() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <Panel id="legend" title="Legend">
            <div class="legend">
                <ul data-testid="legend">
                    {move || ctx.looks.get().into_iter().map(|look| {
                        let (shape, count) = (look.shape, look.count);
                        let (name, name2, l2) = (look.name.clone(), look.name.clone(), look.clone());
                        view! { <li data-testid="legend-item" data-type=name2 data-shape=shape
                                data-color=move || look.color(ctx.dark())>
                            <Glyph shape=shape color=Signal::derive(move || l2.color(ctx.dark()))/>
                            <span>{name}</span><span class="muted">{count}</span></li> }
                    }).collect_view()}
                </ul>
            </div>
        </Panel>
    }
}

/// The whole app body. `children` go into the header (e.g. file picker or graph picker). Requires `chrome::init()`.
#[component]
pub fn Workbench(#[prop(optional)] children: Option<Children>) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    install_hotkeys(ctx);
    provide_context(ui::LayoutEpoch(RwSignal::new(0)));
    view! {
        <div class="app" data-testid="app" data-mode=move || ctx.mode.get().as_str()>
            <header class="header">
                <strong>"sgui"</strong>
                {children.map(|c| c())}
                <span class="grow"></span>
                <SearchButton/>
                <div class="seg" role="group" aria-label="Mode" data-testid="mode-toggle" data-mode=move || ctx.mode.get().as_str()>
                    <button data-testid="mode-inspector" aria-pressed=move || (ctx.mode.get() == Mode::Inspector).to_string()
                        class:on=move || ctx.mode.get() == Mode::Inspector title="Inspector mode (key 1)"
                        on:click=move |_| ctx.set_mode(Mode::Inspector)><kbd>"1"</kbd>" Inspector"</button>
                    <button data-testid="mode-radial" aria-pressed=move || (ctx.mode.get() == Mode::Radial).to_string()
                        class:on=move || ctx.mode.get() == Mode::Radial title="Radial focus mode (key 2)"
                        on:click=move |_| ctx.set_mode(Mode::Radial)><kbd>"2"</kbd>" Radial"</button>
                </div>
                <button data-testid="bundle-toggle" aria-pressed=move || ctx.bundle.get().to_string() class:on=move || ctx.bundle.get()
                    title="Edge bundling" on:click=move |_| ctx.set_bundle(!ctx.bundle.get_untracked())>"Bundling"</button>
                <button data-testid="layout-reset" title="Restore default sizes, positions and collapsed states of all panels"
                    on:click=|_| ui::reset_layout()>"Reset layout"</button>
                <StatusControls/>
            </header>
            <div class="body">
                <Sidebar id="left" right=false>
                    <ViewPanel/>
                    <Legend/>
                    <FilterPanel/>
                    <PathPanel/>
                    <LlmPanel/>
                    {move || (ctx.mode.get() != Mode::Radial).then(|| view! { <ParamsPanel/> })}
                    <SettingsPanel/>
                </Sidebar>
                <div class="center">
                    <div class="stage">
                        <GraphCanvas/>
                        <div class="hint" data-testid="radial-hint"
                            hidden=move || ctx.mode.get() != Mode::Radial || !ctx.selected.get().is_empty()>
                            "Click a node to focus it"</div>
                    </div>
                    <BottomBar/>
                </div>
                <Sidebar id="right" right=true>
                    <Details/>
                    <ConstraintsPanel/>
                </Sidebar>
            </div>
            <SearchModal/>
        </div>
    }
}
