// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodBridgeAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::MethodId;
use crate::java::object::JavaObject;
use crate::java::{JStr, JStrBuilder};

/// Java `public class MethodBridgeAttr extends PinnedAttribute`.
///
/// Stored as `AttrRef<MethodBridgeAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv (`final`):
/// - `bridgeMth: MethodNode` (root scope) -> `MethodId`.
pub struct MethodBridgeAttr {
	bridge_mth: MethodId,
}

impl MethodBridgeAttr {
	/// Java `public MethodBridgeAttr(MethodNode bridgeMth)`. Single constructor, so the name is `new`.
	pub fn new(bridge_mth: MethodId) -> MethodBridgeAttr {
		MethodBridgeAttr { bridge_mth }
	}

	/// Java `public MethodNode getBridgeMth()`: returns the root-scope node by ID.
	pub fn get_bridge_mth(&self) -> MethodId {
		self.bridge_mth
	}

	/// Java `public AType<MethodBridgeAttr> getAttrType()`: `return AType.BRIDGED_BY;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::BRIDGED_BY
	}

	/// Java `public String toString()`: `"BRIDGED_BY: " + bridgeMth`.
	///
	/// `bridgeMth.toString()` is `MethodNode.toString()` (`parentClass + "." + name + "(" + argTypes
	/// + "):" + retType`), which reads the root, so it is rendered through the root-scope
	/// `MethodNode::to_jstring(root, id)`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("BRIDGED_BY: ");
		let mth: JStr = MethodNode::to_jstring(&*cx.root, self.bridge_mth);
		sb.append(&mth);
		sb.build()
	}
}

impl IJadxAttribute for MethodBridgeAttr {
	/// Java `@Override public AType<MethodBridgeAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		MethodBridgeAttr::get_attr_type(self)
	}

	/// Inherited `public final boolean keepLoaded()` (PinnedAttribute.java:5-7): the single body
	/// lives in `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to MethodBridgeAttr.toString()
	/// (MethodBridgeAttr.java:25-27), which needs cx to render the bridge MethodNode. The input-API
	/// trait is cx-free, so core rendering goes through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (MethodBridgeAttr.java:26), which needs cx to render the bridge MethodNode; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for MethodBridgeAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `getClass().getName()` for the core attribute view (no identity hash: `hashCode` is never
/// called on this attribute).
impl JavaObject for MethodBridgeAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.MethodBridgeAttr"
	}
}
