// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/CodeDecodeState.java

use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::util::{HashMap, HashSet};
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;
use crate::plugins::input::java::data::attributes::types::stack_map_table_attr::StackMapTableAttr;
use crate::plugins::input::java::data::code::java_insn_data::JavaInsnData;
use crate::plugins::input::java::data::code::stack_state::StackState;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class CodeDecodeState`: per-method decoding state shared by the instruction
/// decoders (operand stack, current instruction, jump-target stacks).
///
/// TYPES.tsv: `value`, `identity` (no `PartialEq`). Field types from OWNERSHIP.tsv:
/// `reader` / `stack` / `jumpStack` / `insn` are held by value. `clsData` is a
/// `Shared<JavaClassData>` handle: Java only aliases the class data, and `JavaClassData::new`
/// returns `Shared` (same handle type as `JavaMethodData.clsData`). `stackMapTable` is a
/// `Shared<StackMapTableAttr>` handle too: `AttributesReader.load_one` returns
/// `Option<Shared<T>>`, and Java only aliases the loaded attribute.
/// `DataReader` is a handle (`DataReader::alias()` = Java reference copy), so `reader` moves the
/// same position as the caller's reader, like Java.
// JAVA: `insn` is `default null (not set in every constructor)` -> `Option<JavaInsnData>`. Java's
// `CodeDecodeState.insn` and `JavaInsnData.state` reference each other. Ownership model
// (OWNERSHIP.tsv, shared with java_insn_data.rs and java_code_reader.rs): the insn owns the state
// (`JavaInsnData.state: Option<Box<CodeDecodeState>>`), and `insn` here is `Some` only while
// `JavaInsnData::decode()` / `skip()` runs: the insn moves itself in with `set_insn` for the
// decoder call and is moved back out with `take_insn` afterwards (also on unwind). During that
// time Java's `state.insn().X` calls go through `state.insn()` / `insn_mut()`. Accessors
// dereference it like Java (NPE -> panic when unset).
pub struct CodeDecodeState {
	cls_data: Shared<JavaClassData>,
	reader: DataReader,
	max_stack: i32,
	exc_handlers: HashSet<i32>,
	stack_map_table: Shared<StackMapTableAttr>,
	/// save current stack for jump target
	jump_stack: HashMap<i32, StackState>,

	insn: Option<JavaInsnData>,
	stack: StackState,
	exc_handler: bool,
}

impl CodeDecodeState {
	/// Java `public CodeDecodeState(JavaClassData clsData, DataReader reader, int maxStack,
	/// Set<Integer> excHandlers, @Nullable StackMapTableAttr stackMapTable)`.
	pub fn new(
		cls_data: Shared<JavaClassData>,
		reader: DataReader,
		max_stack: i32,
		exc_handlers: HashSet<i32>,
		stack_map_table: Option<Shared<StackMapTableAttr>>,
	) -> CodeDecodeState {
		CodeDecodeState {
			cls_data,
			reader,
			max_stack,
			exc_handlers,
			stack: StackState::new_int(max_stack),
			// JAVA: Utils.getOrElse(stackMapTable, StackMapTableAttr.EMPTY); the default is a fresh
			// handle to a read-only empty map (same observable behavior as the shared `EMPTY`
			// constant: `getFor` always returns null, and nothing ever mutates it).
			stack_map_table: stack_map_table.unwrap_or_else(|| Shared::new(StackMapTableAttr::empty())),
			jump_stack: HashMap::new(),
			insn: None,
			exc_handler: false,
		}
	}

	/// Java `public void onInsn(int offset)`.
	pub fn on_insn(&mut self, offset: i32) {
		let new_stack = self.load_stack(offset);
		if let Some(new_stack) = new_stack {
			self.stack = new_stack;
		}
		if self.exc_handlers.contains(&offset) {
			self.clear();
			self.stack.push(StackValueType::NARROW); // push exception
			self.exc_handler = true;
		} else {
			self.exc_handler = false;
		}
	}

	/// Java `private @Nullable StackState loadStack(int offset)`.
	fn load_stack(&self, offset: i32) -> Option<StackState> {
		if let Some(stack_state) = self.jump_stack.get(&offset) {
			return Some(stack_state.copy());
		}
		let stack_map_table = self.stack_map_table.get_ref();
		if let Some(frame) = stack_map_table.get_for(offset) {
			// JAVA: `new StackState(maxStack).fillFromFrame(frame)` (fillFromFrame returns `this`)
			let mut stack_state = StackState::new_int(self.max_stack);
			stack_state.fill_from_frame(frame);
			return Some(stack_state);
		}
		None
	}

	/// Java `public void registerJump(int jumpOffset)`.
	pub fn register_jump(&mut self, jump_offset: i32) {
		let key = jump_offset;
		if !self.jump_stack.contains_key(&key) {
			self.jump_stack.insert(key, self.stack.copy());
		}
	}

	/// Java `public void decoded()`.
	pub fn decoded(&mut self) {
		// JAVA: `excHandler && insn.getOpcode() == Opcode.MOVE`; `insn` is only dereferenced when
		// `excHandler` is true (short-circuit), as in Java.
		if self.exc_handler && self.insn_ref().get_opcode() == Opcode::MOVE {
			// replace first 'move' in exception handler with 'move-exception'
			let insn = self.insn_mut();
			insn.set_opcode(Opcode::MOVE_EXCEPTION);
			insn.set_regs_count(1);
		}
	}

	/// Java `public JavaInsnData insn()`.
	// JAVA: returns the (mutable) instruction object; decoders call its setters through this
	// accessor (`state.insn().setTarget(..)`), so the Rust accessor hands out `&mut`.
	pub fn insn(&mut self) -> &mut JavaInsnData {
		self.insn_mut()
	}

	/// Mutable access to the current instruction (same object as [`Self::insn`]).
	pub fn insn_mut(&mut self) -> &mut JavaInsnData {
		self.insn.as_mut().expect("NPE: CodeDecodeState.insn is null")
	}

	/// Shared access to the current instruction, for reads from `&self` contexts.
	pub fn insn_ref(&self) -> &JavaInsnData {
		self.insn.as_ref().expect("NPE: CodeDecodeState.insn is null")
	}

	/// Java `public void setInsn(JavaInsnData insn)`.
	pub fn set_insn(&mut self, insn: JavaInsnData) {
		self.insn = Some(insn);
	}

	// JAVA: no counterpart (Java never clears `insn`). Moves the instruction back out of the
	// state; `JavaInsnData`'s decode/skip guard uses it to take the insn back after the decoder
	// call (see the struct comment).
	pub fn take_insn(&mut self) -> Option<JavaInsnData> {
		self.insn.take()
	}

	/// Java `public DataReader reader()`.
	pub fn reader(&self) -> &DataReader {
		&self.reader
	}

	/// Java `public JavaClassData clsData()`.
	// JAVA: returns the aliased reference -> the `Shared` handle (callers `.get_ref()` / `.clone()`).
	pub fn cls_data(&self) -> &Shared<JavaClassData> {
		&self.cls_data
	}

	/// Java `public CodeDecodeState local(int arg, int local)`: returns `this`.
	pub fn local(&mut self, arg: i32, local: i32) -> &mut Self {
		// JAVA: receiver `insn` read (NPE if null) before the argument is evaluated.
		self.insn_ref();
		let reg = self.local_to_reg(local);
		self.insn_mut().set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState pop(int arg)`: returns `this`.
	pub fn pop(&mut self, arg: i32) -> &mut Self {
		// JAVA: `insn.setArgReg(arg, stack.pop())`: the receiver `insn` is read (NPE if null)
		// before the argument mutates the stack.
		self.insn_ref();
		let reg = self.stack.pop();
		self.insn_mut().set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState peek(int arg)`: returns `this`.
	pub fn peek(&mut self, arg: i32) -> &mut Self {
		let reg = self.stack.peek();
		self.insn_mut().set_arg_reg(arg, reg);
		self
	}

	/// Java `public StackValueType peekType(int at)`.
	pub fn peek_type(&self, at: i32) -> StackValueType {
		self.stack.peek_type_at(at)
	}

	/// Java `public CodeDecodeState peekFrom(int pos, int arg)`: returns `this`.
	pub fn peek_from(&mut self, pos: i32, arg: i32) -> &mut Self {
		let reg = self.stack.peek_at(pos);
		self.insn_mut().set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState push(int arg)`: returns `this`.
	pub fn push_int(&mut self, arg: i32) -> &mut Self {
		// JAVA: receiver `insn` read (NPE if null) before `stack.push(..)` mutates the stack.
		self.insn_ref();
		let reg = self.stack.push(StackValueType::NARROW);
		self.insn_mut().set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState push(int arg, StackValueType type)`: returns `this`.
	pub fn push_int_stack_value_type(&mut self, arg: i32, r#type: StackValueType) -> &mut Self {
		self.insn_ref();
		let reg = self.stack.push(r#type);
		self.insn_mut().set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState pushWide(int arg)`: returns `this`.
	pub fn push_wide(&mut self, arg: i32) -> &mut Self {
		self.insn_ref();
		let reg = self.stack.push(StackValueType::WIDE);
		self.insn_mut().set_arg_reg(arg, reg);
		self
	}

	/// Java `public int insert(int pos, StackValueType type)`.
	pub fn insert(&mut self, pos: i32, r#type: StackValueType) -> i32 {
		self.stack.insert(pos, r#type)
	}

	/// Java `public void discard()`.
	pub fn discard(&mut self) {
		self.stack.pop();
	}

	/// Java `public void discardWord()`.
	pub fn discard_word(&mut self) {
		let r#type = self.stack.peek_type_at(0);
		self.stack.pop();
		if r#type == StackValueType::NARROW {
			self.stack.pop();
		}
	}

	/// Java `public CodeDecodeState clear()`: returns `this`.
	pub fn clear(&mut self) -> &mut Self {
		self.stack.clear();
		self
	}

	/// Java `public int push(String type)`.
	pub fn push_string(&mut self, r#type: &JStr) -> i32 {
		let sv_type = self.get_sv_type(r#type);
		self.stack.push(sv_type)
	}

	/// Java `public void jump(int offset)`.
	///
	/// Must be after all pop and push
	pub fn jump(&mut self, offset: i32) {
		let insn = self.insn_mut();
		let jump_offset = insn.get_offset().wrapping_add(offset);
		insn.set_target(jump_offset);
		self.register_jump(jump_offset);
	}

	/// Java `public CodeDecodeState idx(int idx)`: returns `this`.
	pub fn idx(&mut self, idx: i32) -> &mut Self {
		self.insn_mut().set_index(idx);
		self
	}

	/// Java `public CodeDecodeState lit(long lit)`: returns `this`.
	pub fn lit(&mut self, lit: i64) -> &mut Self {
		self.insn_mut().set_literal(lit);
		self
	}

	/// Java `private int localToReg(int local)`.
	fn local_to_reg(&self, local: i32) -> i32 {
		self.max_stack.wrapping_add(local)
	}

	/// Java `public StackValueType fieldType()`.
	pub fn field_type(&self) -> StackValueType {
		// JAVA: `insn.constPoolReader().getFieldType(insn().getIndex())`, where
		// `JavaInsnData.constPoolReader()` is `state.clsData().getConstPoolReader()` and the insn's
		// `state` is this object; read the pool through `self.cls_data` directly (same object, no
		// back-reference from the insn needed). The insn is still dereferenced first (NPE order).
		let index = self.insn_ref().get_index();
		// JAVA: `getFieldType` is nullable; `type.equals(..)` in getSVType NPEs on null.
		let r#type = self.cls_data.get_ref().get_const_pool_reader().get_field_type(index);
		let r#type = r#type.expect("NPE: CodeDecodeState.fieldType: field type is null");
		self.get_sv_type(&r#type)
	}

	/// Java `public StackValueType getSVType(String type)`.
	pub fn get_sv_type(&self, r#type: &JStr) -> StackValueType {
		if *r#type == "J" || *r#type == "D" {
			return StackValueType::WIDE;
		}
		StackValueType::NARROW
	}

	/// Java `public int u1()`.
	pub fn u1(&self) -> i32 {
		self.reader.read_u1()
	}

	/// Java `public int u2()`.
	pub fn u2(&self) -> i32 {
		self.reader.read_u2()
	}

	/// Java `public int s1()`.
	pub fn s1(&self) -> i32 {
		self.reader.read_s1()
	}

	/// Java `public int s2()`.
	pub fn s2(&self) -> i32 {
		self.reader.read_s2()
	}
}
