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
pub struct MethodThrowsAttr {
	list: HashSet<JStr>,
	visited: bool,
}

crate::java_object!(MethodThrowsAttr, "jadx.core.dex.attributes.nodes.MethodThrowsAttr");

impl MethodThrowsAttr {
	/// Java `public MethodThrowsAttr(Set<String> list)`. Single constructor, so the name is `new`.
	/// `visited` starts `false` (Java default for an uninitialized `boolean` field).
	pub fn new(list: HashSet<JStr>) -> MethodThrowsAttr {
		MethodThrowsAttr {
			list,
			visited: false,
		}
	}

	/// Java `public boolean isVisited()`.
	pub fn is_visited(&self) -> bool {
		self.visited
	}

	/// Java `public void setVisited(boolean visited)`.
	pub fn set_visited(&mut self, visited: bool) {
		self.visited = visited;
	}

	/// Java `public Set<String> getList()`: the internal set (live view), returned by reference
	/// (PORTING.md "getter returning an internal list").
	pub fn get_list(&self) -> &HashSet<JStr> {
		&self.list
	}

	/// Java `public Set<String> getList()`, mutable live view (callers add to / merge into the
	/// returned set in place, e.g. MethodThrowsVisitor).
	pub fn get_list_mut(&mut self) -> &mut HashSet<JStr> {
		&mut self.list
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
		for (i, exc) in self.list.iter().enumerate() {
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
