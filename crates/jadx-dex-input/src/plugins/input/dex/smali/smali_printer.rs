// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/smali/SmaliPrinter.java

//! `public class SmaliPrinter` (`// TODO: not finished` in Java): prints a dex method as smali
//! text for `DexMethodData.disassembleMethod()`. The class has only the static `printMethod`, so
//! the port is one free function (PORTING.md: Java `static` -> free function).
//!
//! Java shares one `SmaliCodeWriter` between this method and the `InsnFormatterInfo` it builds.
//! `InsnFormatterInfo` owns its writer in the port, so the writer is reached through
//! `formatter_info.get_code_writer_mut()` for every write, and the info is built first (its
//! constructor has no side effects, so the earlier construction is unobservable).
//!
//! `printMethod(DexMethodData mth)` takes the method as `Shared<dyn IMethodData>`: the
//! `InsnFormatterInfo` constructor needs that handle (identity interface, PORTING.md resolved
//! question 9), and every `IMethodData` handle in the port is `Shared`.

use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::access_flags_scope::AccessFlagsScope;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::dex::smali::insn_formatter_info::InsnFormatterInfo;
use crate::plugins::input::dex::smali::smali_code_writer::SmaliCodeWriter;
use crate::plugins::input::dex::smali::smali_insn_format::SmaliInsnFormat;

/// Java `public static String printMethod(DexMethodData mth)`.
pub fn print_method(mth: Shared<dyn IMethodData>) -> JStr {
	let mut formatter_info =
		InsnFormatterInfo::new_smali_code_writer_i_method_data(SmaliCodeWriter::new(), mth.clone());
	formatter_info.get_code_writer_mut().start_line_string(&JStr::from(".method "));
	let access_flags = mth.get().get_access_flags();
	formatter_info
		.get_code_writer_mut()
		.add_string(&access_flags::format(access_flags, AccessFlagsScope::METHOD));

	let method_ref_handle = mth.get().get_method_ref();
	let mut method_ref = method_ref_handle.get();
	method_ref.load();
	let code_writer = formatter_info.get_code_writer_mut();
	code_writer.add_string(&method_ref.get_name());
	code_writer
		.add_char(b'(' as u16)
		.add_args(method_ref.get_arg_types())
		.add_char(b')' as u16);
	code_writer.add_string(&method_ref.get_return_type());
	drop(method_ref);
	formatter_info.get_code_writer_mut().inc_indent();

	let code_reader = mth.get().get_code_reader();
	if let Some(code_reader) = code_reader {
		formatter_info.get_code_writer_mut().start_line_string(&JStr::from(".registers "));
		let mut reader = code_reader.get();
		let registers_count = reader.get_registers_count();
		formatter_info.get_code_writer_mut().add_int(registers_count);
		let insn_format = SmaliInsnFormat::get_instance();
		reader.visit_instructions(&mut |insn: &mut dyn InsnData| {
			formatter_info.get_code_writer_mut().start_line();
			// JAVA: formatterInfo.setInsn(insn) — `insn` is the reader's reused `&mut` instruction
			// object (ICodeReader.visitInstructions), but InsnFormatterInfo stores a
			// `Shared<dyn InsnData>` and a handle cannot be made from a borrow. Needs ICodeReader
			// to hand out shared instruction handles (cross-file gap, see guide_gaps).
			let insn_handle: Shared<dyn InsnData> = todo!(
				"SmaliPrinter.java:30: visitInstructions passes &mut dyn InsnData, InsnFormatterInfo.setInsn needs Shared<dyn InsnData>"
			);
			formatter_info.set_insn(insn_handle);
			insn_format.format_insn_formatter_info(&mut formatter_info);
		});
		formatter_info.get_code_writer_mut().dec_indent();
	}
	formatter_info.get_code_writer_mut().start_line_string(&JStr::from(".end method"));
	formatter_info.get_code_writer_mut().get_code()
}
