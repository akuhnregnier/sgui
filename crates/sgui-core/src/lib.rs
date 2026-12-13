//! Pure-Rust core of sgui: graph model, mapping/loader, force layout, path finding, filter DSL.
pub mod bundle;
pub mod check;
pub mod constraints;
pub mod filter;
pub mod layout;
pub mod mapping;
pub mod model;
pub mod nl_filter;
pub mod paths;
pub mod query;
#[cfg(feature = "schema")]
pub mod schema;
pub mod specdir;
#[cfg(feature = "schema")]
pub mod validate;

pub use constraints::{
    constraint_edges, effective_constraints, propagated_decisions, ConstraintRules, EffectiveConstraint, Origin,
    PropagatedDecision,
};
pub use filter::Filter;
pub use layout::{Layout, Params};
pub use mapping::{load, Mapping, TypeStyle};
pub use model::{Edge, Graph, Node};
pub use paths::{find_paths, PathOpts};
pub use query::{group_subgraph, reach_depths, reachable, search_text, Direction};
