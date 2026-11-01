// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/ICodeReader.java

use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_debug_info::IDebugInfo;
use crate::api::plugins::input::data::i_try::ITry;
use crate::api::plugins::input::insns::insn_data::InsnData;

/// Java `public interface ICodeReader`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`, empty Rust column; implementors `DexCodeReader`
/// (`jadx.plugins.input.dex.sections.DexCodeReader`) and `JavaCodeReader`
/// (`jadx.plugins.input.java.data.code.JavaCodeReader`, out of the Rust scope for v1).
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// Receivers are `&mut self`, not `&self`: `DexCodeReader` implements every getter by moving the
/// position of its shared `SectionReader` (`in.pos(..)`), so a getter mutates the reader. `copy`
/// is the exception: it builds a new reader from the current one and reads only.
///
/// Owned results (`copy`, `get_debug_info`, `get_tries`) are fresh objects per call in Java
/// (`DexCodeReader.getDebugInfo` builds a new `DebugInfo`, `getTries` a new `ArrayList`), and
/// `MethodNode.codeReader` is `Option<ICodeReader>` in OWNERSHIP.tsv, so they return owned boxes
/// (`Box<dyn ..>`) rather than shared handles.
pub trait ICodeReader {
	/// Java `ICodeReader copy()`: a new reader at the same position, for an independent walk over
	/// the same code.
	fn copy(&self) -> Box<dyn ICodeReader>;

	/// Java `void visitInstructions(Consumer<InsnData> insnConsumer)`: call the consumer for every
	/// instruction in code order.
	///
	/// The consumer is `&mut dyn FnMut(..)` (Java lambdas here mutate captured state, e.g.
	/// `InsnDecoder.process` fills an array). The argument is `&mut dyn InsnData`, not a shared
	/// handle: Java's `DexCodeReader.visitInstructions` reuses one `DexInsnData` object for every
	/// instruction and passes it to the consumer each time, and consumers call `decode()` on it
	/// (a mutation). The consumer must not keep the reference past the call; Java does not rely on
	/// that either, since the object is overwritten on the next instruction.
	fn visit_instructions(&mut self, insn_consumer: &mut dyn FnMut(&mut dyn InsnData));

	/// Java `int getRegistersCount()`: number of registers the method uses.
	fn get_registers_count(&mut self) -> i32;

	/// Java `int getArgsStartReg()`: first register holding an argument, or `-1` when the reader
	/// does not provide it (`DexCodeReader` always returns `-1`).
	fn get_args_start_reg(&mut self) -> i32;

	/// Java `int getUnitsCount()`: size of the instruction stream in 16-bit code units.
	fn get_units_count(&mut self) -> i32;

	/// Java `@Nullable IDebugInfo getDebugInfo()`: debug info for the method, or `None` when the
	/// method has none. Returns an owned object (see the trait doc).
	fn get_debug_info(&mut self) -> Option<Box<dyn IDebugInfo>>;

	/// Java `int getCodeOffset()`: current position of the reader in the underlying data.
	fn get_code_offset(&mut self) -> i32;

	/// Java `List<ITry> getTries()`: try/catch blocks of the method, in table order.
	///
	/// The list is a new `ArrayList` per call in Java, so it is owned. Elements are the
	/// identity-equality `ITry` interface, held as `Shared<dyn ITry>` (PORTING.md resolved question
	/// 9; see `ITry.rs`). The owned list uses `Vec`, following the OWNERSHIP.tsv mapping of owned
	/// interface lists (`DebugInfoParser.resultList` -> `Vec<ILocalVar>`).
	fn get_tries(&mut self) -> Vec<Shared<dyn ITry>>;
}
