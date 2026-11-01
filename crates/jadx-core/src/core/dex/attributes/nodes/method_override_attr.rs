// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodOverrideAttr.java

use std::collections::BTreeSet;

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::i_method_details::MethodDetails;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::ids::MethodId;
use crate::java::object::JavaObject;
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};

/// Java `public class MethodOverrideAttr extends PinnedAttribute`.
///
/// Fields per OWNERSHIP.tsv:
/// - `overrideList` is `List<IMethodDetails>` (final) -> `Vec<MethodDetails>` (ref-enum, not AttrId).
/// - `relatedMthNodes` is `SortedSet<MethodNode>` (not final, Java comparator order) ->
///   `BTreeSet<MethodId>` in the type table, but `MethodId`'s derived `Ord` is arena-index order,
///   not the Java order. Java `MethodNode.compareTo` is `mthInfo.compareTo` (declaring class, then
///   `shortId`, MethodInfo.java:191-196), which needs root data and a key wrapper that does not exist
///   yet. Until it does, the constructor and setter are `todo!`, so no wrong order is ever stored.
/// - `baseMethods` is `Set<IMethodDetails>` (final) -> `java_util::HashSet<MethodDetails>`
///   (HASH_KEY_IDENTITY_JAVA: per-implementor Java equals/hashCode).
///
/// Stored as `AttrRef<MethodOverrideAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
pub struct MethodOverrideAttr {
	override_list: Vec<MethodDetails>,
	related_mth_nodes: BTreeSet<MethodId>,
	base_methods: HashSet<MethodDetails>,
}

impl MethodOverrideAttr {
	/// Java `public MethodOverrideAttr(List<IMethodDetails> overrideList, SortedSet<MethodNode>
	/// relatedMthNodes, Set<IMethodDetails> baseMethods)`. Single constructor, so the name is `new`.
	pub fn new(
		override_list: Vec<MethodDetails>,
		related_mth_nodes: BTreeSet<MethodId>,
		base_methods: HashSet<MethodDetails>,
	) -> MethodOverrideAttr {
		let _ = (override_list, related_mth_nodes, base_methods);
		todo!(
			"MethodOverrideAttr.java:26: SortedSet<MethodNode> needs the Java MethodNode.compareTo (mthInfo.compareTo, MethodInfo.java:191) key wrapper; BTreeSet<MethodId> orders by arena index"
		)
	}

	/// Java `public List<IMethodDetails> getOverrideList()`: the internal list (live view), returned
	/// by reference (PORTING.md "getter returning an internal list").
	pub fn get_override_list(&self) -> &[MethodDetails] {
		&self.override_list
	}

	/// Java `public SortedSet<MethodNode> getRelatedMthNodes()`: the internal set, returned by
	/// reference.
	pub fn get_related_mth_nodes(&self) -> &BTreeSet<MethodId> {
		&self.related_mth_nodes
	}

	/// Java `public Set<IMethodDetails> getBaseMethods()`: the internal set, returned by reference.
	pub fn get_base_methods(&self) -> &HashSet<MethodDetails> {
		&self.base_methods
	}

	/// Java `public void setRelatedMthNodes(SortedSet<MethodNode> relatedMthNodes)`.
	pub fn set_related_mth_nodes(&mut self, related_mth_nodes: BTreeSet<MethodId>) {
		let _ = related_mth_nodes;
		todo!(
			"MethodOverrideAttr.java:26: SortedSet<MethodNode> needs the Java MethodNode.compareTo (mthInfo.compareTo, MethodInfo.java:191) key wrapper; BTreeSet<MethodId> orders by arena index"
		)
	}

	/// Java `public AType<MethodOverrideAttr> getAttrType()`: `return AType.METHOD_OVERRIDE;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::METHOD_OVERRIDE
	}

	/// Java `@Override public String toString()`: `"METHOD_OVERRIDE: " + getBaseMethods()`.
	///
	/// The set is concatenated through `AbstractCollection.toString()`: `"[" + elements joined by
	/// ", " + "]"`, in the set's own iteration order. Each element is an `IMethodDetails`
	/// (`String.valueOf(e)`), whose `toString()` may render a `MethodNode` through the root arenas,
	/// so `cx` is needed and forwarded to `JavaToString` on each element.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("METHOD_OVERRIDE: ");
		sb.append_char('[' as u16);
		for (i, mth) in self.base_methods.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			let s: JStr = mth.java_to_string(cx);
			sb.append(&s);
		}
		sb.append_char(']' as u16);
		sb.build()
	}
}

impl IJadxAttribute for MethodOverrideAttr {
	/// Java `@Override public AType<MethodOverrideAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		MethodOverrideAttr::get_attr_type(self)
	}

	/// Inherited `final` `PinnedAttribute.keepLoaded()` (returns `true`): the single body lives in
	/// `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Inherited `IJadxAttribute.toAttrString()` default: `this.toString()` (MethodOverrideAttr.java
	/// does not override it). `toString()` renders `IMethodDetails` elements, which needs `cx`, and
	/// the input-API trait is cx-free, so core callers must use `Attr::to_attr_string_cx`.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (MethodOverrideAttr.java:54), which needs cx to render IMethodDetails elements; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for MethodOverrideAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `getClass().getName()` for the core attribute view (`Attr` supertrait). No identity hash:
/// TYPES.tsv equality `identity`, but `hashCode` is never called on this attribute.
impl JavaObject for MethodOverrideAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.MethodOverrideAttr"
	}
}
