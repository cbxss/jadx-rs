//! Hand-written subset of net.fabricmc:mapping-io 0.8.0 used by jadx-rename-mappings
//! (PORTING.md resolved question 19n). Package tree mirrored: `net.fabricmc.mappingio.<pkg>.<Class>`
//! → `ext::mapping_io::<pkg>::<snake_class>`.

pub mod adapter;
pub mod format;
pub mod mapped_element_kind;
pub mod mapping_flag;
pub mod mapping_reader;
pub mod mapping_util;
pub mod mapping_visitor;
pub mod mapping_writer;
pub mod tree;

// Plugin-facing names (PORTING.md 19n): ported files may `use crate::ext::mapping_io::{..}`.
pub use adapter::mapping_source_ns_switch::MappingSourceNsSwitch;
pub use format::mapping_format::MappingFormat;
pub use mapped_element_kind::MappedElementKind;
pub use mapping_flag::MappingFlag;
pub use mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
pub use mapping_visitor::MappingVisitor;
pub use mapping_writer::MappingWriter;
pub use tree::mapping_tree_view::{
    ClassMappingView, FieldMappingView, MappingTreeView, MethodArgMappingView, MethodMappingView, MethodVarMappingView,
};
pub use tree::memory_mapping_tree::MemoryMappingTree;
pub use tree::visit_order::VisitOrder;
