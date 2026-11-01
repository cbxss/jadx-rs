// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IFieldInfoRef.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{FieldId, FieldInfoId};

/// Java `public interface IFieldInfoRef` ("common interface for FieldInfo and FieldNode").
///
/// TYPES.tsv `ref-enum` (`FieldInfoRef`): the interface is a closed sum of its implementors
/// (PORTING.md: interface as closed sum -> enum). The implementors are `FieldInfo` (root arena
/// `FieldInfoId`) and `FieldNode` (root arena `FieldId`), so the variants hold those IDs.
///
/// `getFieldInfo()` is the only member. For `FieldInfo` it is the receiver itself; for `FieldNode`
/// it is the node's `fieldInfo` field (OWNERSHIP.tsv `FieldNode.fieldInfo`, root scope), which
/// lives in `RootNode`, so the method takes `root`.
///
/// Derives `Clone, Copy` only: both payloads are `Copy` IDs, and Java passes this reference by
/// value. Java `equals`/`hashCode` belong to the implementors (`FieldInfo`, `FieldNode`), not to
/// the interface, so no `PartialEq` is derived here.
#[derive(Clone, Copy)]
pub enum FieldInfoRef {
	/// `FieldInfo`
	FieldInfo(FieldInfoId),
	/// `FieldNode`
	FieldNode(FieldId),
}

impl FieldInfoRef {
	/// Java `FieldInfo getFieldInfo()`.
	pub fn get_field_info(&self, root: &RootNode) -> FieldInfoId {
		match self {
			// FieldInfo.getFieldInfo() returns this
			FieldInfoRef::FieldInfo(id) => *id,
			// FieldNode.getFieldInfo() returns the fieldInfo field
			FieldInfoRef::FieldNode(id) => root.arenas.fields[*id].field_info,
		}
	}
}
