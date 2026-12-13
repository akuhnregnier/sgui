//! The default specgraph mapping styles exactly the ursus node vocabulary.
use sgui_core::{vocab, Mapping};

#[test]
fn mapping_styles_cover_the_node_vocabulary() {
    let m = Mapping::specgraph();
    let mut have: Vec<&str> = m.styles.keys().map(String::as_str).collect();
    have.sort_unstable();
    let mut want: Vec<&str> = vocab::NODE_TYPES.iter().map(|t| t.name).collect();
    want.sort_unstable();
    assert_eq!(have, want);
}
