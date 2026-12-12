//! The variant registry (contract: `sgui_web::variant::Variant`). Each `vNN.rs` exports `pub fn variant() -> Variant`.
//! The app chrome (header, arrows, graph select, theme) is fixed; a variant only supplies the body view,
//! normally `default_shell(Style { .. })` or its own composition of `panels::*` around `GraphCanvas`.
pub use sgui_web::variant::Variant;

macro_rules! variants {
    ($($m:ident),*) => {
        $(mod $m;)*
        pub fn registry() -> Vec<Variant> { vec![$($m::variant()),*] }
    };
}
variants!(v01, v02, v03, v04, v05, v06, v07, v08, v09, v10);
