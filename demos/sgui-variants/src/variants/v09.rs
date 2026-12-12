use super::Variant;
use sgui_web::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v09", name: "Variant 09", view: || default_shell(Style::default()) }
}
