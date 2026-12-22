//! Shared core of the jadx port used by every crate (PORTING.md "Shared core API"): Java runtime
//! semantics (`java`) and the `Shared` object handle. Hand-written and frozen.
//! In jadx-core these are reached as `crate::java::…` and `crate::ir::Shared` (re-exports); in the
//! other crates as `jadx_java::java::…` and `jadx_java::shared::…`.

pub mod jarc;
pub mod java;
pub mod javax;
pub mod shared;
