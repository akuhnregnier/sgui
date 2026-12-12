use super::Variant;
use sgui_web::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v02", name: "Variant 02", view: || default_shell(Style::default()) }
}
