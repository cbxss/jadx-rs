// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/ForceReturnAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::ids::{ArgId, InsnId};
use crate::java::{JStr, JStrBuilder};

/// Java `public class ForceReturnAttr implements IJadxAttribute`.
///
/// One `private final InsnNode returnInsn` (OWNERSHIP.tsv: non-null, body scope, so `InsnId`). No
/// superclass, so `keepLoaded()` is the interface default (`false`). Stored as
/// `AttrRef<ForceReturnAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode` override, so
/// no `PartialEq` is derived).
pub struct ForceReturnAttr {
	return_insn: InsnId,
}

crate::java_object!(ForceReturnAttr, "jadx.core.dex.attributes.nodes.ForceReturnAttr");

impl ForceReturnAttr {
	/// Java `public ForceReturnAttr(InsnNode retInsn)`. Single constructor, so the name is `new`.
	pub fn new(ret_insn: InsnId) -> ForceReturnAttr {
		ForceReturnAttr {
			return_insn: ret_insn,
		}
	}

	/// Java `public InsnNode getReturnInsn()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_return_insn(&self) -> InsnId {
		self.return_insn
	}

	/// Java `public AType<ForceReturnAttr> getAttrType()`: `return AType.FORCE_RETURN;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::FORCE_RETURN
	}

	/// Java `public String toString()`: `"FORCE_RETURN " + Utils.listToString(returnInsn.getArguments())`.
	///
	/// Takes `cx` because the arguments of `returnInsn` are body-scope `InsnArg`s that render
	/// themselves. `Utils.listToString(Iterable<?>)` is `listToString(objects, ", ")` with
	/// `Objects::toString`, so each argument uses its `java_to_string(cx)`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("FORCE_RETURN ");
		let args: &[ArgId] = InsnNode::get_arguments(cx, self.return_insn);
		sb.append(&utils::list_to_string_iterable_string_function(
			args,
			&JStr::from(", "),
			|e: &ArgId| e.java_to_string(cx),
		));
		sb.build()
	}
}

impl IJadxAttribute for ForceReturnAttr {
	/// Java `@Override public AType<ForceReturnAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		ForceReturnAttr::get_attr_type(self)
	}

	// JAVA: toAttrString() is the inherited IJadxAttribute default (`return this.toString();`).
	// PORTING.md rule 17a: core attributes never override the cx-free `to_attr_string`; the
	// cx-aware text (this class's `toString()`) lives in `impl Attr::to_attr_string_cx` below.
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` → `this.toString()` with `cx`.
impl Attr for ForceReturnAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		self.return_insn.trace(m);
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
