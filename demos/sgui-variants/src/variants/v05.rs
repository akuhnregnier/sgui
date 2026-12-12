use super::Variant;
use sgui_web::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v05", name: "Variant 05", view: || default_shell(Style::default()) }
}
