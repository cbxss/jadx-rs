// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodOverrideAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::i_method_details::{MethodDetails, MethodDetailsKey};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::ids::MethodId;
use crate::ir::Shared;
use crate::java::object::JavaObject;
use std::sync::Arc;

use crate::java::util::HashSet;
use crate::java::fmt;
use crate::java::{JStr, JStrBuilder};

/// Java `public class MethodOverrideAttr extends PinnedAttribute`.
///
/// Fields per OWNERSHIP.tsv:
/// - `overrideList` is `List<IMethodDetails>` (final) -> `Vec<MethodDetails>` (ref-enum, not AttrId).
/// - `relatedMthNodes` is `SortedSet<MethodNode>` (not final, Java comparator order) ->
///   `Shared<Vec<MethodId>>`: the set is aliased between attributes of one override hierarchy
///   (Java `!=` on the sets becomes `Shared::ptr_eq`). The Vec holds unique entries kept sorted by
///   Java `MethodNode.compareTo` (`MethodNode::compare_to`, i.e. `mthInfo.compareTo`); insert
///   through `sorted_set_add_all` to keep the TreeSet invariant.
/// - `baseMethods` is `Set<IMethodDetails>` (final) -> `java_util::HashSet<MethodDetailsKey>`
///   (HASH_KEY_IDENTITY_JAVA: per-implementor Java equals/hashCode; the key carries the
///   `hashCode()` that `MethodNode`/`ClspMethod` read from `MethodInfo.hash`). Held as an
///   `Arc` (PORTING.md §32 D4): Java shares one set object between the attrs that
///   `OverrideMethodVisitor.applyOverrideAttr` builds and never mutates it after construction,
///   so the attrs share one immutable copy instead of one clone each.
///
/// Stored as `AttrRef<MethodOverrideAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
pub struct MethodOverrideAttr {
	override_list: Vec<MethodDetails>,
	related_mth_nodes: Shared<Vec<MethodId>>,
	base_methods: Arc<HashSet<MethodDetailsKey>>,
}

/// Java `TreeSet<MethodNode>.addAll(items)` (natural order, `MethodNode.compareTo`): each item is
/// inserted at its binary-search position unless an entry already compares equal (TreeSet keeps the
/// existing element in that case).
pub fn sorted_set_add_all(root: &RootNode, set: &mut Vec<MethodId>, items: impl IntoIterator<Item = MethodId>) {
	for item in items {
		match set.binary_search_by(|probe| MethodNode::compare_to(root, *probe, item)) {
			Ok(_) => {}
			Err(pos) => set.insert(pos, item),
		}
	}
}

impl MethodOverrideAttr {
	/// Java `public MethodOverrideAttr(List<IMethodDetails> overrideList, SortedSet<MethodNode>
	/// relatedMthNodes, Set<IMethodDetails> baseMethods)`. Single constructor, so the name is `new`.
	pub fn new(
		override_list: Vec<MethodDetails>,
		related_mth_nodes: Shared<Vec<MethodId>>,
		base_methods: Arc<HashSet<MethodDetailsKey>>,
	) -> MethodOverrideAttr {
		MethodOverrideAttr { override_list, related_mth_nodes, base_methods }
	}

	/// Java `public List<IMethodDetails> getOverrideList()`: the internal list (live view), returned
	/// by reference (PORTING.md "getter returning an internal list").
	pub fn get_override_list(&self) -> &[MethodDetails] {
		&self.override_list
	}

	/// Java `public SortedSet<MethodNode> getRelatedMthNodes()`: the internal set; returns a clone
	/// of the handle so the set stays aliased (Java reference semantics).
	pub fn get_related_mth_nodes(&self) -> Shared<Vec<MethodId>> {
		self.related_mth_nodes.clone()
	}

	/// Java `public Set<IMethodDetails> getBaseMethods()`: the internal set, returned by reference.
	pub fn get_base_methods(&self) -> &HashSet<MethodDetailsKey> {
		&self.base_methods
	}

	/// The shared set object itself (PORTING.md §32 D4; Java passes the same reference on).
	pub fn get_base_methods_shared(&self) -> Arc<HashSet<MethodDetailsKey>> {
		self.base_methods.clone()
	}

	/// Java `public void setRelatedMthNodes(SortedSet<MethodNode> relatedMthNodes)`.
	pub fn set_related_mth_nodes(&mut self, related_mth_nodes: Shared<Vec<MethodId>>) {
		self.related_mth_nodes = related_mth_nodes;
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
		sb.append(&fmt::collection_to_string(self.get_base_methods().iter(), |mth: &MethodDetailsKey| {
			mth.details().java_to_string(cx)
		}));
		sb.build()
	}
}

/// toString tier (PORTING.md resolved question 11): elements are `IMethodDetails`, whose
/// `toString()` reads the root / body, so this is the cx tier.
impl JavaToString for MethodOverrideAttr {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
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

	// JAVA: toAttrString() is not overridden; per PORTING.md rule 17a core attributes never
	// implement the cx-free `to_attr_string` (default `object_to_string`). The Java
	// `toAttrString()` -> `toString()` text lives in `impl Attr` (`to_attr_string_cx`).
}

/// Core attribute view (`ir/context.rs` `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for MethodOverrideAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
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
