use super::Variant;
use crate::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v07", name: "Variant 07", view: || default_shell(Style::default()) }
}
