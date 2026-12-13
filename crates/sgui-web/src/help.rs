//! The `?` keymap overlay. Rows come from the single keymap table (`keys::bindings`).
//! Test ids: `help` (overlay), `help-close`, `help-row` (`data-action`, `data-keys`).
use crate::{ctx::Ctx, keys, ui::Overlay};
use leptos::prelude::*;

#[component]
pub fn HelpOverlay() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <Overlay id="help" title="Keyboard shortcuts" open=ctx.help_open>
            <table class="keymap"><tbody>
                {keys::bindings().iter().map(|b| view! {
                    <tr data-testid="help-row" data-action=b.action.name() data-keys=b.label()>
                        <td>{b.chords.iter().map(|c| view! { <kbd>{c.label.clone()}</kbd>" " }).collect_view()}</td>
                        <td>{b.desc.clone()}</td></tr>
                }).collect_view()}
            </tbody></table>
        </Overlay>
    }
}
