// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/FieldInitInsnAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::ir::context::Ctx;
// OWNERSHIP.tsv: FieldInitInsnAttr.insn is `detached` -> owned `InsnTree` (PORTING.md "Object
// graph and ownership"). crate::ir does not define/export InsnTree yet; do not replace it with a
// body InsnId, which would go stale when the originating method unloads.
use crate::ir::{InsnTree, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Java `public final class FieldInitInsnAttr extends PinnedAttribute`.
/// Stored through `AttrRef<FieldInitInsnAttr>`; Java equality is reference identity.
pub struct FieldInitInsnAttr {
	mth: MethodId,
	insn: InsnTree,
}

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
	pub fn to_jstring(&self, _cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("INIT{");
		let insn: JStr = todo!(
			"FieldInitInsnAttr.java:35: InsnNode.toString() on the detached insn needs crate::ir::InsnTree (named by PORTING.md/OWNERSHIP.tsv but not defined in the v2.1 core) and its rendering API"
		);
		sb.append(&insn);
		sb.append_char('}' as u16);
		sb.build()
	}

	/// Inherited `public final boolean keepLoaded()` from PinnedAttribute.java:5-7.
	pub fn keep_loaded(&self) -> bool {
		true
	}
}

impl IJadxAttribute for FieldInitInsnAttr {
	fn get_attr_type(&self) -> AttrTypeKey {
		FieldInitInsnAttr::get_attr_type(self)
	}

	/// PinnedAttribute.java:5-7 (final override of IJadxAttribute.keepLoaded).
	fn keep_loaded(&self) -> bool {
		FieldInitInsnAttr::keep_loaded(self)
	}

	/// Inherited IJadxAttribute.java:17-19 delegates to FieldInitInsnAttr.toString().
	fn to_attr_string(&self) -> JStr {
		todo!(
			"FieldInitInsnAttr.java:34: IJadxAttribute.toAttrString() delegates to toString(), which renders the InsnTree (needs crate::ir::InsnTree rendering) and needs cx; the input-API trait method has no Ctx (needs a Ctx-bearing toAttrString contract)"
		)
	}
}
