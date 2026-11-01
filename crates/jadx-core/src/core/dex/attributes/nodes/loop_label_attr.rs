// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/LoopLabelAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::ir::context::{Attr, Ctx};
use crate::ir::ids::LoopId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class LoopLabelAttr implements IJadxAttribute`.
///
/// One `private final LoopInfo loop` (OWNERSHIP.tsv: non-null, `attr` scope, body-held, so `LoopId`).
/// No superclass, so `keepLoaded()` is the interface default (`false`). Stored as
/// `AttrRef<LoopLabelAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode` override, so no
/// `PartialEq` is derived).
pub struct LoopLabelAttr {
	loop_: LoopId,
}

impl LoopLabelAttr {
	/// Java `public LoopLabelAttr(LoopInfo loop)`. Single constructor, so the name is `new`.
	pub fn new(loop_: LoopId) -> LoopLabelAttr {
		LoopLabelAttr { loop_ }
	}

	/// Java `public LoopInfo getLoop()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_loop(&self) -> LoopId {
		self.loop_
	}

	/// Java `public AType<LoopLabelAttr> getAttrType()`: `return AType.LOOP_LABEL;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::LOOP_LABEL
	}

	/// Java `public String toString()`: `"LOOP_LABEL: " + loop`.
	///
	/// `LoopInfo.toString()` renders `id`, `start` and `end` (`BlockNode`s), so it needs `cx`. The
	/// `LoopInfo` is a body-scope arena object addressed by `LoopId`, and its Java `toString()` is
	/// `LoopInfo::to_jstring(cx, id)`. The field is non-null, so no `null` branch is needed.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("LOOP_LABEL: ");
		sb.append(&LoopInfo::to_jstring(cx, self.loop_));
		sb.build()
	}
}

impl IJadxAttribute for LoopLabelAttr {
	/// Java `@Override public AType<LoopLabelAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		LoopLabelAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `this.toString()`, which this
	/// class overrides (`to_jstring`). That needs `cx` to render the `LoopInfo`, and the input-API
	/// trait method is cx-free, so core callers go through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"LoopLabelAttr.java:31: toString() renders LoopInfo.toString() (id, start, end), which needs cx; the cx-free IJadxAttribute.toAttrString() cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` → `this.toString()` with `cx`.
impl Attr for LoopLabelAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl crate::java::JavaObject for LoopLabelAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.LoopLabelAttr"
	}
}
