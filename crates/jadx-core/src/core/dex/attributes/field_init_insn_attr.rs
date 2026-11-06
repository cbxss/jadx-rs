// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/FieldInitInsnAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::ir::context::{Attr, Ctx};
// OWNERSHIP.tsv: FieldInitInsnAttr.insn is `detached` -> owned `InsnTree` (PORTING.md "Object
// graph and ownership", resolved question 11f); do not replace it with a body InsnId, which would
// go stale when the originating method unloads.
use crate::ir::{InsnTree, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Java `public final class FieldInitInsnAttr extends PinnedAttribute`.
/// Stored through `AttrRef<FieldInitInsnAttr>`; Java equality is reference identity.
pub struct FieldInitInsnAttr {
	mth: MethodId,
	insn: InsnTree,
}

crate::java_object!(FieldInitInsnAttr, "jadx.core.dex.attributes.FieldInitInsnAttr");

impl FieldInitInsnAttr {
	/// Both `requireNonNull` checks are enforced by the non-Option parameter types
	/// (PORTING.md resolved question 3). The instruction is the owned detached tree
	/// required by OWNERSHIP.tsv.
	pub fn new(mth: MethodId, insn: InsnTree) -> Self {
		Self { mth, insn }
	}

	pub fn get_insn(&self) -> &InsnTree {
		&self.insn
	}

	pub fn get_insn_mth(&self) -> MethodId {
		self.mth
	}

	pub fn get_attr_type(&self) -> AttrTypeKey {
		a_type::FIELD_INIT_INSN.clone()
	}

	/// Java `toString()`: `"INIT{" + insn + '}'`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("INIT{");
		// JAVA: insn (InsnNode.toString) -> InsnTree::to_jstring (DIVERGENCES.md "InsnTree debug_string")
		sb.append(&self.insn.to_jstring(&*cx.root));
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IJadxAttribute for FieldInitInsnAttr {
	fn get_attr_type(&self) -> AttrTypeKey {
		FieldInitInsnAttr::get_attr_type(self)
	}

	/// Inherited `public final boolean keepLoaded()` (PinnedAttribute.java:5-7): the single body
	/// lives in `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	// IJadxAttribute.java:17-19 toAttrString() -> toString(): core attributes never implement the
	// cx-free `to_attr_string` (PORTING.md 17a); the text lives in `Attr::to_attr_string_cx` below.
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` → `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for FieldInitInsnAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		self.insn.trace(m);
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
