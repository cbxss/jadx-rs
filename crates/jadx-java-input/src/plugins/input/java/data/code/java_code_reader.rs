// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/JavaCodeReader.java

use jadx_input_api::api::plugins::input::data::i_catch::ICatch;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_debug_info::IDebugInfo;
use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;
use jadx_input_api::api::plugins::input::data::i_try::ITry;
use jadx_input_api::api::plugins::input::data::impl_::catch_data::CatchData;
use jadx_input_api::api::plugins::input::data::impl_::debug_info::DebugInfo;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::exceptions;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::util::{HashMap, HashSet};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::debuginfo::java_local_var::JavaLocalVar;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_type::{self, JavaAttrType};
use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::java_insn_data::JavaInsnData;
use crate::plugins::input::java::data::code::java_insns_register;
use crate::plugins::input::java::data::code::trycatch::java_single_catch::JavaSingleCatch;
use crate::plugins::input::java::data::code::trycatch::java_try_data::JavaTryData;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public class JavaCodeReader implements ICodeReader`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Fields per OWNERSHIP.tsv:1587-1589.
// JAVA: `clsData` is the class data object that `JavaClassReader.loadClassData` hands out as a
// `Shared<dyn IClassData>`; here the same object as a `Shared<JavaClassData>` handle (clone = Java
// reference copy). `reader` is `clsData.getData()`, the class's own `DataReader`: a `DataReader`
// value is a handle sharing the offset cell, so moving its position moves the class reader's too,
// as in Java.
pub struct JavaCodeReader {
	cls_data: Shared<JavaClassData>,
	reader: DataReader,
	code_offset: i32,
}

/// Java `private static final Set<JavaAttrType<?>> DEBUG_INFO_ATTRIBUTES = Set.of(LINE_NUMBER_TABLE,
/// LOCAL_VAR_TABLE, LOCAL_VAR_TYPE_TABLE)`.
// JAVA: `Set.of` is lookup-only here (`AttributesReader.loadMulti` only calls `types::contains`),
// so a plain array (PORTING.md "Set.of"). The elements are the wildcard `JavaAttrType<?>`; they
// are fetched through `JavaAttrType.byName(name)`, which returns the very instance Java binds into
// `NAME_TO_TYPE_MAP` (same id, same object).
fn debug_info_attributes() -> [&'static JavaAttrType<dyn IJavaAttribute>; 3] {
	let by_name = |name: &JStr| -> &'static JavaAttrType<dyn IJavaAttribute> {
		JavaAttrType::<dyn IJavaAttribute>::by_name(name)
			.expect("JavaAttrType.byName: every bound attribute type is in NAME_TO_TYPE_MAP")
	};
	[
		by_name(java_attr_type::LINE_NUMBER_TABLE.get_name()),
		by_name(java_attr_type::LOCAL_VAR_TABLE.get_name()),
		by_name(java_attr_type::LOCAL_VAR_TYPE_TABLE.get_name()),
	]
}

impl JavaCodeReader {
	/// Java `public JavaCodeReader(JavaClassData clsData, int offset)`.
	pub fn new(cls_data: Shared<JavaClassData>, offset: i32) -> JavaCodeReader {
		// JAVA: `this.reader = clsData.getData()` — the same reader object (shared handle).
		let reader = cls_data.get_ref().get_data().alias();
		JavaCodeReader { cls_data, reader, code_offset: offset }
	}

	/// Java `public ICodeReader copy()`: `return this;`.
	// JAVA: returns the same object. `ICodeReader::copy` returns an owned box, so this builds a
	// reader over the same handles (`cls_data` and the shared-offset `reader`) and the same
	// `code_offset`: every field is a reference or final in Java, so the copy is observably `this`.
	pub fn copy(&self) -> Box<dyn ICodeReader> {
		Box::new(JavaCodeReader {
			cls_data: self.cls_data.clone(),
			reader: self.reader.alias(),
			code_offset: self.code_offset,
		})
	}

	/// Java `public void visitInstructions(Consumer<InsnData> insnConsumer)`.
	pub fn visit_instructions(&mut self, insn_consumer: &mut dyn FnMut(&mut dyn InsnData)) {
		let exc_handlers = self.get_exc_handlers();
		self.jump_to_code_attributes();
		// JAVA: `reader` below is the same handle as `this.reader` (shared offset cell); the
		// attribute readers take it as `&mut DataReader`.
		let mut reader = self.reader.alias();
		let stack_map_table = {
			let cls_data = self.cls_data.get_ref();
			cls_data.get_attributes_reader().load_one(&cls_data, &mut reader, &*java_attr_type::STACK_MAP_TABLE)
		};

		let max_stack = self.read_max_stack();
		reader.skip(2);
		let code_size = reader.read_u4();

		// JAVA: `CodeDecodeState state = new CodeDecodeState(..); JavaInsnData insn = new
		// JavaInsnData(state); state.setInsn(insn);` — the insn and the state reference each other.
		// Ported design (java_insn_data.rs module doc): the insn owns the state
		// (`JavaInsnData.state`, boxed). `CodeDecodeState.insn` is `Some` only during
		// `decode()`/`skip()`, when the insn moves itself into the state for the duration of the
		// call and is moved back out afterwards, so no `setInsn` call is needed here. Java's
		// `state.X` calls go through `insn.state_mut()`, the same object.
		let mut insn = JavaInsnData::new(Box::new(CodeDecodeState::new(
			self.cls_data.clone(),
			reader.alias(),
			max_stack,
			exc_handlers,
			stack_map_table,
		)));
		let mut offset: i32 = 0;
		while offset < code_size {
			insn.set_decoded(false);
			insn.set_offset(offset);
			insn.set_insn_start(reader.get_offset());

			let opcode = reader.read_u1();
			let insn_info = java_insns_register::get(opcode);
			let Some(insn_info) = insn_info else {
				// JAVA: "Unknown opcode: 0x" + Integer.toHexString(opcode)
				let mut msg = JStrBuilder::new();
				msg.append_str("Unknown opcode: 0x");
				msg.append_str(&int_to_hex_string(opcode));
				exceptions::throw(java_class_parse_exception::new_string(msg.build()));
			};
			insn.set_opcode_unit(opcode);
			// JAVA: the register entry is an immutable descriptor; the insn keeps a copy of it.
			insn.set_insn_info(insn_info.clone());
			insn.set_regs_count(insn_info.get_regs_count());
			insn.set_opcode(insn_info.get_api_opcode());
			insn.set_payload_size(insn_info.get_payload_size());
			insn.set_payload(None);

			insn.state_mut().on_insn(offset);
			insn_consumer(&mut insn);

			let mut payload_size = insn.get_payload_size();
			if !insn.is_decoded() {
				if payload_size == -1 {
					insn.skip();
					payload_size = insn.get_payload_size();
				} else {
					reader.skip(payload_size);
				}
			}
			offset = offset.wrapping_add(1i32.wrapping_add(payload_size));
		}
	}

	/// Java `public int getRegistersCount()`.
	pub fn get_registers_count(&mut self) -> i32 {
		let max_stack = self.read_max_stack();
		let max_locals = self.reader.read_u2();
		max_stack.wrapping_add(max_locals)
	}

	/// Java `public int getArgsStartReg()`.
	pub fn get_args_start_reg(&mut self) -> i32 {
		self.read_max_stack()
	}

	/// Java `private int readMaxStack()`.
	fn read_max_stack(&self) -> i32 {
		self.reader.abs_pos(self.code_offset);
		let max_stack = self.reader.read_u2();
		max_stack.wrapping_add(1) // add one temporary register (for `swap` opcode)
	}

	/// Java `public int getUnitsCount()`.
	pub fn get_units_count(&mut self) -> i32 {
		self.reader.abs_pos(self.code_offset.wrapping_add(4)).read_u4()
	}

	/// Java `@Nullable public IDebugInfo getDebugInfo()`.
	pub fn get_debug_info(&mut self) -> Option<Box<dyn IDebugInfo>> {
		let max_stack = self.read_max_stack();
		self.jump_to_code_attributes();
		let mut reader = self.reader.alias();
		let attrs = {
			let cls_data = self.cls_data.get_ref();
			cls_data.get_attributes_reader().load_multi(&cls_data, &mut reader, &debug_info_attributes())
		};
		let lines_attr = attrs.get(&*java_attr_type::LINE_NUMBER_TABLE);
		let vars_attr = attrs.get(&*java_attr_type::LOCAL_VAR_TABLE);
		if lines_attr.is_none() && vars_attr.is_none() {
			return None;
		}
		// JAVA: `linesAttr.getLineMap()` is handed to `DebugInfo` by reference; the attribute was
		// just loaded and is dropped with `attrs`, so a copy (same table, same iteration order) is
		// observably the same map. `Collections.emptyMap()` → an empty map (read-only via IDebugInfo).
		let lines_map: HashMap<i32, i32> = match &lines_attr {
			Some(lines_attr) => lines_attr.get_ref().get_line_map().clone(),
			None => HashMap::new(),
		};

		let vars: Vec<Box<dyn ILocalVar>>;
		match &vars_attr {
			None => {
				// JAVA: Collections.emptyList()
				vars = Vec::new();
			}
			Some(vars_attr) => {
				// JAVA: `varsAttr.getVars()` is the attribute's live list, and the code below mutates
				// its elements (setSignature, shiftRegNum) before wrapping it. The attribute is local
				// to this call (freshly loaded, dropped with `attrs`), so mutating a copy is the same.
				let mut java_vars: Vec<JavaLocalVar> = vars_attr.get_ref().get_vars().clone();
				let typed_vars = attrs.get(&*java_attr_type::LOCAL_VAR_TYPE_TABLE);
				if let Some(typed_vars) = typed_vars.filter(|t| !t.get_ref().get_vars().is_empty()) {
					// merge signature from typedVars into javaVars
					// JAVA: `Map<JavaLocalVar, JavaLocalVar> varsMap` with `put(v, v)`: the value is
					// the list element itself, and a later equal element replaces the value (the key
					// stays the first). Here the value is the element's index in `java_vars`.
					let mut vars_map: HashMap<JavaLocalVar, usize> = HashMap::with_capacity(java_vars.len());
					for (i, v) in java_vars.iter().enumerate() {
						vars_map.insert(v.clone(), i);
					}
					let typed_vars = typed_vars.get_ref();
					for typed_var in typed_vars.get_vars().iter() {
						let jv = vars_map.get(typed_var).copied();
						if let Some(jv) = jv {
							java_vars[jv].set_signature(typed_var.get_signature().cloned());
						}
					}
				}
				for v in java_vars.iter_mut() {
					v.shift_reg_num(max_stack);
				}
				// JAVA: Collections.unmodifiableList(javaVars) — IDebugInfo exposes it read-only.
				vars = java_vars.into_iter().map(|v| Box::new(v) as Box<dyn ILocalVar>).collect();
			}
		}
		Some(Box::new(DebugInfo::new(lines_map, vars)))
	}

	/// Java `public int getCodeOffset()`.
	pub fn get_code_offset(&mut self) -> i32 {
		self.code_offset
	}

	/// Java `public List<ITry> getTries()`.
	pub fn get_tries(&mut self) -> Vec<Shared<dyn ITry>> {
		self.jump_to_tries();
		let exc_table_len = self.reader.read_u2();
		if exc_table_len == 0 {
			// JAVA: Collections.emptyList()
			return Vec::new();
		}
		let cls_data = self.cls_data.get_ref();
		let const_pool = cls_data.get_const_pool_reader();
		let mut tries: HashMap<JavaTryData, Vec<JavaSingleCatch>> = HashMap::with_capacity(exc_table_len as usize);
		for _i in 0..exc_table_len {
			let start = self.reader.read_u2();
			let end = self.reader.read_u2();
			let handler = self.reader.read_u2();
			let type_ = self.reader.read_u2();
			let try_data = JavaTryData::new(start, end);
			let catches = tries.compute_if_absent(try_data, |_k| Vec::new());
			if type_ == 0 {
				catches.push(JavaSingleCatch::new(handler, None));
			} else {
				catches.push(JavaSingleCatch::new(handler, const_pool.get_class(type_)));
			}
		}
		// JAVA: `tries.entrySet().stream().map(e -> { tryData.setCatch(..); return tryData; })` in
		// HashMap order. Java mutates and returns the key object, which was created above with a null
		// catch handler; a fresh `JavaTryData` with the same offsets is indistinguishable from it.
		tries
			.iter_mut()
			.map(|(key, catches)| {
				let mut try_data = JavaTryData::new(key.get_start_offset(), key.get_end_offset());
				try_data.set_catch(convert_single_catches(catches));
				Shared::new(try_data).upcast(|a| a as _)
			})
			.collect()
	}

	/// Java `private Set<Integer> getExcHandlers()`.
	fn get_exc_handlers(&self) -> HashSet<i32> {
		self.jump_to_tries();
		let exc_table_len = self.reader.read_u2();
		if exc_table_len == 0 {
			// JAVA: Collections.emptySet()
			return HashSet::new();
		}
		let mut set: HashSet<i32> = HashSet::with_capacity(exc_table_len as usize);
		for _i in 0..exc_table_len {
			self.reader.skip(4);
			let handler = self.reader.read_u2();
			self.reader.skip(2);
			set.add(handler);
		}
		set
	}

	/// Java `private void jumpToTries()`.
	fn jump_to_tries(&self) {
		self.reader.abs_pos(self.code_offset.wrapping_add(4));
		self.reader.skip(self.reader.read_u4()); // code length
	}

	/// Java `private void jumpToCodeAttributes()`.
	fn jump_to_code_attributes(&self) {
		self.jump_to_tries();
		self.reader.skip(self.reader.read_u2().wrapping_mul(8)); // exceptions table
	}
}

/// Java `private static CatchData convertSingleCatches(List<JavaSingleCatch> list)`.
fn convert_single_catches(list: &mut Vec<JavaSingleCatch>) -> Shared<dyn ICatch> {
	let mut all_handler = -1;
	// JAVA: for-each with `list.remove(singleCatch); break;` — `JavaSingleCatch` has identity
	// equality, so `remove` drops exactly the element at the loop position.
	for i in 0..list.len() {
		if list[i].get_type().is_none() {
			all_handler = list[i].get_handler();
			list.remove(i);
			break;
		}
	}
	let len = list.len();
	let mut handlers: Vec<i32> = vec![0; len];
	// JAVA: `String[] types`; an entry is null when a try range has a second catch-all entry (the
	// loop above removes only the first). The null is kept, as in Java.
	let mut types: Vec<Option<JStr>> = Vec::with_capacity(len);
	for i in 0..len {
		let single_catch = &list[i];
		handlers[i] = single_catch.get_handler();
		types.push(single_catch.get_type().cloned());
	}
	Shared::new(CatchData::new(handlers.into_boxed_slice(), types.into_boxed_slice(), all_handler)).upcast(|a| a as _)
}

impl ICodeReader for JavaCodeReader {
	fn copy(&self) -> Box<dyn ICodeReader> {
		JavaCodeReader::copy(self)
	}

	fn visit_instructions(&mut self, insn_consumer: &mut dyn FnMut(&mut dyn InsnData)) {
		JavaCodeReader::visit_instructions(self, insn_consumer)
	}

	fn get_registers_count(&mut self) -> i32 {
		JavaCodeReader::get_registers_count(self)
	}

	fn get_args_start_reg(&mut self) -> i32 {
		JavaCodeReader::get_args_start_reg(self)
	}

	fn get_units_count(&mut self) -> i32 {
		JavaCodeReader::get_units_count(self)
	}

	fn get_debug_info(&mut self) -> Option<Box<dyn IDebugInfo>> {
		JavaCodeReader::get_debug_info(self)
	}

	fn get_code_offset(&mut self) -> i32 {
		JavaCodeReader::get_code_offset(self)
	}

	fn get_tries(&mut self) -> Vec<Shared<dyn ITry>> {
		JavaCodeReader::get_tries(self)
	}
}
