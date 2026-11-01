// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/smali/InsnFormatterInfo.java

//! `public class InsnFormatterInfo`: the argument passed to `InsnFormatter.format`. It holds the
//! shared `SmaliCodeWriter`, the method being printed (`mth`, `@Nullable`), and the instruction
//! being formatted (`insn`, `@Nullable`).
//!
//! Value class (TYPES.tsv scope `value`, equality `identity`). Fields from OWNERSHIP.tsv:
//! `codeWriter` is `final` and never null (owned `SmaliCodeWriter`); `mth` and `insn` are
//! `@Nullable` (`Option`). `mth` is a `Shared` handle (identity interface with open implementors,
//! PORTING.md resolved question 9). `insn` is a borrow: `SmaliPrinter` gets each instruction as the
//! code reader's reused `&mut dyn InsnData` (ICodeReader.visitInstructions), which cannot become a
//! handle, so the struct is lifetime-generic and borrows the instruction for `'a`. The borrow is
//! `&mut` (not `&`) because `SmaliInsnFormat.format` calls `insn.decode()` (`fn decode(&mut self)`).

use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::exceptions::NULL_POINTER_EXCEPTION;
use jadx_java::jthrow;
use jadx_java::shared::Shared;

use crate::plugins::input::dex::smali::smali_code_writer::SmaliCodeWriter;

/// Java `public class InsnFormatterInfo`.
pub struct InsnFormatterInfo<'a> {
	/// Java `private final SmaliCodeWriter codeWriter`.
	code_writer: SmaliCodeWriter,
	/// Java `@Nullable private IMethodData mth`.
	mth: Option<Shared<dyn IMethodData>>,
	/// Java `@Nullable private InsnData insn`.
	insn: Option<&'a mut dyn InsnData>,
}

impl<'a> InsnFormatterInfo<'a> {
	/// Java `public InsnFormatterInfo(SmaliCodeWriter codeWriter, IMethodData mth)`.
	///
	/// `this.mth = Objects.requireNonNull(mth)`: the parameter is non-null in Rust (guide resolved
	/// question 3), so the check is unreachable. `insn` stays null (`None`).
	pub fn new_smali_code_writer_i_method_data(
		code_writer: SmaliCodeWriter,
		mth: Shared<dyn IMethodData>,
	) -> InsnFormatterInfo<'a> {
		// JAVA: Objects.requireNonNull(mth) unreachable — parameter is non-null in Rust
		InsnFormatterInfo { code_writer, mth: Some(mth), insn: None }
	}

	/// Java `public InsnFormatterInfo(SmaliCodeWriter codeWriter, InsnData insn)`.
	///
	/// `this.insn = Objects.requireNonNull(insn)`: unreachable for the same reason as the
	/// `IMethodData` constructor. `mth` stays null (`None`).
	pub fn new_smali_code_writer_insn_data(
		code_writer: SmaliCodeWriter,
		insn: &'a mut dyn InsnData,
	) -> InsnFormatterInfo<'a> {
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

	/// Port addition (no Java counterpart): moves the writer back out. Java callers keep their own
	/// reference to the shared `SmaliCodeWriter`; here the formatter owns it, so a caller that builds
	/// a short-lived `InsnFormatterInfo` around a borrowed instruction takes the writer back with this.
	pub fn into_code_writer(self) -> SmaliCodeWriter {
		self.code_writer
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
	pub fn get_insn(&self) -> &dyn InsnData {
		match &self.insn {
			Some(insn) => &**insn,
			None => jthrow!(NULL_POINTER_EXCEPTION, "Instruction not set for formatter"),
		}
	}

	/// Mutable twin of `getInsn()` (same null check): Java callers mutate the returned instruction
	/// (`SmaliInsnFormat.format` calls `insn.decode()`) through the same reference.
	pub fn get_insn_mut(&mut self) -> &mut dyn InsnData {
		match &mut self.insn {
			Some(insn) => &mut **insn,
			None => jthrow!(NULL_POINTER_EXCEPTION, "Instruction not set for formatter"),
		}
	}

	/// Java `public void setInsn(InsnData insn)`.
	///
	/// The parameter is never null in real Java code (`SmaliPrinter` passes each decoded
	/// instruction), so it is not `Option` (guide resolved question 3).
	pub fn set_insn(&mut self, insn: &'a mut dyn InsnData) {
		self.insn = Some(insn);
	}
}
