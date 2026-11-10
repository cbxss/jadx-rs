// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodThrowsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::ir::context::{Attr, Ctx};
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};

/// Java `public class MethodThrowsAttr extends PinnedAttribute`.
///
/// Fields per OWNERSHIP.tsv: `list` is `java_util::HashSet<JStr>` (final, never null: the only
/// constructor call site passes `new HashSet<>()`), `visited` is `bool` (no initializer, so `false`).
/// The superclass `PinnedAttribute` has no fields. Stored as `AttrRef<MethodThrowsAttr>` (TYPES.tsv:
/// equality `identity`, no `equals` / `hashCode` override, so no `PartialEq` is derived).
///
/// Layout (PORTING.md §34 F1): most methods throw nothing, so the set is boxed and only allocated
/// on the first mutable access (`get_list_mut`); until then it reads as an empty set. A set
/// created at that point by `HashSet::new()` is in exactly the state the eagerly created empty
/// set would be in (no element was ever added before), so contents and iteration order are
/// unchanged. 16 B instead of 136 B per attribute (most attributes of a large app hold no exception).
pub struct MethodThrowsAttr {
	list: Option<Box<HashSet<JStr>>>,
	visited: bool,
}

const _: () = assert!(std::mem::size_of::<MethodThrowsAttr>() == 16);

crate::java_object!(MethodThrowsAttr, "jadx.core.dex.attributes.nodes.MethodThrowsAttr");

impl MethodThrowsAttr {
	/// Java `public MethodThrowsAttr(Set<String> list)`. Single constructor, so the name is `new`.
	/// `visited` starts `false` (Java default for an uninitialized `boolean` field).
	pub fn new(list: HashSet<JStr>) -> MethodThrowsAttr {
		MethodThrowsAttr {
			list: Some(Box::new(list)),
			visited: false,
		}
	}

	/// `new MethodThrowsAttr(new HashSet<>())` (both Java call sites) without allocating the set
	/// (PORTING.md §34 F1).
	pub fn new_empty() -> MethodThrowsAttr {
		MethodThrowsAttr { list: None, visited: false }
	}

	/// Java `public boolean isVisited()`.
	pub fn is_visited(&self) -> bool {
		self.visited
	}

	/// Java `public void setVisited(boolean visited)`.
	pub fn set_visited(&mut self, visited: bool) {
		self.visited = visited;
	}

	/// Java `public Set<String> getList()`, read side: the set's elements in its iteration order
	/// (nothing for a set not yet allocated, which is empty; PORTING.md §34 F1).
	pub fn list_iter(&self) -> impl Iterator<Item = &JStr> {
		self.list.iter().flat_map(|l| l.iter())
	}

	/// Java `public Set<String> getList()`, mutable live view (callers add to / merge into the
	/// returned set in place, e.g. MethodThrowsVisitor). Allocates the empty set on first use.
	pub fn get_list_mut(&mut self) -> &mut HashSet<JStr> {
		self.list.get_or_insert_with(|| Box::new(HashSet::new()))
	}

	/// `getList()` for in-place work that is a no-op on an empty set (`mergeExceptions`):
	/// `None` while the set is not allocated, so such work does not allocate it.
	pub fn get_list_mut_if_allocated(&mut self) -> Option<&mut HashSet<JStr>> {
		self.list.as_deref_mut()
	}

	/// Java `public IJadxAttrType<MethodThrowsAttr> getAttrType()`: `return AType.METHOD_THROWS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::METHOD_THROWS
	}

	/// Java `public String toString()`: `"THROWS:" + list`. The set is concatenated through
	/// `AbstractCollection.toString()`: `"[" + elements joined by ", " + "]"`, in the set's own
	/// iteration order. The elements are `String`s, appended as-is (never null).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("THROWS:");
		sb.append_char('[' as u16);
		for (i, exc) in self.list_iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(exc);
		}
		sb.append_char(']' as u16);
		sb.build()
	}
}

impl IJadxAttribute for MethodThrowsAttr {
	/// Java `@Override public IJadxAttrType<MethodThrowsAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		MethodThrowsAttr::get_attr_type(self)
	}

	/// Inherited `final` `PinnedAttribute.keepLoaded()` (returns `true`): the single body lives in
	/// `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Inherited `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class
	/// overrides (`to_jstring`). The rendering needs no `cx`, so the cx-free trait method applies.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` has no IR to render, so it
/// delegates to the overridden `toString()` (`to_jstring`).
impl Attr for MethodThrowsAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(MethodThrowsAttr);

impl std::fmt::Display for MethodThrowsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
