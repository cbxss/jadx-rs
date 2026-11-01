// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/FieldInitInsnAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::ir::context::{Attr, Ctx};
// OWNERSHIP.tsv: FieldInitInsnAttr.insn is `detached` -> owned `InsnTree` (PORTING.md "Object
// graph and ownership"). crate::ir still does not define/export InsnTree under v2.2 (ir/mod.rs,
// ir/context.rs, ir/ids.rs have no such item; it is not in TYPES.tsv); do not replace it with a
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
			"FieldInitInsnAttr.java:35: InsnNode.toString() on the detached insn needs crate::ir::InsnTree (OWNERSHIP.tsv type; not defined in crate::ir and not in TYPES.tsv under v2.2) and its owned-tree rendering API (InsnNode.toString = baseString + attributesString, which needs cx)"
		);
		sb.append(&insn);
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

	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to FieldInitInsnAttr.toString()
	/// (FieldInitInsnAttr.java:33-36). The input-API trait is cx-free and toString needs cx, so core
	/// rendering goes through `Attr::to_attr_string_cx` below (context.rs v2.2 contract).
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (FieldInitInsnAttr.java:34), which needs cx to render the InsnTree; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` → `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for FieldInitInsnAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
