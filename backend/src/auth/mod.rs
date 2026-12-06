//! Caller identity and authorization.
//!
//! Every externally reachable operation (GraphQL, MCP, `/files`) resolves the
//! caller into an [`Actor`] first and passes it to the service layer, which
//! enforces brand scoping through [`crate::services::authz`].

pub mod actor;
pub mod request;
pub mod scopes;
pub mod sessions;

pub use actor::{Actor, ActorKind, BrandScope};
pub use scopes::{Scope, ScopeSet};
