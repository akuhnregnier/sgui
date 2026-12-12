use crate::{
    ctx::Style,
    panels::{FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
    settings::SettingsPanel,
};
use leptos::prelude::*;

/// Default body: params + filter on the left, canvas centre, ask/path/selection on the right.
pub fn default_shell(style: Style) -> AnyView {
    view! {
        <div class="body">
            <div class="side"><SettingsPanel/><ParamsPanel/><FilterPanel/></div>
            <div class="stage"><GraphCanvas style=style/></div>
            <div class="side right"><LlmPanel/><PathPanel/><SelectionPanel/></div>
        </div>
    }
    .into_any()
}
