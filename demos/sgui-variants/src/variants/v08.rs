use super::Variant;
use sgui_web::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v08", name: "Variant 08", view: || default_shell(Style::default()) }
}
