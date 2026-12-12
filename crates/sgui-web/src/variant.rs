//! The `Variant` contract used by demo apps (see `demos/sgui-variants`).
use leptos::prelude::*;

pub struct Variant {
    /// Stable id, also the URL hash (`#v01`).
    pub id: &'static str,
    pub name: &'static str,
    /// Renders the body area below the header. Reads shared state via `expect_context::<Ctx>()`.
    pub view: fn() -> AnyView,
}
