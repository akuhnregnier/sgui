//! The app: header (search, mode toggle, bundling, theme), left sidebar (view/filter/tools), the canvas with the
//! legend, the right details sidebar, the bottom ancestors/descendants bar, hotkeys. Both modes live here.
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
    ui::{Panel, Sidebar},
};
use leptos::prelude::*;
use wasm_bindgen::{prelude::*, JsCast};

/// Hotkeys: `Ctrl/Cmd+K` search, `1` / `2` pick the mode, `Esc` closes search. Plain keys are ignored while typing.
fn install_hotkeys(ctx: Ctx) {
    let Some(w) = web_sys::window() else { return };
    let cb = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
        let key = ev.key();
        if (ev.ctrl_key() || ev.meta_key()) && key.eq_ignore_ascii_case("k") {
            ev.prevent_default();
            ctx.search_open.update(|o| *o = !*o);
        } else if key == "Escape" {
            ctx.search_open.set(false);
        } else if (key == "1" || key == "2") && !(ev.ctrl_key() || ev.meta_key() || ev.alt_key()) {
            let editing = ev
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .is_some_and(|e| {
                    matches!(e.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
                        || e.has_attribute("contenteditable")
                });
            if !editing {
                ctx.set_mode(if key == "1" { Mode::Inspector } else { Mode::Radial });
            }
        }
    });
    let _ = w.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
    cb.forget();
}

#[component]
fn ViewPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let none = move || ctx.selected.get().is_empty();
    view! {
        <Panel id="view" title="View">
            <label>"Depth filter: within N hops of the selection"
                <input type="range" min="0" max="10" step="1" data-testid="depth-slider"
                    prop:disabled=none prop:value=move || ctx.depth.get()
                    on:input=move |ev| ctx.set_depth(event_target_value(&ev).parse().unwrap_or(0)) /></label>
            <div class="muted" data-testid="depth-value" data-depth=move || ctx.depth.get()>
                {move || if none() { "select a node to enable".to_string() } else if ctx.depth.get() == 0 { "off (all nodes)".to_string() } else { format!("{} hop(s)", ctx.depth.get()) }}
            </div>
        </Panel>
    }
}

#[component]
fn Legend() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <div class="legend">
            <Panel id="legend" title="Legend">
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
            </Panel>
        </div>
    }
}

/// The whole app body. `children` go into the header (e.g. file picker or graph picker). Requires `chrome::init()`.
#[component]
pub fn Workbench(#[prop(optional)] children: Option<Children>) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    install_hotkeys(ctx);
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
                <StatusControls/>
            </header>
            <div class="body">
                <Sidebar id="left" right=false>
                    <ViewPanel/>
                    <FilterPanel/>
                    <PathPanel/>
                    <LlmPanel/>
                    <ParamsPanel/>
                    <SettingsPanel/>
                </Sidebar>
                <div class="center">
                    <div class="stage">
                        <GraphCanvas/>
                        <Legend/>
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
