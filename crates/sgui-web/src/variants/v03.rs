use super::Variant;
use crate::{ctx::Style, shell::default_shell};

pub fn variant() -> Variant {
    Variant { id: "v03", name: "Variant 03", view: || default_shell(Style::default()) }
}
