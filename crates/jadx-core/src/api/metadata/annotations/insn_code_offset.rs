// Ported from jadx-core/src/main/java/jadx/api/metadata/annotations/InsnCodeOffset.java

use crate::api::i_code_writer::ICodeWriter;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::context::Ctx;
use crate::ir::{InsnId, Shared};
use crate::java::{JStr, JStrBuilder};

/// Java `public class InsnCodeOffset implements ICodeAnnotation`.
///
/// Value scope with identity equality (TYPES.tsv). The only Java field is `private final int
/// offset`, so this is a plain struct. Stored as an annotation it is a `Shared<dyn ICodeAnnotation>`
/// (PORTING.md rule 9), which the `attach` functions build.
pub struct InsnCodeOffset {
	offset: i32,
}

impl InsnCodeOffset {
	/// Java `public static void attach(ICodeWriter code, InsnNode insn)`.
	/// `insn` is `Option` because Java callers pass a null insn (e.g. `RegionGen` passes
	/// `BlockUtils.getLastInsn(..)`, which is null for an empty block).
	pub fn attach_i_code_writer_insn_node(cx: &Ctx<'_>, code: &Shared<dyn ICodeWriter>, insn: Option<InsnId>) {
		let Some(insn) = insn else {
			return;
		};
		if code.get().is_metadata_supported() {
			if let Some(ann) = Self::from(cx, insn) {
				code.get().attach_line_annotation(Shared::new(ann).upcast(|a| a as _));
			}
		}
	}

	/// Java `public static void attach(ICodeWriter code, int offset)`.
	pub fn attach_i_code_writer_int(code: &Shared<dyn ICodeWriter>, offset: i32) {
		if offset >= 0 && code.get().is_metadata_supported() {
			code.get().attach_line_annotation(Shared::new(InsnCodeOffset::new(offset)).upcast(|a| a as _));
		}
	}

	/// Java `@Nullable public static InsnCodeOffset from(InsnNode insn)`.
	pub fn from(cx: &Ctx<'_>, insn: InsnId) -> Option<InsnCodeOffset> {
		let offset = InsnNode::get_offset(cx, insn);
		if offset < 0 {
			return None;
		}
		Some(InsnCodeOffset::new(offset))
	}

	/// Java `public InsnCodeOffset(int offset)`.
	pub fn new(offset: i32) -> InsnCodeOffset {
		InsnCodeOffset { offset }
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset
	}

	/// Java `toString()`: `"offset=" + offset`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("offset=");
		sb.append_str(&self.offset.to_string());
		sb.build()
	}
}

impl ICodeAnnotation for InsnCodeOffset {
	/// Java `getAnnType()`.
	fn get_ann_type(&self) -> AnnType {
		AnnType::OFFSET
	}

	/// Java `getClass().getName()`.
	fn java_class_name(&self) -> &'static str {
		"jadx.api.metadata.annotations.InsnCodeOffset"
	}
}

crate::java_to_string_no_cx!(InsnCodeOffset);
