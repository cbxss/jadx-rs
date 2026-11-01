// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/JavaCodeReader.java

use std::sync::Arc;

use jadx_input_api::api::plugins::input::data::i_catch::ICatch;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_debug_info::IDebugInfo;
use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;
use jadx_input_api::api::plugins::input::data::i_try::ITry;
use jadx_input_api::api::plugins::input::data::impl_::catch_data::CatchData;
use jadx_input_api::api::plugins::input::data::impl_::debug_info::DebugInfo;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::util::{HashMap, HashSet};
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::debuginfo::java_local_var::JavaLocalVar;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::java_insn_data::JavaInsnData;
use crate::plugins::input::java::data::code::java_insns_register;
use crate::plugins::input::java::data::code::trycatch::java_single_catch::JavaSingleCatch;
use crate::plugins::input::java::data::code::trycatch::java_try_data::JavaTryData;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `private static final Set<JavaAttrType<?>> DEBUG_INFO_ATTRIBUTES` (lookup only).
const DEBUG_INFO_ATTRIBUTES: [JavaAttrType; 3] =
	[JavaAttrType::LINE_NUMBER_TABLE, JavaAttrType::LOCAL_VAR_TABLE, JavaAttrType::LOCAL_VAR_TYPE_TABLE];

/// Java `public class JavaCodeReader implements ICodeReader`.
///
/// `reader` is the class data's own `DataReader` (`clsData.getData()`): an alias.
#[derive(Clone)]
pub struct JavaCodeReader {
	cls_data: JavaClassData,
	reader: DataReader,
	code_offset: i32,
}

impl JavaCodeReader {
	/// Java `public JavaCodeReader(JavaClassData clsData, int offset)`.
	pub fn new(cls_data: JavaClassData, offset: i32) -> JavaCodeReader {
		let reader = cls_data.get_data().clone();
		JavaCodeReader { cls_data, reader, code_offset: offset }
	}

	/// Java `private int readMaxStack()`.
	fn read_max_stack(&self) -> i32 {
		self.reader.abs_pos(self.code_offset);
		let max_stack = self.reader.read_u2();
		max_stack + 1 // add one temporary register (for `swap` opcode)
	}

	/// Java `private static CatchData convertSingleCatches(List<JavaSingleCatch> list)`.
	fn convert_single_catches(list: &mut Vec<JavaSingleCatch>) -> CatchData {
		let mut all_handler = -1;
		let mut i = 0;
		while i < list.len() {
			if list[i].get_type().is_none() {
				all_handler = list[i].get_handler();
				list.remove(i);
				break;
			}
			i += 1;
		}
		let len = list.len();
		let mut handlers: Vec<i32> = vec![0; len];
		let mut types: Vec<JStr> = Vec::with_capacity(len);
		for i in 0..len {
			let single_catch = &list[i];
			handlers[i] = single_catch.get_handler();
			types.push(single_catch.get_type().cloned().expect("NPE: catch type"));
		}
		CatchData::new(handlers.into_boxed_slice(), types.into_boxed_slice(), all_handler)
	}

	/// Java `private Set<Integer> getExcHandlers()`.
	fn get_exc_handlers(&self) -> HashSet<i32> {
		self.jump_to_tries();
		let exc_table_len = self.reader.read_u2();
		if exc_table_len == 0 {
			return HashSet::new();
		}
		let mut set: HashSet<i32> = HashSet::with_capacity(exc_table_len as usize);
		for _ in 0..exc_table_len {
			self.reader.skip(4);
			let handler = self.reader.read_u2();
			self.reader.skip(2);
			set.add(handler);
		}
		set
	}

	/// Java `private void jumpToTries()`.
	fn jump_to_tries(&self) {
		self.reader.abs_pos(self.code_offset + 4);
		let code_len = self.reader.read_u4();
		self.reader.skip(code_len); // code length
	}

	/// Java `private void jumpToCodeAttributes()`.
	fn jump_to_code_attributes(&self) {
		self.jump_to_tries();
		let exc_len = self.reader.read_u2();
		self.reader.skip(exc_len * 8); // exceptions table
	}
}

impl ICodeReader for JavaCodeReader {
	/// Java `public ICodeReader copy()`: `return this;` -- the clone aliases the same readers.
	fn copy(&self) -> Box<dyn ICodeReader> {
		Box::new(self.clone())
	}

	/// Java `public void visitInstructions(Consumer<InsnData> insnConsumer)`.
	fn visit_instructions(&mut self, insn_consumer: &mut dyn FnMut(&mut dyn InsnData)) {
		let exc_handlers = self.get_exc_handlers();
		self.jump_to_code_attributes();
		let stack_map_table = match self.cls_data.get_attributes_reader().load_one(&self.reader, JavaAttrType::STACK_MAP_TABLE)
		{
			None => None,
			Some(IJavaAttribute::StackMapTableAttr(a)) => Some(a),
			Some(_) => panic!("ClassCastException: STACK_MAP_TABLE is not StackMapTableAttr"),
		};

		let max_stack = self.read_max_stack();
		self.reader.skip(2);
		let code_size = self.reader.read_u4();

		let mut state =
			CodeDecodeState::new(self.cls_data.clone(), self.reader.clone(), max_stack, exc_handlers, stack_map_table);
		let mut offset: i32 = 0;
		while offset < code_size {
			state.insn.set_decoded(false);
			state.insn.set_offset(offset);
			state.insn.set_insn_start(self.reader.get_offset());

			let opcode = self.reader.read_u1();
			let insn_info = java_insns_register::get(opcode);
			let Some(insn_info) = insn_info else {
				java_class_parse_exception::throw_new(format!("Unknown opcode: 0x{}", int_to_hex_string(opcode)));
			};
			state.insn.set_opcode_unit(opcode);
			state.insn.set_insn_info(insn_info);
			state.insn.set_regs_count(insn_info.get_regs_count());
			state.insn.set_opcode(insn_info.get_api_opcode());
			state.insn.set_payload_size(insn_info.get_payload_size());
			state.insn.set_payload(None);

			state.on_insn(offset);
			insn_consumer(&mut state);

			let mut payload_size = state.insn.get_payload_size();
			if !state.insn.is_decoded() {
				if payload_size == -1 {
					JavaInsnData::skip(&mut state);
					payload_size = state.insn.get_payload_size();
				} else {
					self.reader.skip(payload_size);
				}
			}
			offset += 1 + payload_size;
		}
	}

	/// Java `public int getRegistersCount()`.
	fn get_registers_count(&mut self) -> i32 {
		let max_stack = self.read_max_stack();
		let max_locals = self.reader.read_u2();
		max_stack + max_locals
	}

	/// Java `public int getArgsStartReg()`.
	fn get_args_start_reg(&mut self) -> i32 {
		self.read_max_stack()
	}

	/// Java `public int getUnitsCount()`.
	fn get_units_count(&mut self) -> i32 {
		self.reader.abs_pos(self.code_offset + 4).read_u4()
	}

	/// Java `@Nullable public IDebugInfo getDebugInfo()`.
	fn get_debug_info(&mut self) -> Option<Box<dyn IDebugInfo>> {
		let max_stack = self.read_max_stack();
		self.jump_to_code_attributes();
		let mut attrs = self.cls_data.get_attributes_reader().load_multi(&self.reader, &DEBUG_INFO_ATTRIBUTES);
		let has_lines = attrs.get(JavaAttrType::LINE_NUMBER_TABLE).is_some();
		let has_vars = attrs.get(JavaAttrType::LOCAL_VAR_TABLE).is_some();
		if !has_lines && !has_vars {
			return None;
		}
		let lines_map: HashMap<i32, i32> = match attrs.get(JavaAttrType::LINE_NUMBER_TABLE) {
			Some(IJavaAttribute::LineNumberTableAttr(a)) => a.get_line_map().clone(),
			Some(_) => panic!("ClassCastException: LINE_NUMBER_TABLE is not LineNumberTableAttr"),
			// JAVA: Collections.emptyMap()
			None => HashMap::new(),
		};

		let vars: Vec<Box<dyn ILocalVar>>;
		if !has_vars {
			// JAVA: Collections.emptyList()
			vars = Vec::new();
		} else {
			// JAVA: LocalVarTypesAttr typedVars = attrs.get(LOCAL_VAR_TYPE_TABLE) -- read before the
			// merge mutates javaVars (the two attributes are distinct objects)
			let typed_vars: Option<Vec<JavaLocalVar>> = match attrs.get(JavaAttrType::LOCAL_VAR_TYPE_TABLE) {
				None => None,
				Some(IJavaAttribute::LocalVarTypesAttr(a)) => Some(a.get_vars().to_vec()),
				Some(_) => panic!("ClassCastException: LOCAL_VAR_TYPE_TABLE is not LocalVarTypesAttr"),
			};
			let java_vars = match attrs.get_mut(JavaAttrType::LOCAL_VAR_TABLE) {
				Some(IJavaAttribute::LocalVarsAttr(a)) => a.get_vars_mut(),
				_ => panic!("ClassCastException: LOCAL_VAR_TABLE is not LocalVarsAttr"),
			};
			if let Some(typed_vars) = typed_vars {
				if !typed_vars.is_empty() {
					// merge signature from typedVars into javaVars
					// JAVA: Map<JavaLocalVar, JavaLocalVar> varsMap (key = value, equals on regNum,
					// offsets, name); the map value is the javaVars element itself, found by index here.
					let mut vars_map: HashMap<JavaLocalVar, usize> = HashMap::with_capacity(java_vars.len());
					for (i, v) in java_vars.iter().enumerate() {
						vars_map.insert(v.clone(), i);
					}
					for typed_var in &typed_vars {
						let jv = vars_map.get(typed_var).copied();
						if let Some(jv) = jv {
							java_vars[jv].set_signature(jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar::get_signature(typed_var).cloned());
						}
					}
				}
			}
			for v in java_vars.iter_mut() {
				v.shift_reg_num(max_stack);
			}
			// JAVA: Collections.unmodifiableList(javaVars)
			vars = java_vars.iter().map(|v| Box::new(v.clone()) as Box<dyn ILocalVar>).collect();
		}
		Some(Box::new(DebugInfo::new(lines_map, vars)))
	}

	/// Java `public int getCodeOffset()`.
	fn get_code_offset(&mut self) -> i32 {
		self.code_offset
	}

	/// Java `public List<ITry> getTries()`.
	fn get_tries(&mut self) -> Vec<Shared<dyn ITry>> {
		self.jump_to_tries();
		let exc_table_len = self.reader.read_u2();
		if exc_table_len == 0 {
			return Vec::new();
		}
		let const_pool = self.cls_data.get_const_pool_reader();
		let mut tries: HashMap<JavaTryData, Vec<JavaSingleCatch>> = HashMap::with_capacity(exc_table_len as usize);
		for _ in 0..exc_table_len {
			let start = self.reader.read_u2();
			let end = self.reader.read_u2();
			let handler = self.reader.read_u2();
			let type_ = self.reader.read_u2();
			let try_data = JavaTryData::new(start, end);
			let catches = tries.compute_if_absent(try_data, |_k| Vec::new());
			if type_ == 0 {
				catches.push(JavaSingleCatch::new(handler, None));
			} else {
				catches.push(JavaSingleCatch::new(handler, Some(const_pool.get_class(type_))));
			}
		}
		// JAVA: tries.entrySet().stream().map(e -> { tryData.setCatch(convertSingleCatches(e.getValue())); return tryData; })
		let mut result: Vec<Shared<dyn ITry>> = Vec::with_capacity(tries.len());
		for (key, value) in tries.iter_mut() {
			let catch_data: Shared<dyn ICatch> = Shared::new(Self::convert_single_catches(value)).upcast(|a| a as _);
			// JAVA: the key object itself gets the catch and is returned; a copy with the same
			// (final) offsets is observably the same.
			let mut try_data = JavaTryData::new(key.get_start_offset(), key.get_end_offset());
			try_data.set_catch(catch_data);
			result.push(Shared::new(try_data).upcast(|a| a as _));
		}
		result
	}
}
