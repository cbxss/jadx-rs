// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/FieldInitInsnAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;

use crate::core::dex::attributes::a_type;
use crate::ir::context::Ctx;
// OWNERSHIP.tsv requires the detached, owned InsnTree here. PORTING.md specifies that
// shared IR type, but crate::ir does not yet define/export it; do not replace it with
// a body InsnId, which would become stale when the originating method unloads.
use crate::ir::{InsnTree, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Stored through AttrRef<FieldInitInsnAttr>; Java equality is reference identity.
pub struct FieldInitInsnAttr {
	mth: MethodId,
	insn: InsnTree,
}

impl FieldInitInsnAttr {
	/// Both requireNonNull checks are enforced by the non-Option parameter types.
	/// The instruction is supplied as the owned detached tree required by OWNERSHIP.tsv.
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

	pub fn to_jstring(&self, _cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("INIT{");
		let insn: JStr = todo!(
			"FieldInitInsnAttr.java:35: needs crate::ir::InsnTree and its context-aware Java instruction rendering API"
		);
		sb.append(&insn);
		sb.append_char('}' as u16);
		sb.build()
	}

	/// Inherited final PinnedAttribute.keepLoaded().
	pub fn keep_loaded(&self) -> bool {
		true
	}
}

// IJadxAttribute trait wiring is deferred: its input-API Rust module is not present,
// and Java's toAttrString() default calls the context-dependent toString() above.
// Do not guess a root-free rendering trait signature or duplicate the interface.
