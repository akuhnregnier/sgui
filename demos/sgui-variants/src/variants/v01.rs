use super::Variant;
use sgui_web::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v01", name: "Variant 01", view: || default_shell(Style::default()) }
}
