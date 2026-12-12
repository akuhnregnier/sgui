//! App-level wiring shared by every app built on this library: context, theme, persistence.
use crate::{
    api::{self, Settings},
    ctx::Ctx,
};
use leptos::prelude::*;
use wasm_bindgen::{prelude::*, JsCast};

/// Create and provide the shared `Ctx`, wire system theme, persistence and layout params.
pub fn init() -> Ctx {
    let ctx = Ctx::new(api::load_settings());
    provide_context(ctx);
    #[cfg(feature = "test-hooks")]
    crate::render::install_debug_hook(ctx);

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
    Effect::new(move |_| {
        api::save_settings(&Settings {
            llm: ctx.llm.get(),
            theme: ctx.theme_pref.get(),
            params: Some(ctx.params.get()),
        });
    });
    Effect::new(move |_| {
        let p = ctx.params.get();
        ctx.sim.update_value(|s| {
            s.layout.params = p;
            s.layout.reheat();
            s.dirty = true;
        });
    });
    ctx
}

/// `node-count`, `theme-toggle`, `theme-auto` (part of the test-id contract).
#[component]
pub fn StatusControls() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <span class="pill" data-testid="node-count" data-ready=move || ctx.ready.get().to_string()
            data-total=move || ctx.total.get() data-visible=move || ctx.visible.get()>
            {move || format!("{} / {} nodes", ctx.visible.get(), ctx.total.get())}</span>
        <button data-testid="theme-toggle" on:click=move |_| {
            let dark = ctx.dark();
            ctx.theme_pref.set(if dark { "light" } else { "dark" }.into());
        }>{move || if ctx.dark() { "Dark" } else { "Light" }}</button>
        <button data-testid="theme-auto" on:click=move |_| ctx.theme_pref.set("auto".into())>"Auto"</button>
    }
}
