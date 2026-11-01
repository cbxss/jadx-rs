// Ported from jadx-core/src/main/java/jadx/api/metadata/ICodeMetadata.java

use std::collections::BTreeMap;

use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::metadata::impl_::code_metadata_storage;
use crate::ir::Shared;
use crate::java::util::HashMap;

/// Java `public interface ICodeMetadata`.
///
/// Interface with open implementors (`CodeMetadataStorage`, in `impl_/code_metadata_storage.rs`),
/// so it is a `trait` (PORTING.md "interface with open impls"). Its TYPES.tsv row has identity
/// equality and an empty Rust column, so a stored reference is `Shared<dyn ICodeMetadata>`
/// (PORTING.md rule 9); `AnnotatedCodeInfo.metadata` holds one.
///
/// Every method reads only the implementor's stored maps, so all take `&self`. Java
/// `@Nullable` results are `Option`. The annotations returned are the stored objects themselves
/// (Java returns the reference), so they are `Shared<dyn ICodeAnnotation>` handle clones.
///
/// The two generic `searchUp`/`searchDown` overloads carry `where Self: Sized` so the trait stays
/// object-safe for `Shared<dyn ICodeMetadata>`; they are callable on the concrete implementor only.
pub trait ICodeMetadata {
	/// Java `@Nullable ICodeAnnotation getAt(int position)`.
	fn get_at(&self, position: i32) -> Option<Shared<dyn ICodeAnnotation>>;

	/// Java `@Nullable ICodeAnnotation getClosestUp(int position)`.
	fn get_closest_up(&self, position: i32) -> Option<Shared<dyn ICodeAnnotation>>;

	/// Java `@Nullable ICodeAnnotation searchUp(int position, AnnType annType)`.
	/// OVERLOADS.tsv: `search_up_int_ann_type`.
	fn search_up_int_ann_type(&self, position: i32, ann_type: AnnType) -> Option<Shared<dyn ICodeAnnotation>>;

	/// Java `@Nullable ICodeAnnotation searchUp(int position, int limitPos, AnnType annType)`.
	/// OVERLOADS.tsv: `search_up_int_int_ann_type`.
	fn search_up_int_int_ann_type(
		&self,
		position: i32,
		limit_pos: i32,
		ann_type: AnnType,
	) -> Option<Shared<dyn ICodeAnnotation>>;

	/// Iterate code annotations from `startPos` to smaller positions.
	/// Java `@Nullable <T> T searchUp(int startPos, BiFunction<Integer, ICodeAnnotation, T> visitor)`:
	/// return not null value to stop iterations. OVERLOADS.tsv: `search_up_int_bi_function`.
	fn search_up_int_bi_function<T>(
		&self,
		start_pos: i32,
		visitor: impl FnMut(i32, Shared<dyn ICodeAnnotation>) -> Option<T>,
	) -> Option<T>
	where
		Self: Sized;

	/// Iterate code annotations from `startPos` to higher positions.
	/// Java `@Nullable <T> T searchDown(int startPos, BiFunction<Integer, ICodeAnnotation, T> visitor)`:
	/// return not null value to stop iterations.
	fn search_down<T>(
		&self,
		start_pos: i32,
		visitor: impl FnMut(i32, Shared<dyn ICodeAnnotation>) -> Option<T>,
	) -> Option<T>
	where
		Self: Sized;

	/// Get current node at position (can be enclosing class or method).
	/// Java `@Nullable ICodeNodeRef getNodeAt(int position)`.
	fn get_node_at(&self, position: i32) -> Option<CodeNodeRef>;

	/// Any definition of class or method below position.
	/// Java `@Nullable ICodeNodeRef getNodeBelow(int position)`.
	fn get_node_below(&self, position: i32) -> Option<CodeNodeRef>;

	/// Java `Map<Integer, ICodeAnnotation> getAsMap()`.
	/// The implementor's navigable map has a reversed Java comparator (`CodeMetadataStorage.build`);
	/// that order is not expressed by this Rust key type (see report).
	fn get_as_map(&self) -> &BTreeMap<i32, Shared<dyn ICodeAnnotation>>;

	/// Java `Map<Integer, Integer> getLineMapping()`.
	fn get_line_mapping(&self) -> &HashMap<i32, i32>;
}

thread_local! {
	/// Java `ICodeMetadata EMPTY = CodeMetadataStorage.empty();`
	///
	/// Identity matters (`AnnotatedCodeInfo.hasMetadata`: `metadata != ICodeMetadata.EMPTY`), so
	/// this is one shared object. `Shared<dyn ..>` is not `Sync`, so it lives in a `thread_local!`
	/// with an accessor (PORTING.md rule 16).
	static EMPTY: Shared<dyn ICodeMetadata> = code_metadata_storage::empty();
}

/// The Java constant `ICodeMetadata.EMPTY`: the one shared empty metadata (identity preserved).
pub fn empty() -> Shared<dyn ICodeMetadata> {
	EMPTY.with(|e| e.clone())
}
