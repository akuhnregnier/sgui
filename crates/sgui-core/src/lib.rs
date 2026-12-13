//! Pure-Rust core of sgui: graph model, mapping/loader, force layout, path finding, filter DSL.
pub mod bundle;
pub mod filter;
pub mod layout;
pub mod limit;
pub mod mapping;
pub mod nl_filter;
pub mod paths;

// Spec-graph logic lives in ursus-core; re-exported so `sgui_core::check`, `::model`, ... keep working.
pub use ursus_core::{check, constraints, model, query, schema, specdir, validate, vocab};

pub use constraints::{
    constraint_edges, effective_constraints, propagated_decisions, ConstraintRules, EffectiveConstraint, Origin,
    PropagatedDecision,
};
pub use filter::Filter;
pub use layout::{Layout, ParamKind, Params};
pub use mapping::{load, Mapping, TypeStyle};
pub use model::{Edge, Graph, Node};
pub use paths::{find_paths, PathOpts};
pub use query::{group_subgraph, reach_depths, reachable, search_text, Direction};
