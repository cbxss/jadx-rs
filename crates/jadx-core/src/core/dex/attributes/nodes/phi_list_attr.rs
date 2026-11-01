// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/PhiListAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::InsnId;
use crate::java::object::JavaObject;
use crate::java::{JStr, JStrBuilder};

/// Java `public class PhiListAttr implements IJadxAttribute`.
///
/// Attribute object (TYPES.tsv scope `attr`, Rust `AttrRef<PhiListAttr>`, identity equality):
/// stored in `AttributeStorage` as an `AttrRef` handle, so no `PartialEq` is derived.
///
/// Field per OWNERSHIP.tsv: `PhiListAttr.list` is `List<PhiInsn>` (final, `ArrayList`, body scope)
/// -> `Vec<InsnId>`. `PhiInsn` is a body-scope arena object, so the list holds its IDs.
pub struct PhiListAttr {
	list: Vec<InsnId>,
}

impl PhiListAttr {
	/// Java implicit default constructor. `private final List<PhiInsn> list = new ArrayList<>();`
	pub fn new() -> PhiListAttr {
		PhiListAttr { list: Vec::new() }
	}

	/// Java `public List<PhiInsn> getList()`: the internal list (live view), returned by reference
	/// (PORTING.md "getter returning an internal list").
	pub fn get_list(&self) -> &[InsnId] {
		&self.list
	}

	/// Mutable twin of `getList()` for callers that mutate the Java list it returns
	/// (PORTING.md resolved question 1).
	pub fn get_list_mut(&mut self) -> &mut Vec<InsnId> {
		&mut self.list
	}

	/// Java `public AType<PhiListAttr> getAttrType()`: `return AType.PHI_LIST;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::PHI_LIST
	}

	/// Java `@Override public String toString()`.
	///
	/// `PhiInsn.getResult()` is `InsnNode.get_result` (body-scope, needs `cx`). `RegisterArg.getRegNum()`
	/// reads the result arg through `cx`. `sb.append(phiInsn)` renders the `PhiInsn` through
	/// `PhiInsn::to_jstring(cx, id)`, which needs `cx` as well.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("PHI:");
		for &phi_insn in &self.list {
			if let Some(res_arg) = InsnNode::get_result(cx, phi_insn) {
				sb.append_str(" r");
				sb.append_str(&RegisterArg::get_reg_num(cx, res_arg).to_string());
			}
		}
		for &phi_insn in &self.list {
			sb.append_char('\n' as u16);
			sb.append_str("  ");
			sb.append(&PhiInsn::to_jstring(cx, phi_insn));
		}
		sb.build()
	}
}

impl IJadxAttribute for PhiListAttr {
	/// Java `@Override public AType<PhiListAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		PhiListAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `toString()`
	/// (PhiListAttr.java:23-38), which needs `cx` to render the `PhiInsn`s. The input-API trait is
	/// cx-free, so core callers must use `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java: toAttrString() delegates to toString() (PhiListAttr.java:24), which needs cx to render the PhiInsns; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for PhiListAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `getClass().getName()` for the core attribute view (no identity hash: `hashCode` is never
/// called on this attribute).
impl JavaObject for PhiListAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.PhiListAttr"
	}
}
