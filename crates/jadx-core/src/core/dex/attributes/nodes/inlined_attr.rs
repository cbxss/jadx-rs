// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/InlinedAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::ClassId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class InlinedAttr implements IJadxAttribute`.
///
/// Stored as `AttrRef<InlinedAttr>` (TYPES.tsv: equality `identity`, no `equals` / `hashCode`
/// override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv: `inlineCls: ClassNode` (final, never null, root scope) -> `ClassId`.
pub struct InlinedAttr {
	inline_cls: ClassId,
}

impl InlinedAttr {
	/// Java `public InlinedAttr(ClassNode inlineCls)`. Single constructor, so the name is `new`.
	pub fn new(inline_cls: ClassId) -> InlinedAttr {
		InlinedAttr { inline_cls }
	}

	/// Java `public ClassNode getInlineCls()`.
	pub fn get_inline_cls(&self) -> ClassId {
		self.inline_cls
	}

	/// Java `public IJadxAttrType<InlinedAttr> getAttrType()`: `return AType.INLINED;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::INLINED
	}

	/// Java `public String toString()`: `"INLINED: " + inlineCls`.
	///
	/// `inlineCls.toString()` is `ClassNode.toString()` (`clsInfo.getFullName()`), which reads the
	/// root, so the class is rendered through the root-scope `ClassNode::to_jstring(root, id)`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("INLINED: ");
		let cls: JStr = ClassNode::to_jstring(&*cx.root, self.inline_cls);
		sb.append(&cls);
		sb.build()
	}
}

impl IJadxAttribute for InlinedAttr {
	/// Java `@Override public IJadxAttrType<InlinedAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		InlinedAttr::get_attr_type(self)
	}

	// JAVA: toAttrString() (IJadxAttribute.java:17-19) -> toString() is rendered with cx in
	// `impl Attr` below (PORTING resolved question 17a: core attributes never implement the
	// cx-free `to_attr_string`).
}

/// Java `Object.getClass()` for `InlinedAttr` (required by the core `Attr` view).
impl crate::java::JavaObject for InlinedAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.InlinedAttr"
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for InlinedAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
