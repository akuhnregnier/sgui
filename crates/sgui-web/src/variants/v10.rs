use super::Variant;
use crate::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v10", name: "Variant 10", view: || default_shell(Style::default()) }
}
