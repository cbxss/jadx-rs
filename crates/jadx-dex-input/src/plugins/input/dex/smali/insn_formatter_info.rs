// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/smali/InsnFormatterInfo.java

//! `public class InsnFormatterInfo`: the argument passed to `InsnFormatter.format`. It holds the
//! shared `SmaliCodeWriter`, the method being printed (`mth`, `@Nullable`), and the instruction
//! being formatted (`insn`, `@Nullable`).
//!
//! Value class (TYPES.tsv scope `value`, equality `identity`). Fields from OWNERSHIP.tsv:
//! `codeWriter` is `final` and never null (owned `SmaliCodeWriter`); `mth` and `insn` are
//! `@Nullable` (`Option`), held as `Shared` handles because `IMethodData` and `InsnData` are
//! identity interfaces with open implementors (PORTING.md resolved question 9).

use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::exceptions::NULL_POINTER_EXCEPTION;
use jadx_java::jthrow;
use jadx_java::shared::Shared;

use crate::plugins::input::dex::smali::smali_code_writer::SmaliCodeWriter;

/// Java `public class InsnFormatterInfo`.
pub struct InsnFormatterInfo {
	/// Java `private final SmaliCodeWriter codeWriter`.
	code_writer: SmaliCodeWriter,
	/// Java `@Nullable private IMethodData mth`.
	mth: Option<Shared<dyn IMethodData>>,
	/// Java `@Nullable private InsnData insn`.
	insn: Option<Shared<dyn InsnData>>,
}

impl InsnFormatterInfo {
	/// Java `public InsnFormatterInfo(SmaliCodeWriter codeWriter, IMethodData mth)`.
	///
	/// `this.mth = Objects.requireNonNull(mth)`: the parameter is non-null in Rust (guide resolved
	/// question 3), so the check is unreachable. `insn` stays null (`None`).
	pub fn new_smali_code_writer_i_method_data(
		code_writer: SmaliCodeWriter,
		mth: Shared<dyn IMethodData>,
	) -> InsnFormatterInfo {
		// JAVA: Objects.requireNonNull(mth) unreachable — parameter is non-null in Rust
		InsnFormatterInfo { code_writer, mth: Some(mth), insn: None }
	}

	/// Java `public InsnFormatterInfo(SmaliCodeWriter codeWriter, InsnData insn)`.
	///
	/// `this.insn = Objects.requireNonNull(insn)`: unreachable for the same reason as the
	/// `IMethodData` constructor. `mth` stays null (`None`).
	pub fn new_smali_code_writer_insn_data(
		code_writer: SmaliCodeWriter,
		insn: Shared<dyn InsnData>,
	) -> InsnFormatterInfo {
		// JAVA: Objects.requireNonNull(insn) unreachable — parameter is non-null in Rust
		InsnFormatterInfo { code_writer, mth: None, insn: Some(insn) }
	}

	/// Java `public SmaliCodeWriter getCodeWriter()`: read-only view of the writer.
	pub fn get_code_writer(&self) -> &SmaliCodeWriter {
		&self.code_writer
	}

	/// Mutable twin of `getCodeWriter()`: Java callers chain `add(..)` calls on the returned
	/// writer, which mutates it through the same reference.
	pub fn get_code_writer_mut(&mut self) -> &mut SmaliCodeWriter {
		&mut self.code_writer
	}

	/// Java `public void setMth(IMethodData mth)`.
	///
	/// The parameter is never null in real Java code (`SmaliPrinter` passes its non-null method),
	/// so it is not `Option` (guide resolved question 3).
	pub fn set_mth(&mut self, mth: Shared<dyn IMethodData>) {
		self.mth = Some(mth);
	}

	/// Java `public IMethodData getMth()`: returns the `@Nullable` field, so `None` when the
	/// formatter was built from an instruction. Returns a clone of the handle (aliased object).
	pub fn get_mth(&self) -> Option<Shared<dyn IMethodData>> {
		self.mth.clone()
	}

	/// Java `public InsnData getInsn()`: throws `NullPointerException` when `insn` is not set.
	pub fn get_insn(&self) -> Shared<dyn InsnData> {
		match &self.insn {
			Some(insn) => insn.clone(),
			None => jthrow!(NULL_POINTER_EXCEPTION, "Instruction not set for formatter"),
		}
	}

	/// Java `public void setInsn(InsnData insn)`.
	///
	/// The parameter is never null in real Java code (`SmaliPrinter` passes each decoded
	/// instruction), so it is not `Option` (guide resolved question 3).
	pub fn set_insn(&mut self, insn: Shared<dyn InsnData>) {
		self.insn = Some(insn);
	}
}
