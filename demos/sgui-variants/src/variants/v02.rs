//! Minimal: full-bleed canvas, floating command bar (Cmd/Ctrl-K toggles), labels on hover.
use super::Variant;
use leptos::prelude::*;
use sgui_web::{
    ctx::{Ctx, Labels, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
};
use wasm_bindgen::{prelude::*, JsCast};

const CSS: &str = "
.v02 { position: relative; display: block; min-height: 0; overflow: hidden; }
.v02 .stage { position: absolute; inset: 0; }
.v02 .float { position: absolute; background: color-mix(in srgb, var(--panel) 88%, transparent);
  backdrop-filter: blur(10px); border: 1px solid var(--border); border-radius: 14px;
  box-shadow: 0 8px 30px rgba(0,0,0,.18); padding: 8px 12px; }
.v02 .cmd { top: 14px; left: 50%; transform: translateX(-50%); width: min(1040px, calc(100% - 120px));
  display: grid; grid-template-columns: 1fr 1fr 1.4fr; gap: 14px; max-height: calc(100% - 80px); overflow: auto; }
.v02 .cmd textarea { min-height: 40px; height: 40px; }
.v02 .cmd .path-grid label { display: inline-block; width: 48%; vertical-align: top; }
.v02 .cmd.closed { display: none; }
.v02 .cmd details { border: 0; margin: 0; padding: 2px 0; }
.v02 .hint { top: 14px; left: 50%; transform: translateX(-50%); cursor: pointer; color: var(--muted);
  padding: 4px 14px; border-radius: 999px; }
.v02 .hint { pointer-events: auto; }
.v02 .hint.hidden { display: none; }
.v02 .float { pointer-events: none; }
.v02 .float summary, .v02 .float input, .v02 .float textarea, .v02 .float select, .v02 .float button, .v02 .float kbd, .v02 .float pre { pointer-events: auto; }
.v02 kbd { font: inherit; border: 1px solid var(--border); border-radius: 4px; padding: 0 4px; }
.v02 .sel { left: 14px; bottom: 14px; width: 260px; max-height: 40%; overflow: auto; }
.v02 .tune { right: 60px; bottom: 14px; width: 240px; max-height: 38%; overflow: auto; }
.v02 .sel details, .v02 .tune details { border: 0; padding: 0; margin: 0; }
";

fn body() -> AnyView {
    let ctx = expect_context::<Ctx>();
    // Tiny nodes by default for this variant.
    ctx.params.update(|p| {
        p.node_radius = p.node_radius.min(5.0);
        p.padding = p.padding.min(3.0);
    });
    let open = RwSignal::new(true);
    let cb = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
        if (e.meta_key() || e.ctrl_key()) && e.key().eq_ignore_ascii_case("k") {
            e.prevent_default();
            open.update(|o| *o = !*o);
        } else if e.key() == "Escape" {
            open.set(false);
        }
    });
    if let Some(w) = web_sys::window() {
        let _ = w.add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref());
    }
    cb.forget();
    let style = Style { labels: Labels::Active, node_scale: 0.8, arrows: false, ..Style::default() };
    view! {
        <style>{CSS}</style>
        <div class="body v02">
            <div class="stage"><GraphCanvas style=style/></div>
            <div class="hint float" class:hidden=move || open.get() on:click=move |_| open.set(true)>
                <kbd>"Ctrl/Cmd K"</kbd>" filter, ask, paths"
            </div>
            <div class="cmd float" class:closed=move || !open.get()>
                <FilterPanel/><LlmPanel/><div class="path-grid"><PathPanel/></div>
            </div>
            <div class="sel float"><SelectionPanel/><ConstraintsPanel/></div>
            <div class="tune float"><ParamsPanel/></div>
        </div>
    }
    .into_any()
}

pub fn variant() -> Variant {
    Variant { id: "v02", name: "Minimal", view: body }
}
