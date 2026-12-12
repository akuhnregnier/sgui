use super::Variant;
use sgui_web::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v06", name: "Variant 06", view: || default_shell(Style::default()) }
}
