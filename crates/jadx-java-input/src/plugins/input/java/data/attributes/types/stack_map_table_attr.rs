// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/StackMapTableAttr.java

use std::sync::LazyLock;

use jadx_java::java::util::HashMap;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::stack::stack_frame::StackFrame;

/// Java `public class StackMapTableAttr implements IJavaAttribute`.
///
/// TYPES.tsv: kind `value`, equality `identity` (no `PartialEq` derive).
/// OWNERSHIP.tsv: `map: Map<Integer,StackFrame>` (final) -> `java_util::HashMap<i32, StackFrame>`.
pub struct StackMapTableAttr {
	map: HashMap<i32, StackFrame>,
}

/// Java `public static final StackMapTableAttr EMPTY = new StackMapTableAttr(Collections.emptyMap());`
// JAVA: static final non-const value -> `LazyLock` (PORTING.md). `Collections.emptyMap()` is an
// immutable empty map; here an empty `HashMap` that nobody can mutate (the field is private and
// never mutated). Holders that need an owned value (CodeDecodeState stores it by value) can use
// `StackMapTableAttr::empty()`, which is observably identical since the map is read-only.
pub static EMPTY: LazyLock<StackMapTableAttr> = LazyLock::new(StackMapTableAttr::empty);

impl StackMapTableAttr {
	pub fn new(map: HashMap<i32, StackFrame>) -> Self {
		Self { map }
	}

	/// Owned equivalent of [`EMPTY`].
	pub fn empty() -> Self {
		Self::new(HashMap::new())
	}

	/// Java `public @Nullable StackFrame getFor(int offset)`.
	// JAVA: `map.get(offset)` with auto-boxing of the `int` key; `null` -> `None`.
	pub fn get_for(&self, offset: i32) -> Option<&StackFrame> {
		self.map.get(&offset)
	}
}

impl IJavaAttribute for StackMapTableAttr {}
