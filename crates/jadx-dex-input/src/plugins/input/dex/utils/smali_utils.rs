// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/SmaliUtils.java

//! `public class SmaliUtils` (static utility, no instances).
//!
//! `LOG` (`LoggerFactory.getLogger(SmaliUtils.class)`) → `tracing::error!` with the same text
//! (PORTING.md "External libraries": slf4j → tracing).

use jadx_core::core::utils::utils::get_stack_trace_throwable;
use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::access_flags_scope::AccessFlagsScope;
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_seq_consumer::ISeqConsumer;
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_reader::DexReader;
use crate::plugins::input::dex::sections::annotations::annotations_parser::AnnotationsParser;
use crate::plugins::input::dex::sections::dex_class_data::DexClassData;
use crate::plugins::input::dex::sections::section_reader::SectionReader;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::fmt;

/// Field consumer for the `.class` listing: fields are not printed (see `get_smali_code`).
struct SkipFields;

impl ISeqConsumer<Shared<dyn IFieldData>> for SkipFields {
	fn accept(&mut self, _t: Shared<dyn IFieldData>) {}
}

/// Method consumer for the `.class` listing: appends each method's baksmali-style text.
struct PrintMethods<'a> {
	string_writer: &'a mut JStrBuilder,
}

impl ISeqConsumer<Shared<dyn IMethodData>> for PrintMethods<'_> {
	fn accept(&mut self, mth: Shared<dyn IMethodData>) {
		let code = print_method(&mth);
		self.string_writer.append_str("\n");
		self.string_writer.append_str(&code);
		self.string_writer.append_str("\n");
	}
}

/// Baksmali substitute (DIVERGENCE, see `get_smali_code`): one method as smali text. Header as
/// in jadx's `SmaliPrinter.printMethod`; every instruction is printed with its dex mnemonic
/// (`DexInsnMnemonics`, the smali opcode names) and resolved operands, as baksmali does.
/// jadx's own `SmaliInsnFormat` is unfinished (`// TODO: complete list`) and prints most
/// instructions as `# <OPCODE> (?0x..)` with unresolved reference ids, so it is not used here.
fn print_method(mth: &Shared<dyn IMethodData>) -> String {
	let mut out = String::new();
	out.push_str(".method ");
	out.push_str(&access_flags::format(mth.get_ref().get_access_flags(), AccessFlagsScope::METHOD).to_string());
	{
		let method_ref_handle = mth.get_ref().get_method_ref();
		let mut method_ref = method_ref_handle.get();
		method_ref.load();
		out.push_str(&method_ref.get_name().to_string());
		out.push('(');
		for arg in method_ref.get_arg_types() {
			out.push_str(&arg.to_string());
		}
		out.push(')');
		out.push_str(&method_ref.get_return_type().map_or_else(|| "null".to_string(), |t| t.to_string()));
	}
	let code_reader = mth.get_ref().get_code_reader();
	if let Some(code_reader) = code_reader {
		let mut reader = code_reader.get();
		let registers_count = reader.get_registers_count();
		out.push_str("\n    .registers ");
		out.push_str(&registers_count.to_string());
		reader.visit_instructions(&mut |insn: &mut dyn InsnData| {
			out.push_str("\n    ");
			format_insn(&mut out, insn);
		});
	}
	out.push_str("\n.end method");
	out
}

/// One instruction in baksmali form: `<mnemonic> <regs>[, <operand>]`.
fn format_insn(out: &mut String, insn: &mut dyn InsnData) {
	insn.decode();
	let opcode = insn.get_opcode();
	match opcode {
		Opcode::UNKNOWN => {
			out.push_str("# unknown opcode (0x");
			out.push_str(&fmt::int_to_hex_string(insn.get_raw_opcode_unit()));
			out.push(')');
			return;
		}
		Opcode::FILL_ARRAY_DATA_PAYLOAD | Opcode::PACKED_SWITCH_PAYLOAD | Opcode::SPARSE_SWITCH_PAYLOAD => {
			out.push_str("# ");
			out.push_str(&opcode.to_jstring().to_string());
			return;
		}
		_ => {}
	}
	let mnemonic = insn.get_opcode_mnemonic().to_string();
	out.push_str(&mnemonic);
	let regs_count = insn.get_regs_count();
	let braced = mnemonic.starts_with("invoke-") || mnemonic.starts_with("filled-new-array");
	let mut has_operand = false;
	if braced {
		out.push_str(" {");
		if mnemonic.ends_with("/range") {
			if regs_count > 0 {
				out.push_str(&format!("v{} .. v{}", insn.get_reg(0), insn.get_reg(regs_count - 1)));
			}
		} else {
			for i in 0..regs_count {
				if i != 0 {
					out.push_str(", ");
				}
				out.push_str(&format!("v{}", insn.get_reg(i)));
			}
		}
		out.push('}');
		has_operand = true;
	} else {
		for i in 0..regs_count {
			out.push_str(if has_operand { ", " } else { " " });
			out.push_str(&format!("v{}", insn.get_reg(i)));
			has_operand = true;
		}
	}
	let sep = if has_operand { ", " } else { " " };
	match insn.get_index_type() {
		InsnIndexType::TYPE_REF => {
			out.push_str(sep);
			out.push_str(&insn.get_index_as_type().to_string());
		}
		InsnIndexType::STRING_REF => {
			out.push_str(sep);
			out.push('"');
			escape_string(out, &insn.get_index_as_string().to_string());
			out.push('"');
		}
		InsnIndexType::FIELD_REF => {
			let field_ref = insn.get_index_as_field();
			let f = field_ref.get();
			out.push_str(sep);
			out.push_str(&format!("{}->{}:{}", f.get_parent_class_type(), f.get_name(), f.get_type()));
		}
		InsnIndexType::METHOD_REF => {
			out.push_str(sep);
			{
				let method_ref = insn.get_index_as_method();
				let mut m = method_ref.get();
				m.load();
				out.push_str(&format!("{}->{}", m.get_parent_class_type(), m.get_name()));
				push_proto(out, m.get_arg_types(), m.get_return_type().as_ref());
			}
			if matches!(opcode, Opcode::INVOKE_POLYMORPHIC | Opcode::INVOKE_POLYMORPHIC_RANGE) {
				let proto = insn.get_index_as_proto(insn.get_target()).expect("NPE: insn.getIndexAsProto() returned null");
				out.push_str(", ");
				push_proto(out, proto.get_arg_types(), proto.get_return_type().as_ref());
			}
		}
		InsnIndexType::CALL_SITE => {
			out.push_str(sep);
			out.push_str(&format!("call_site_{}", insn.get_index()));
		}
		InsnIndexType::NONE => {
			if mnemonic.starts_with("goto")
				|| mnemonic.starts_with("if-")
				|| mnemonic == "packed-switch"
				|| mnemonic == "sparse-switch"
				|| mnemonic == "fill-array-data"
			{
				out.push_str(sep);
				out.push_str(":addr_");
				out.push_str(&fmt::int_to_hex_string(insn.get_target()));
			} else if mnemonic.starts_with("const") || mnemonic.contains("/lit") {
				out.push_str(sep);
				let literal = insn.get_literal();
				if literal < 0 {
					out.push_str("-0x");
					out.push_str(&fmt::long_to_hex_string(literal.wrapping_neg()));
				} else {
					out.push_str("0x");
					out.push_str(&fmt::long_to_hex_string(literal));
				}
			}
		}
	}
}

fn push_proto(out: &mut String, arg_types: &[JStr], return_type: Option<&JStr>) {
	out.push('(');
	for arg in arg_types {
		out.push_str(&arg.to_string());
	}
	out.push(')');
	out.push_str(&return_type.map_or_else(|| "null".to_string(), |t| t.to_string()));
}

/// Smali string literal escaping (baksmali `StringUtils.writeEscapedString`).
fn escape_string(out: &mut String, s: &str) {
	for c in s.chars() {
		match c {
			'\n' => out.push_str("\\n"),
			'\r' => out.push_str("\\r"),
			'\t' => out.push_str("\\t"),
			'\'' => out.push_str("\\'"),
			'"' => out.push_str("\\\""),
			'\\' => out.push_str("\\\\"),
			c if (c as u32) < 0x20 || (c as u32) >= 0x7f => {
				let mut buf = [0u16; 2];
				for unit in c.encode_utf16(&mut buf) {
					out.push_str(&format!("\\u{:04x}", unit));
				}
			}
			c => out.push(c),
		}
	}
}

/// `public static String getSmaliCode(byte[] dexBuf, int clsDefOffset)`.
///
/// Java:
/// ```text
/// StringWriter stringWriter = new StringWriter();
/// try {
///     DexBackedDexFile dexFile = new DexBackedDexFile(null, dexBuf);
///     DexBackedClassDef dexBackedClassDef = new DexBackedClassDef(dexFile, clsDefOffset, 0);
///     ClassDefinition classDefinition = new ClassDefinition(new BaksmaliOptions(), dexBackedClassDef);
///     classDefinition.writeTo(new BaksmaliWriter(stringWriter));
/// } catch (Exception e) {
///     LOG.error("Error generating smali", e);
///     stringWriter.append("Error generating smali code: ");
///     stringWriter.append(e.getMessage());
///     stringWriter.append(System.lineSeparator());
///     e.printStackTrace(new PrintWriter(stringWriter, true));
/// }
/// return stringWriter.toString();
/// ```
///
/// DIVERGENCE (PORTING.md "External libraries" baksmali row; DIVERGENCES.md
/// `SmaliUtils.getSmaliCode`): baksmali is replaced by a local baksmali-style printer
/// (`print_method` / `format_insn` / `push_proto` / `escape_string`; no Java counterpart) over
/// the dex-input readers. jadx's own `SmaliPrinter` is not used here: its `SmaliInsnFormat`
/// is unfinished in Java (15 opcodes) and its `method()` prints the unloaded ref's hex id;
/// it is still used by `DexMethodData.disassembleMethod`. The `try` body reads the class def at `clsDefOffset` from a `DexReader`
/// over `dexBuf` (header at offset 0, as `new DexBackedDexFile(null, dexBuf)`), writes a
/// `.class <flags><type>` line and then every method's text (`print_method`: the
/// `SmaliPrinter.printMethod` header, instructions with baksmali mnemonics and resolved
/// references), each preceded and followed by a newline. The catch arm is kept exactly.
pub fn get_smali_code(dex_buf: &[i8], cls_def_offset: i32) -> JStr {
	let mut string_writer = JStrBuilder::new();
	let result = java_try(|| {
		// JAVA: DexBackedDexFile dexFile = new DexBackedDexFile(null, dexBuf);
		let content: Vec<u8> = dex_buf.iter().map(|&b| b as u8).collect();
		let dex_file = DexReader::new(0, JStr::from(""), content, 0);
		// JAVA: DexBackedClassDef dexBackedClassDef = new DexBackedClassDef(dexFile, clsDefOffset, 0);
		let in_ = Shared::new(SectionReader::new_dex_reader_int(&dex_file, cls_def_offset));
		let annotations_parser = {
			let in_ref = in_.get();
			AnnotationsParser::new(in_ref.copy(), in_ref.copy())
		};
		let class_def = DexClassData::new(in_, annotations_parser);
		// JAVA: classDefinition.writeTo(new BaksmaliWriter(stringWriter));
		string_writer.append_str(".class ");
		string_writer.append(&access_flags::format(class_def.get_access_flags(), AccessFlagsScope::CLASS));
		string_writer.append(&class_def.get_type());
		string_writer.append_str("\n");
		class_def.visit_fields_and_methods(
			&mut SkipFields,
			&mut PrintMethods { string_writer: &mut string_writer },
		);
		Ok(())
	});
	if let Err(e) = result {
		// JAVA: catch (Exception e): non-Exception throwables (Errors) propagate.
		if !e.is_instance_of(&EXCEPTION) {
			throw(e);
		}
		let stack_trace = get_stack_trace_throwable(&e);
		tracing::error!("Error generating smali\n{}", stack_trace);
		string_writer.append_str("Error generating smali code: ");
		// JAVA: StringWriter.append(null) appends "null".
		string_writer.append_nullable(e.get_message());
		// JAVA: System.lineSeparator() ("\n" on Linux).
		string_writer.append_str("\n");
		// JAVA: e.printStackTrace(new PrintWriter(stringWriter, true));
		// `Utils.getStackTrace` filtering is a no-op on port throwables (no JVM frames), so this is
		// the unfiltered `printStackTrace` text (frames: DIVERGENCES.md).
		string_writer.append(&stack_trace);
	}
	string_writer.build()
}
