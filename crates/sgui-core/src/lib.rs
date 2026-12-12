//! Pure-Rust core of sgui: graph model, mapping/loader, force layout, path finding, filter DSL.
pub mod constraints;
pub mod filter;
pub mod layout;
pub mod mapping;
pub mod model;
pub mod paths;

pub use constraints::{constraint_edges, effective_constraints, ConstraintRules, EffectiveConstraint};
pub use filter::Filter;
pub use layout::{Layout, Params};
pub use mapping::{load, Mapping, TypeStyle};
pub use model::{Edge, Graph, Node};
pub use paths::{find_paths, PathOpts};
