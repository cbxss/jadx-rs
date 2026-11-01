// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/ExcSplitCrossAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::ids::BlockId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class ExcSplitCrossAttr implements IJadxAttribute`.
///
/// Set on the synthetic node that BlockExceptionHandler creates at the bottom of certain try
/// regions; keeps a reference to the original path cross of that region's bottom.
///
/// One `private final BlockNode originalPathCross` (OWNERSHIP.tsv: non-null, `attr` owner scope,
/// `body` ref scope, so `BlockId`). No superclass, so `keepLoaded()` is the interface default
/// (`false`). Stored as `AttrRef<ExcSplitCrossAttr>` (TYPES.tsv: equality `identity`, no
/// `equals`/`hashCode` override, so no `PartialEq` is derived).
pub struct ExcSplitCrossAttr {
	original_path_cross: BlockId,
}

impl ExcSplitCrossAttr {
	/// Java `public ExcSplitCrossAttr(BlockNode originalPathCross)`. Single constructor, so the
	/// name is `new`.
	pub fn new(original_path_cross: BlockId) -> ExcSplitCrossAttr {
		ExcSplitCrossAttr { original_path_cross }
	}

	/// Java `public BlockNode getOriginalPathCross()`. The body-scope object is returned as its ID
	/// (`Copy`).
	pub fn get_original_path_cross(&self) -> BlockId {
		self.original_path_cross
	}

	/// Java `public IJadxAttrType<? extends IJadxAttribute> getAttrType()`:
	/// `return AType.EXC_SPLIT_CROSS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::EXC_SPLIT_CROSS
	}

	/// Java `public String toString()`: `"ExcSplitCross -> " + originalPathCross.toString()`.
	///
	/// Takes `cx` because `BlockNode.toString()` (`"B:" + cid + ':' + InsnUtils.formatOffset(startOffset)`)
	/// reads body-scope data, so the block is rendered through its `cx`-taking
	/// `BlockNode::to_jstring(cx, id)`. The field is non-null, so no `null` branch is needed.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ExcSplitCross -> ");
		sb.append(&BlockNode::to_jstring(cx, self.original_path_cross));
		sb.build()
	}
}

impl IJadxAttribute for ExcSplitCrossAttr {
	/// Java `@Override public IJadxAttrType<? extends IJadxAttribute> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		ExcSplitCrossAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `this.toString()`, which this
	/// class overrides (`to_jstring`). That needs `cx` to render the block, and the input-API trait
	/// method is cx-free, so core callers go through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"ExcSplitCrossAttr.java:32: toString() renders originalPathCross through BlockNode.toString(), which needs cx; the cx-free IJadxAttribute.toAttrString() cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Java `Object.getClass()` for `ExcSplitCrossAttr` (required by the core `Attr` view).
crate::java_object!(ExcSplitCrossAttr, "jadx.core.dex.attributes.nodes.ExcSplitCrossAttr");

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` -> `this.toString()` with `cx`.
impl Attr for ExcSplitCrossAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
