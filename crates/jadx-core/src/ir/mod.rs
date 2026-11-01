//! IR storage: typed IDs, arenas, and the context every ported method receives.
//! Hand-written and frozen (PORTING.md "Shared core API"). `context.rs` (Ctx, Unit, MethodBody,
//! RootArenas) references ported types and is wired into the crate in phase 4.

pub mod arena;
pub mod ids;
pub mod shared;

pub use arena::Arena;
pub use ids::*;
pub use shared::{AttrRef, Shared};
