//! Rust port of jadx-core (skylot/jadx @ 6b3116f0c42c2d34feee7babd26af93e6ed128bf).
#![allow(dead_code, unused_imports, unused_variables)]

pub mod api;
pub mod core;
pub mod ext;
pub mod ir;
pub mod plugins;
pub mod resources;
/// The shared core lives in the `jadx-java` crate so every crate can use it; re-exported here.
pub use jadx_java::java;
pub use jadx_java::jthrow;
pub use jadx_java::java_object;
