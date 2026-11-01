// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodReplaceAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::MethodId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class MethodReplaceAttr extends PinnedAttribute`.
///
/// Stored as `AttrRef<MethodReplaceAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv (`final`):
/// - `replaceMth: MethodNode` (root scope) -> `MethodId`.
pub struct MethodReplaceAttr {
	replace_mth: MethodId,
}

impl MethodReplaceAttr {
	/// Java `public MethodReplaceAttr(MethodNode replaceMth)`. Single constructor, so the name is `new`.
	pub fn new(replace_mth: MethodId) -> MethodReplaceAttr {
		MethodReplaceAttr { replace_mth }
	}

	/// Java `public MethodNode getReplaceMth()`: returns the root-scope node by ID.
	pub fn get_replace_mth(&self) -> MethodId {
		self.replace_mth
	}

	/// Java `public AType<MethodReplaceAttr> getAttrType()`: `return AType.METHOD_REPLACE;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::METHOD_REPLACE
	}

	/// Java `public String toString()`: `"REPLACED_BY: " + replaceMth`.
	///
	/// `replaceMth.toString()` is `MethodNode.toString()` (`parentClass + "." + name + "(" + argTypes
	/// + "):" + retType`), which reads the root, so it is rendered through the root-scope
	/// `MethodNode::to_jstring(root, id)`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("REPLACED_BY: ");
		let mth: JStr = MethodNode::to_jstring(&*cx.root, self.replace_mth);
		sb.append(&mth);
		sb.build()
	}
}

impl IJadxAttribute for MethodReplaceAttr {
	/// Java `@Override public AType<MethodReplaceAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		MethodReplaceAttr::get_attr_type(self)
	}

	/// Inherited `public final boolean keepLoaded()` (PinnedAttribute.java:5-7): the single body
	/// lives in `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to MethodReplaceAttr.toString()
	/// (MethodReplaceAttr.java:33-35), which needs cx to render the replacing MethodNode. The
	/// input-API trait is cx-free, so core rendering goes through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (MethodReplaceAttr.java:34), which needs cx to render the replacing MethodNode; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

impl crate::java::JavaObject for MethodReplaceAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.MethodReplaceAttr"
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for MethodReplaceAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
