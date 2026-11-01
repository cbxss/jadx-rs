//! IR storage: typed IDs, arenas, and the context every ported method receives.
//! Hand-written and frozen (PORTING.md "Shared core API"). `context.rs` (Ctx, Unit, MethodBody,
//! RootArenas) references ported types and is wired into the crate in phase 4.

pub mod arena;
pub mod ids;
/// `Shared`/`AttrRef` live in the `jadx-java` crate (used by every crate); re-exported here.
pub use jadx_java::shared;

pub use arena::Arena;
pub use ids::*;
pub use shared::{AttrRef, Shared};
