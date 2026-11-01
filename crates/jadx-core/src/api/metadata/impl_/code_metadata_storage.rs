// Ported from jadx-core/src/main/java/jadx/api/metadata/impl/CodeMetadataStorage.java

use std::collections::BTreeMap;

use crate::api::metadata::annotations::insn_code_offset::InsnCodeOffset;
use crate::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use crate::api::metadata::annotations::node_end::NodeEnd;
use crate::api::metadata::annotations::var_node::VarNodeData;
use crate::api::metadata::annotations::var_ref::VarRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_metadata::{self, ICodeMetadata};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ir::context::JavaToStringNoCx;
use crate::ir::Shared;
use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::util::HashMap;
use crate::java::fmt::map_to_string;
use crate::java::{JStr, JStrBuilder};

/// Java `public class CodeMetadataStorage implements ICodeMetadata`.
///
/// Value class, identity equality (TYPES.tsv), so no `PartialEq`; callers hold it as
/// `Shared<dyn ICodeMetadata>`.
///
/// `navMap` (OWNERSHIP.tsv: `SORTED_NEEDS_JAVA_CMP`) is a Java `TreeMap` with the reversed `int`
/// comparator (`build`). The reversed order is exactly the reverse of natural `i32` order, so the
/// Rust map keeps natural key order (the type `ICodeMetadata::get_as_map` returns) and every
/// navigation below is translated: Java ascending iteration of `navMap` = Rust `.rev()`,
/// `higherEntry(p)` = greatest key `< p`, `tailMap(p, true)` = keys `<= p` descending,
/// `headMap(p, true).descendingMap()` = keys `>= p` ascending.
pub struct CodeMetadataStorage {
	/// `<decomp file line number> -> <dex debug line number>`
	lines: BTreeMap<i32, i32>,

	/// `<character index into the file> -> <code annotation>`
	/// the key is what is returned by AbstractCodeArea#getCaretPos() when clicking in a code panel.
	nav_map: BTreeMap<i32, Shared<dyn ICodeAnnotation>>,

	/// Java comparator of `navMap`: `true` for the reversed comparator of `build`, `false` for
	/// `Collections.emptyNavigableMap()` (natural order) used by `empty()`. Only observable in the
	/// `subMap` argument check (`fromKey > toKey`), since the natural-order map is always empty.
	nav_map_reversed: bool,
}

/// Java `public static ICodeMetadata build(Map<Integer, Integer> lines, Map<Integer, ICodeAnnotation> map)`.
pub fn build(
	lines: BTreeMap<i32, i32>,
	map: HashMap<i32, Shared<dyn ICodeAnnotation>>,
) -> Shared<dyn ICodeMetadata> {
	if map.is_empty() && lines.is_empty() {
		return i_code_metadata::empty();
	}
	// Comparator<Integer> reverseCmp = Comparator.comparingInt(Integer::intValue).reversed();
	// NavigableMap<Integer, ICodeAnnotation> navMap = new TreeMap<>(reverseCmp);
	let mut nav_map: BTreeMap<i32, Shared<dyn ICodeAnnotation>> = BTreeMap::new();
	// navMap.putAll(map);
	for (k, v) in map.iter() {
		nav_map.insert(*k, v.clone());
	}
	Shared::new(CodeMetadataStorage::new(lines, nav_map, true)).upcast(|a| a as _)
}

/// Java `public static ICodeMetadata empty()`.
pub fn empty() -> Shared<dyn ICodeMetadata> {
	// Collections.emptyMap(), Collections.emptyNavigableMap()
	Shared::new(CodeMetadataStorage::new(BTreeMap::new(), BTreeMap::new(), false)).upcast(|a| a as _)
}

impl CodeMetadataStorage {
	/// Java `private CodeMetadataStorage(Map<Integer, Integer> lines, NavigableMap<Integer, ICodeAnnotation> navMap)`.
	fn new(
		lines: BTreeMap<i32, i32>,
		nav_map: BTreeMap<i32, Shared<dyn ICodeAnnotation>>,
		nav_map_reversed: bool,
	) -> CodeMetadataStorage {
		CodeMetadataStorage { lines, nav_map, nav_map_reversed }
	}

	/// Mutable twin of `getAsMap()` (PORTING.md rule 1): `ClassNode.processDefinitionAnnotations`
	/// calls `annotations.values().removeIf(..)` on the returned live map.
	pub fn get_as_map_mut(&mut self) -> &mut BTreeMap<i32, Shared<dyn ICodeAnnotation>> {
		&mut self.nav_map
	}

	/// Java `public String toString()`:
	/// `"CodeMetadata{\nlines=" + lines + "\nannotations=\n " + Utils.listToString(navMap.descendingMap().entrySet(), "\n ") + "\n}"`.
	/// Takes `root`: the annotation values render at the `JavaToStringRoot` tier (PORTING.md
	/// resolved question 11, `CodeMetadataStorage::to_jstring(&self, root)`).
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CodeMetadata{\nlines=");
		// AbstractMap.toString(): "{k=v, k=v}" in key order (the line map is always the writer's TreeMap or emptyMap)
		sb.append(&map_to_string(self.lines.iter(), |k| k.java_to_string_no_cx(), |v| v.java_to_string_no_cx()));
		sb.append_str("\nannotations=\n ");
		// navMap.descendingMap() of the reversed map = natural ascending order; Map.Entry.toString()
		// is `key + "=" + value`.
		sb.append(&utils::list_to_string_iterable_string_function(
			self.nav_map.iter(),
			&JStr::from("\n "),
			|(k, v)| {
				let mut e = JStrBuilder::new();
				e.append(&k.java_to_string_no_cx());
				e.append_char('=' as u16);
				e.append(&annotation_to_jstring(root, v));
				e.build()
			},
		));
		sb.append_str("\n}");
		sb.build()
	}
}

/// `String.valueOf(ann)` for a `Shared<dyn ICodeAnnotation>`: virtual `toString()` of the
/// implementor. `ICodeAnnotation` does not yet carry its `JavaToStringRoot` supertrait (PORTING.md
/// resolved question 11), so dispatch over the closed set of ported implementors here.
fn annotation_to_jstring(root: &RootNode, ann: &Shared<dyn ICodeAnnotation>) -> JStr {
	if let Some(a) = ann.downcast::<NodeDeclareRef>(|a| a) {
		return a.get().to_jstring(root);
	}
	if let Some(a) = ann.downcast::<VarRef>(|a| a) {
		return a.get().to_jstring(root);
	}
	if let Some(a) = ann.downcast::<CodeNodeRef>(|a| a) {
		return a.get().to_jstring(root);
	}
	if let Some(a) = ann.downcast::<VarNodeData>(|a| a) {
		return a.get().to_jstring();
	}
	if let Some(a) = ann.downcast::<NodeEnd>(|a| a) {
		return a.get().to_jstring();
	}
	if let Some(a) = ann.downcast::<InsnCodeOffset>(|a| a) {
		return a.get().to_jstring();
	}
	panic!("ICodeAnnotation implementor without toString dispatch: {}", ann.get().java_class_name())
}

impl ICodeMetadata for CodeMetadataStorage {
	/// Java `public ICodeAnnotation getAt(int position)`: `navMap.get(position)`.
	fn get_at(&self, position: i32) -> Option<Shared<dyn ICodeAnnotation>> {
		self.nav_map.get(&position).cloned()
	}

	/// Java `public @Nullable ICodeAnnotation getClosestUp(int position)`:
	/// `navMap.higherEntry(position)` under the reversed comparator = greatest key `< position`.
	fn get_closest_up(&self, position: i32) -> Option<Shared<dyn ICodeAnnotation>> {
		let entry_before = self.nav_map.range(..position).next_back();
		match entry_before {
			Some((_, v)) => Some(v.clone()),
			None => None,
		}
	}

	/// Java `public @Nullable ICodeAnnotation searchUp(int position, AnnType annType)`.
	fn search_up_int_ann_type(&self, position: i32, ann_type: AnnType) -> Option<Shared<dyn ICodeAnnotation>> {
		// navMap.tailMap(position, true).values()
		for (_, v) in self.nav_map.range(..=position).rev() {
			if v.get().get_ann_type() == ann_type {
				return Some(v.clone());
			}
		}
		None
	}

	/// Java `public @Nullable ICodeAnnotation searchUp(int position, int limitPos, AnnType annType)`.
	fn search_up_int_int_ann_type(
		&self,
		position: i32,
		limit_pos: i32,
		ann_type: AnnType,
	) -> Option<Shared<dyn ICodeAnnotation>> {
		// navMap.subMap(position, true, limitPos, true): TreeMap checks compare(from, to) > 0
		let from_after_to = if self.nav_map_reversed { position < limit_pos } else { position > limit_pos };
		if from_after_to {
			crate::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "fromKey > toKey");
		}
		if limit_pos > position {
			// only reachable for the natural-order (always empty) map of `empty()`: nothing to visit
			return None;
		}
		for (_, v) in self.nav_map.range(limit_pos..=position).rev() {
			if v.get().get_ann_type() == ann_type {
				return Some(v.clone());
			}
		}
		None
	}

	/// Java `public <T> @Nullable T searchUp(int startPos, BiFunction<Integer, ICodeAnnotation, T> visitor)`.
	fn search_up_int_bi_function<T>(
		&self,
		start_pos: i32,
		mut visitor: impl FnMut(i32, Shared<dyn ICodeAnnotation>) -> Option<T>,
	) -> Option<T>
	where
		Self: Sized,
	{
		// navMap.tailMap(startPos, true).entrySet()
		for (k, v) in self.nav_map.range(..=start_pos).rev() {
			let value = visitor(*k, v.clone());
			if value.is_some() {
				return value;
			}
		}
		None
	}

	/// Java `public <T> @Nullable T searchDown(int startPos, BiFunction<Integer, ICodeAnnotation, T> visitor)`.
	fn search_down<T>(
		&self,
		start_pos: i32,
		mut visitor: impl FnMut(i32, Shared<dyn ICodeAnnotation>) -> Option<T>,
	) -> Option<T>
	where
		Self: Sized,
	{
		// NavigableMap<Integer, ICodeAnnotation> map = navMap.headMap(startPos, true).descendingMap();
		for (k, v) in self.nav_map.range(start_pos..) {
			let value = visitor(*k, v.clone());
			if value.is_some() {
				return value;
			}
		}
		None
	}

	/// Java `public ICodeNodeRef getNodeAt(int position)`.
	fn get_node_at(&self, position: i32) -> Option<CodeNodeRef> {
		let mut nesting: i32 = 0;
		// navMap.tailMap(position, true).values()
		for (_, ann) in self.nav_map.range(..=position).rev() {
			let ann_type = ann.get().get_ann_type();
			match ann_type {
				AnnType::END => {
					nesting = nesting.wrapping_add(1);
				}

				AnnType::DECLARATION => {
					let node: CodeNodeRef = ann
						.downcast::<NodeDeclareRef>(|a| a)
						.expect("ClassCastException: annotation is not NodeDeclareRef")
						.get()
						.get_node()
						.clone();
					let node_type = node.get_ann_type();
					if node_type == AnnType::CLASS || node_type == AnnType::METHOD {
						if nesting == 0 {
							return Some(node);
						}
						nesting = nesting.wrapping_sub(1);
					}
				}
				_ => {}
			}
		}
		None
	}

	/// Java `public ICodeNodeRef getNodeBelow(int position)`.
	fn get_node_below(&self, position: i32) -> Option<CodeNodeRef> {
		// navMap.headMap(position, true).descendingMap().values()
		for (_, ann) in self.nav_map.range(position..) {
			if ann.get().get_ann_type() == AnnType::DECLARATION {
				let node: CodeNodeRef = ann
					.downcast::<NodeDeclareRef>(|a| a)
					.expect("ClassCastException: annotation is not NodeDeclareRef")
					.get()
					.get_node()
					.clone();
				let node_type = node.get_ann_type();
				if node_type == AnnType::CLASS || node_type == AnnType::METHOD {
					return Some(node);
				}
			}
		}
		None
	}

	/// Java `public NavigableMap<Integer, ICodeAnnotation> getAsMap()`.
	/// Rust key order is natural (ascending); Java iterates this map descending (reversed comparator).
	fn get_as_map(&self) -> &BTreeMap<i32, Shared<dyn ICodeAnnotation>> {
		&self.nav_map
	}

	/// Java `public Map<Integer, Integer> getLineMapping()`.
	fn get_line_mapping(&self) -> &BTreeMap<i32, i32> {
		&self.lines
	}
}
