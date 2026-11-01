// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/TmpEdgeAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::ids::BlockId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class TmpEdgeAttr implements IJadxAttribute`.
///
/// One `private final BlockNode block` (OWNERSHIP.tsv: non-null, owner scope `attr`, ref scope
/// `body`, so `BlockId`). No superclass, so `keepLoaded()` is the interface default (`false`).
/// Stored as `AttrRef<TmpEdgeAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode`
/// override, so no `PartialEq` is derived).
pub struct TmpEdgeAttr {
	block: BlockId,
}

impl TmpEdgeAttr {
	/// Java `public TmpEdgeAttr(BlockNode block)`. Single constructor, so the name is `new`.
	pub fn new(block: BlockId) -> TmpEdgeAttr {
		TmpEdgeAttr { block }
	}

	/// Java `public BlockNode getBlock()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_block(&self) -> BlockId {
		self.block
	}

	/// Java `public AType<...> getAttrType()` (`IJadxAttrType<? extends IJadxAttribute>`):
	/// `return AType.TMP_EDGE;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::TMP_EDGE
	}

	/// Java `public String toString()`: `"TMP_EDGE: " + block`.
	///
	/// Takes `cx` because `BlockNode.toString()` (`"B:" + cid + ':' + InsnUtils.formatOffset(startOffset)`)
	/// reads body-scope data, so the block is rendered through its `cx`-taking
	/// `BlockNode::to_jstring(cx, id)`. The string concatenation is the same as in Java.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("TMP_EDGE: ");
		sb.append(&BlockNode::to_jstring(cx, self.block));
		sb.build()
	}
}

impl IJadxAttribute for TmpEdgeAttr {
	/// Java `@Override public IJadxAttrType<? extends IJadxAttribute> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		TmpEdgeAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `this.toString()`, which this
	/// class overrides (`to_jstring`). That needs `cx` to render the block, and the input-API trait
	/// method is cx-free, so core callers go through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"TmpEdgeAttr.java:26: toString() renders block through BlockNode.toString(), which needs cx; the cx-free IJadxAttribute.toAttrString() cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` -> `this.toString()` with `cx`.
impl Attr for TmpEdgeAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// Java `getClass()` identity (required by `Attr`).
impl crate::java::JavaObject for TmpEdgeAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.TmpEdgeAttr"
	}
}
