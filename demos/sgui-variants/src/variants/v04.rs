use super::Variant;
use sgui_web::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v04", name: "Variant 04", view: || default_shell(Style::default()) }
}
