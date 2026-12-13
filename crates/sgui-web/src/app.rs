//! The app: header (search, mode toggle, bundling, theme), left sidebar (view/filter/tools), the canvas, the legend (a left-sidebar panel, never over the graph), the right details sidebar, the bottom ancestors/descendants bar, hotkeys. Both modes live here.
use crate::{
    bottom::BottomBar,
    chrome::StatusControls,
    ctx::{Ctx, Mode},
    details::Details,
    glossary::GlossaryOverlay,
    help::HelpOverlay,
    hier::Hier,
    hover::HoverCard,
    keys::{self, Action, KeyInput},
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

/// Reveal the Settings panel (un-collapse sidebar and panel) filtered to `query`.
fn open_setting(ctx: Ctx, query: &str) {
    ctx.settings_query.set(query.to_owned());
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    click_if(&doc, "sidebar-left", "data-collapsed", "true", "sidebar-toggle-left");
    click_if(&doc, "panel-settings", "data-open", "false", "panel-toggle-settings");
}

/// Run a hotkey action. `editing`: the focus is in a text field.
fn run(ctx: Ctx, fs: ui::Fullscreen, action: Action, editing: bool) {
    match action {
        Action::Mode(m) => ctx.set_mode(m),
        Action::Back => {
            ctx.go_history(-1);
        }
        Action::Forward => {
            ctx.go_history(1);
        }
        Action::Search => {
            ctx.help_open.set(false);
            ctx.glossary_open.set(false);
            ctx.search_open.update(|o| *o = !*o);
        }
        Action::Ask => {
            ctx.search_open.set(false);
            focus_ask();
        }
        Action::CopyId => ctx.copy_id(),
        Action::Help => ctx.help_open.update(|o| *o = !*o),
        Action::Glossary => ctx.glossary_open.update(|o| *o = !*o),
        Action::Fullscreen => fs.0.update(|o| *o = !*o),
        Action::ResetGraph => ctx.reset_graph(),
        Action::Escape => {
            let overlay =
                ctx.search_open.get_untracked() || ctx.help_open.get_untracked() || ctx.glossary_open.get_untracked();
            ctx.search_open.set(false);
            ctx.help_open.set(false);
            ctx.glossary_open.set(false);
            if !overlay && !editing {
                ctx.select(None);
            }
        }
    }
}

/// Hotkeys (window, capture phase): every key is looked up in the single keymap table (`keys::bindings`), which
/// also feeds the `?` overlay. Plain keys are ignored while typing in a text-entry element (a chord marked
/// `in_text` still fires) and with Ctrl/Cmd/Alt.
fn install_hotkeys(ctx: Ctx, fs: ui::Fullscreen) {
    let Some(w) = web_sys::window() else { return };
    let cb = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
        let input = KeyInput {
            key: ev.key(),
            code: ev.code(),
            ctrl: ev.ctrl_key(),
            meta: ev.meta_key(),
            alt: ev.alt_key(),
            shift: ev.shift_key(),
        };
        let Some((binding, chord)) = keys::find(&input) else {
            return;
        };
        let editing = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|e| is_text_entry(&e));
        if editing && !chord.in_text {
            return;
        }
        ev.prevent_default();
        run(ctx, fs, binding.action, editing);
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
    let hier_row = move |label: &'static str, id: &'static str, sig: RwSignal<usize>, up: bool| {
        view! {
            <label>{label}" ("{move || if sig.get() >= Hier::ALL { "all".to_string() } else if sig.get() == 0 { "none".to_string() } else { sig.get().to_string() }}")"
                <input type="range" min="0" max=Hier::ALL step="1" data-testid=id
                    data-unlimited=move || (sig.get() >= Hier::ALL).to_string()
                    prop:value=move || sig.get()
                    on:input=move |ev| {
                        let v = event_target_value(&ev).parse().unwrap_or(Hier::DEFAULT_ROWS);
                        if up { ctx.set_hier(Some(v), None, None) } else { ctx.set_hier(None, Some(v), None) }
                    } /></label>
        }
    };
    view! {
        <Panel id="view" title="View">
            {move || if ctx.mode.get() == Mode::Hierarchical {
                view! {
                    {hier_row("Rows above (ancestors)", "hier-up", ctx.hier_up, true)}
                    {hier_row("Rows below (descendants)", "hier-down", ctx.hier_down, false)}
                    <label class="row"><input type="checkbox" data-testid="hier-siblings"
                        prop:checked=move || ctx.hier_siblings.get()
                        on:change=move |ev| ctx.set_hier(None, None, Some(event_target_checked(&ev))) />" Siblings on the selected row"</label>
                }.into_any()
            } else {
                view! {
                    <label>"Depth filter: within N hops of the selection"
                        <input type="range" min="1" max=DEPTH_MAX step="1" data-testid="depth-slider"
                            prop:disabled=none prop:value=move || slider_value(ctx.depth.get())
                            on:input=move |ev| ctx.set_depth(depth_from_slider(event_target_value(&ev).parse().unwrap_or(DEPTH_MAX))) /></label>
                    <div class="muted" data-testid="depth-value" data-depth=move || ctx.depth.get()>
                        {move || if none() { "select a node to enable".to_string() } else if ctx.depth.get() == 0 { "no limit (all nodes)".to_string() } else { format!("{} hop(s)", ctx.depth.get()) }}
                    </div>
                }.into_any()
            }}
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
    let fs = ui::Fullscreen(RwSignal::new(false));
    provide_context(fs);
    install_hotkeys(ctx, fs);
    provide_context(ui::LayoutEpoch(RwSignal::new(0)));
    view! {
        <div class="app" data-testid="app" data-mode=move || ctx.mode.get().as_str() data-fullscreen=move || fs.0.get().to_string()>
            <header class="header">
                <strong>"sgui"</strong>
                {children.map(|c| c())}
                <span class="grow"></span>
                <div class="seg" role="group" aria-label="History" data-testid="history" data-length=move || ctx.history.get().ids.len()
                    data-index=move || ctx.history.get().pos>
                    <button data-testid="history-back" title=format!("Back ({})", keys::label(Action::Back))
                        prop:disabled=move || { let h = ctx.history.get(); h.ids.is_empty() || (h.pos == 0 && !ctx.selected.get().is_empty()) }
                        on:click=move |_| { ctx.go_history(-1); }>"\u{25C0}"</button>
                    <button data-testid="history-forward" title=format!("Forward ({})", keys::label(Action::Forward))
                        prop:disabled=move || { let h = ctx.history.get(); h.pos + 1 >= h.ids.len() }
                        on:click=move |_| { ctx.go_history(1); }>"\u{25B6}"</button>
                </div>
                <SearchButton/>
                <div class="seg" role="group" aria-label="Mode" data-testid="mode-toggle" data-mode=move || ctx.mode.get().as_str()>
                    {Mode::ALL.map(|m| view! {
                        <button data-testid=format!("mode-{}", m.as_str()) aria-pressed=move || (ctx.mode.get() == m).to_string()
                            class:on=move || ctx.mode.get() == m title=format!("{} mode (key {})", m.label(), m.key())
                            on:click=move |_| ctx.set_mode(m)><kbd>{m.key()}</kbd>" "{m.short()}</button>
                    }).collect_view()}
                </div>
                <button data-testid="bundle-toggle" aria-pressed=move || ctx.bundle.get().to_string() class:on=move || ctx.bundle.get()
                    title="Edge bundling" on:click=move |_| ctx.set_bundle(!ctx.bundle.get_untracked())>"Bundling"</button>
                <button data-testid="reset-graph" title=format!("Clear filter, search, depth and paths ({})", keys::label(Action::ResetGraph))
                    on:click=move |_| ctx.reset_graph()>"Reset graph"</button>
                <button data-testid="fullscreen-toggle" aria-pressed=move || fs.0.get().to_string() class:on=move || fs.0.get()
                    title=format!("Hide / restore sidebars and bottom bar ({})", keys::label(Action::Fullscreen))
                    on:click=move |_| fs.0.update(|o| *o = !*o)>"Fullscreen"</button>
                <button data-testid="glossary-open" title=format!("Glossary ({})", keys::label(Action::Glossary))
                    on:click=move |_| ctx.glossary_open.set(true)>"Glossary"</button>
                <button data-testid="help-open" title=format!("Keyboard shortcuts ({})", keys::label(Action::Help))
                    on:click=move |_| ctx.help_open.set(true)>"?"</button>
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
                    <ParamsPanel/>
                    <SettingsPanel/>
                </Sidebar>
                <div class="center">
                    <div class="warn" data-testid="node-limit-warning" role="alert"
                        hidden=move || ctx.trim.get().is_none()
                        data-total=move || ctx.trim.get().map(|t| t.total.to_string())
                        data-kept=move || ctx.trim.get().map(|t| t.kept.to_string())
                        data-limit=move || ctx.trim.get().map(|t| t.limit.to_string())>
                        {move || ctx.trim.get().map(|t| format!(
                            "{}+ nodes encountered: showing the first {} alphabetically by id; raise view.max_nodes in Settings ({} loaded).",
                            t.limit, t.kept, t.total))}
                        " "
                        <button data-testid="node-limit-open" on:click=move |_| open_setting(ctx, "view max nodes")>"Open setting"</button>
                    </div>
                    <div class="stage">
                        <GraphCanvas/>
                        <HoverCard/>
                        <div class="hint" data-testid=move || format!("{}-hint", if ctx.mode.get() == Mode::Hierarchical { "hier" } else { "radial" })
                            hidden=move || !ctx.mode.get().fixed() || !ctx.selected.get().is_empty()>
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
            <HelpOverlay/>
            <GlossaryOverlay/>
            <div class="toast" data-testid="toast" role="status" hidden=move || ctx.toast.get().is_empty()>{move || ctx.toast.get()}</div>
        </div>
    }
}
