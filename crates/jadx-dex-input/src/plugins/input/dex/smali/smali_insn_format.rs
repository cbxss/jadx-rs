// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/smali/SmaliInsnFormat.java

//! `public class SmaliInsnFormat`: formats a decoded dex instruction as smali text.
//! TYPES.tsv: scope `value`, equality `identity`. OWNERSHIP.tsv:
//! `formatters: java_util::HashMap<i32, InsnFormatter>` (the interface is open, so the stored
//! value is `Box<dyn InsnFormatter>`).
//!
//! Borrow note: Java lambdas call `fi.getCodeWriter()` and `fi.getInsn()` in one expression. The
//! instruction reads (`regAt`, `literal`, `str`, `field`, `method`) only read the instruction and
//! never touch the code writer, so they are evaluated into locals before the writer is borrowed;
//! the text appended and its order are unchanged. Where a loop interleaves writer appends and
//! instruction reads (`simpleInsn`, `invokeInsn` -> `regsList`), the writer is taken out of `fi`
//! for the duration and put back, so each read still happens at the Java point.

use std::cell::Cell;

use jadx_java::java::fmt;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::plugins::input::dex::insns::dex_opcodes;
use crate::plugins::input::dex::smali::insn_formatter::InsnFormatter;
use crate::plugins::input::dex::smali::insn_formatter_info::InsnFormatterInfo;
use crate::plugins::input::dex::smali::smali_code_writer::SmaliCodeWriter;

thread_local! {
	/// `private static SmaliInsnFormat instance;` -- static mutable state. The dex-input crate has
	/// no `RootNode`, and `Box<dyn InsnFormatter>` is not `Sync`, so the lazily created singleton
	/// is leaked once per thread (single-threaded port, PORTING.md decision 1).
	static INSTANCE: Cell<Option<&'static SmaliInsnFormat>> = const { Cell::new(None) };
}

pub struct SmaliInsnFormat {
	formatters: HashMap<i32, Box<dyn InsnFormatter>>,
}

impl SmaliInsnFormat {
	/// `public static synchronized SmaliInsnFormat getInstance()`.
	// JAVA: synchronized(SmaliInsnFormat.class)
	pub fn get_instance() -> &'static SmaliInsnFormat {
		let mut instance = INSTANCE.with(|c| c.get());
		if instance.is_none() {
			let created: &'static SmaliInsnFormat = Box::leak(Box::new(SmaliInsnFormat::new()));
			instance = Some(created);
			INSTANCE.with(|c| c.set(instance));
		}
		instance.unwrap()
	}

	/// `public SmaliInsnFormat()`.
	pub fn new() -> SmaliInsnFormat {
		let formatters = Self::register_formatters();
		SmaliInsnFormat { formatters }
	}

	/// `private Map<Integer, InsnFormatter> registerFormatters()`.
	fn register_formatters() -> HashMap<i32, Box<dyn InsnFormatter>> {
		let mut map: HashMap<i32, Box<dyn InsnFormatter>> = HashMap::new();
		map.insert(
			dex_opcodes::NOP,
			Box::new(|fi: &mut InsnFormatterInfo<'_>| {
				fi.get_code_writer_mut().add_string(&JStr::from("nop"));
			}),
		);
		map.insert(dex_opcodes::SGET_OBJECT, Self::static_field_insn(JStr::from("sget-object")));
		map.insert(dex_opcodes::SPUT_BOOLEAN, Self::static_field_insn(JStr::from("sput-boolean")));
		map.insert(dex_opcodes::CONST, Self::const_insn(JStr::from("const")));
		map.insert(dex_opcodes::CONST_HIGH16, Self::const_insn(JStr::from("const/high16")));
		map.insert(dex_opcodes::CONST_STRING, Self::string_insn(JStr::from("const-string")));
		map.insert(dex_opcodes::INVOKE_VIRTUAL, Self::invoke_insn(JStr::from("invoke-virtual")));
		map.insert(dex_opcodes::INVOKE_DIRECT, Self::invoke_insn(JStr::from("invoke-direct")));
		map.insert(dex_opcodes::INVOKE_SUPER, Self::invoke_insn(JStr::from("invoke-super")));
		map.insert(dex_opcodes::INVOKE_STATIC, Self::invoke_insn(JStr::from("invoke-static")));
		map.insert(dex_opcodes::MOVE_RESULT, Self::one_args_insn(JStr::from("move-result")));
		map.insert(dex_opcodes::RETURN_VOID, Self::no_args_insn(JStr::from("return-void")));
		map.insert(dex_opcodes::GOTO, Self::goto_insn(JStr::from("goto")));
		map.insert(dex_opcodes::GOTO_16, Self::goto_insn(JStr::from("goto-16")));
		map.insert(dex_opcodes::MOVE, Self::simple_insn(JStr::from("move")));
		// TODO: complete list
		map
	}

	/// `private InsnFormatter simpleInsn(String name)`.
	fn simple_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			// See the module borrow note: the writer is taken out of `fi` while the loop reads the insn.
			let mut code = std::mem::replace(fi.get_code_writer_mut(), SmaliCodeWriter::new());
			code.add_string(&name);
			let regs_count = fi.get_insn().get_regs_count();
			let mut i = 0;
			while i < regs_count {
				if i == 0 {
					code.add_char(b' ' as u16);
				} else {
					code.add_string(&JStr::from(", "));
				}
				code.add_string(&Self::reg_at(fi, i));
				i += 1;
			}
			*fi.get_code_writer_mut() = code;
		})
	}

	/// `private InsnFormatter gotoInsn(String name)`.
	fn goto_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			let target = JStr::from(fmt::int_to_hex_string(fi.get_insn().get_target()));
			fi.get_code_writer_mut().add_string(&name).add_string(&JStr::from(" :goto")).add_string(&target);
		})
	}

	/// `private InsnFormatter staticFieldInsn(String name)`.
	fn static_field_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			let reg = Self::reg_at(fi, 0);
			let field = Self::field(fi);
			fi.get_code_writer_mut()
				.add_string(&name)
				.add_char(b' ' as u16)
				.add_string(&reg)
				.add_string(&JStr::from(", "))
				.add_string(&field);
		})
	}

	/// `private InsnFormatter constInsn(String name)`.
	fn const_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			let reg = Self::reg_at(fi, 0);
			let literal = Self::literal(fi);
			fi.get_code_writer_mut()
				.add_string(&name)
				.add_char(b' ' as u16)
				.add_string(&reg)
				.add_string(&JStr::from(", "))
				.add_string(&literal);
		})
	}

	/// `private InsnFormatter stringInsn(String name)`.
	fn string_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			let reg = Self::reg_at(fi, 0);
			let str = Self::str(fi);
			fi.get_code_writer_mut()
				.add_string(&name)
				.add_char(b' ' as u16)
				.add_string(&reg)
				.add_string(&JStr::from(", "))
				.add_string(&str);
		})
	}

	/// `private InsnFormatter invokeInsn(String name)`.
	fn invoke_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			// See the module borrow note: the writer is taken out of `fi` while `regsList` reads the insn.
			let mut code = std::mem::replace(fi.get_code_writer_mut(), SmaliCodeWriter::new());
			code.add_string(&name).add_char(b' ' as u16);
			Self::regs_list(&mut code, fi.get_insn());
			code.add_string(&JStr::from(", "));
			let method = Self::method(fi);
			code.add_string(&method);
			*fi.get_code_writer_mut() = code;
		})
	}

	/// `private InsnFormatter oneArgsInsn(String name)`.
	fn one_args_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			let reg = Self::reg_at(fi, 0);
			fi.get_code_writer_mut().add_string(&name).add_char(b' ' as u16).add_string(&reg);
		})
	}

	/// `private InsnFormatter noArgsInsn(String name)`.
	fn no_args_insn(name: JStr) -> Box<dyn InsnFormatter> {
		Box::new(move |fi: &mut InsnFormatterInfo<'_>| {
			fi.get_code_writer_mut().add_string(&name);
		})
	}

	/// `private String literal(InsnFormatterInfo fi)`.
	fn literal(fi: &InsnFormatterInfo<'_>) -> JStr {
		JStr::from("0x").concat(&JStr::from(fmt::long_to_hex_string(fi.get_insn().get_literal())))
	}

	/// `private String str(InsnFormatterInfo fi)`.
	fn str(fi: &InsnFormatterInfo<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("\"");
		sb.append(&fi.get_insn().get_index_as_string());
		sb.append_str("\"");
		sb.build()
	}

	/// `private String field(InsnFormatterInfo fi)`.
	fn field(fi: &InsnFormatterInfo<'_>) -> JStr {
		let field_ref = fi.get_insn().get_index_as_field();
		let s = field_ref.get().to_jstring();
		s
	}

	/// `private String method(InsnFormatterInfo fi)`.
	fn method(fi: &InsnFormatterInfo<'_>) -> JStr {
		let method_ref = fi.get_insn().get_index_as_method();
		let s = method_ref.get().to_jstring();
		s
	}

	/// `private void regsList(SmaliCodeWriter code, InsnData insn)`.
	fn regs_list(code: &mut SmaliCodeWriter, insn: &dyn InsnData) {
		let args_count = insn.get_regs_count();
		code.add_char(b'{' as u16);
		let mut i = 0;
		while i < args_count {
			if i != 0 {
				code.add_string(&JStr::from(", "));
			}
			code.add_string(&JStr::from("v")).add_int(insn.get_reg(i));
			i += 1;
		}
		code.add_char(b'}' as u16);
	}

	/// `private String regAt(InsnFormatterInfo fi, int argNum)`.
	fn reg_at(fi: &InsnFormatterInfo<'_>, arg_num: i32) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("v");
		sb.append_str(&fi.get_insn().get_reg(arg_num).to_string());
		sb.build()
	}

	/// `public void format(InsnFormatterInfo formatInfo)`.
	pub fn format_insn_formatter_info(&self, format_info: &mut InsnFormatterInfo<'_>) {
		// JAVA: InsnData insn = formatInfo.getInsn(); insn.decode();
		// `decode()` mutates the instruction (`&mut self`), so it goes through the mutable getter;
		// later reads use the shared getter at the same Java points.
		format_info.get_insn_mut().decode();
		let raw_opcode_unit = format_info.get_insn().get_raw_opcode_unit();
		let opcode = raw_opcode_unit & 0xFF;
		let insn_formatter = self.formatters.get(&opcode);
		if let Some(insn_formatter) = insn_formatter {
			insn_formatter.format(format_info);
		} else {
			// Java `add(insn.getOpcode())` is `add(Object)` -> `String.valueOf(opcode)`, the enum's
			// `toString()`; `JavaBoxed` has no enum variant, so the text is appended as a string.
			let opcode_str = format_info.get_insn().get_opcode().to_jstring();
			let hex = JStr::from(fmt::int_to_hex_string(raw_opcode_unit));
			format_info
				.get_code_writer_mut()
				.add_string(&JStr::from("# "))
				.add_string(&opcode_str)
				.add_string(&JStr::from(" (?0x"))
				.add_string(&hex)
				.add_char(b')' as u16);
		}
	}

	/// `public String format(InsnData insn)`.
	///
	/// `format(InsnFormatterInfo)` calls `insn.decode()`, which mutates the instruction, so the
	/// borrowed instruction is `&mut` (InsnFormatterInfo<'a> holds the borrow).
	pub fn format_insn_data(&self, insn: &mut dyn InsnData) -> JStr {
		let mut format_info = InsnFormatterInfo::new_smali_code_writer_insn_data(SmaliCodeWriter::new(), insn);
		self.format_insn_formatter_info(&mut format_info);
		format_info.get_code_writer().get_code()
	}
}
