// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/CodeDecodeState.java

use std::sync::Arc;

use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::util::{HashMap, HashSet};
use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;
use crate::plugins::input::java::data::attributes::types::stack_map_table_attr::{self, StackMapTableAttr};
use crate::plugins::input::java::data::code::java_insn_data::JavaInsnData;
use crate::plugins::input::java::data::code::stack_state::StackState;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class CodeDecodeState`.
///
/// `insn` is the one reused `JavaInsnData` of the decode loop (`setInsn` right after
/// construction). Java's insn keeps a back-reference to this state; here the state owns the insn
/// and `InsnData` is implemented on the state (see `java_insn_data.rs`).
pub struct CodeDecodeState {
	cls_data: JavaClassData,
	reader: DataReader,
	max_stack: i32,
	exc_handlers: HashSet<i32>,
	stack_map_table: Arc<StackMapTableAttr>,
	jump_stack: HashMap<i32, StackState>, // save current stack for jump target

	pub(crate) insn: JavaInsnData,
	stack: StackState,
	exc_handler: bool,
}

impl CodeDecodeState {
	/// Java `public CodeDecodeState(JavaClassData clsData, DataReader reader, int maxStack,
	/// Set<Integer> excHandlers, @Nullable StackMapTableAttr stackMapTable)` followed by
	/// `setInsn(new JavaInsnData(state))`.
	pub fn new(
		cls_data: JavaClassData,
		reader: DataReader,
		max_stack: i32,
		exc_handlers: HashSet<i32>,
		stack_map_table: Option<Arc<StackMapTableAttr>>,
	) -> CodeDecodeState {
		CodeDecodeState {
			cls_data,
			reader,
			max_stack,
			exc_handlers,
			stack: StackState::new(max_stack),
			// JAVA: Utils.getOrElse(stackMapTable, StackMapTableAttr.EMPTY)
			stack_map_table: stack_map_table.unwrap_or_else(|| stack_map_table_attr::EMPTY.clone()),
			jump_stack: HashMap::new(),
			insn: JavaInsnData::new(),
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
		let stack_state = self.jump_stack.get(&offset);
		if let Some(stack_state) = stack_state {
			return Some(stack_state.copy());
		}
		let frame = self.stack_map_table.get_for(offset);
		if let Some(frame) = frame {
			return Some(StackState::new(self.max_stack).fill_from_frame(frame));
		}
		None
	}

	/// Java `public void registerJump(int jumpOffset)`.
	pub fn register_jump(&mut self, jump_offset: i32) {
		if !self.jump_stack.contains_key(&jump_offset) {
			self.jump_stack.insert(jump_offset, self.stack.copy());
		}
	}

	/// Java `public void decoded()`.
	pub fn decoded(&mut self) {
		if self.exc_handler && self.insn.get_opcode() == Opcode::MOVE {
			// replace first 'move' in exception handler with 'move-exception'
			self.insn.set_opcode(Opcode::MOVE_EXCEPTION);
			self.insn.set_regs_count(1);
		}
	}

	/// Java `public JavaInsnData insn()`.
	pub fn insn(&mut self) -> &mut JavaInsnData {
		&mut self.insn
	}

	/// Java `public DataReader reader()`.
	pub fn reader(&self) -> &DataReader {
		&self.reader
	}

	/// Java `public JavaClassData clsData()`.
	pub fn cls_data(&self) -> &JavaClassData {
		&self.cls_data
	}

	/// Java `public CodeDecodeState local(int arg, int local)`.
	pub fn local(&mut self, arg: i32, local: i32) -> &mut Self {
		let reg = self.local_to_reg(local);
		self.insn.set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState pop(int arg)`.
	pub fn pop(&mut self, arg: i32) -> &mut Self {
		let reg = self.stack.pop();
		self.insn.set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState peek(int arg)`.
	pub fn peek(&mut self, arg: i32) -> &mut Self {
		let reg = self.stack.peek();
		self.insn.set_arg_reg(arg, reg);
		self
	}

	/// Java `public StackValueType peekType(int at)` (null for an unset slot).
	pub fn peek_type(&self, at: i32) -> Option<StackValueType> {
		self.stack.peek_type_at(at)
	}

	/// Java `public CodeDecodeState peekFrom(int pos, int arg)`.
	pub fn peek_from(&mut self, pos: i32, arg: i32) -> &mut Self {
		let reg = self.stack.peek_at(pos);
		self.insn.set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState push(int arg)`.
	pub fn push_int(&mut self, arg: i32) -> &mut Self {
		let reg = self.stack.push(StackValueType::NARROW);
		self.insn.set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState push(int arg, StackValueType type)`.
	pub fn push_int_stack_value_type(&mut self, arg: i32, type_: impl Into<Option<StackValueType>>) -> &mut Self {
		let reg = self.stack.push(type_);
		self.insn.set_arg_reg(arg, reg);
		self
	}

	/// Java `public CodeDecodeState pushWide(int arg)`.
	pub fn push_wide(&mut self, arg: i32) -> &mut Self {
		let reg = self.stack.push(StackValueType::WIDE);
		self.insn.set_arg_reg(arg, reg);
		self
	}

	/// Java `public int insert(int pos, StackValueType type)`.
	pub fn insert(&mut self, pos: i32, type_: StackValueType) -> i32 {
		self.stack.insert(pos, type_)
	}

	/// Java `public void discard()`.
	pub fn discard(&mut self) {
		self.stack.pop();
	}

	/// Java `public void discardWord()`.
	pub fn discard_word(&mut self) {
		let type_ = self.stack.peek_type_at(0);
		self.stack.pop();
		if type_ == Some(StackValueType::NARROW) {
			self.stack.pop();
		}
	}

	/// Java `public CodeDecodeState clear()`.
	pub fn clear(&mut self) -> &mut Self {
		self.stack.clear();
		self
	}

	/// Java `public int push(String type)`.
	pub fn push_string(&mut self, type_: &JStr) -> i32 {
		let sv_type = self.get_sv_type(type_);
		self.stack.push(sv_type)
	}

	/// Must be after all pop and push
	///
	/// Java `public void jump(int offset)`.
	pub fn jump(&mut self, offset: i32) {
		let jump_offset = self.insn.get_offset().wrapping_add(offset);
		self.insn.set_target(jump_offset);
		self.register_jump(jump_offset);
	}

	/// Java `public CodeDecodeState idx(int idx)`.
	pub fn idx(&mut self, idx: i32) -> &mut Self {
		self.insn.set_index(idx);
		self
	}

	/// Java `public CodeDecodeState lit(long lit)`.
	pub fn lit(&mut self, lit: i64) -> &mut Self {
		self.insn.set_literal(lit);
		self
	}

	/// Java `private int localToReg(int local)`.
	fn local_to_reg(&self, local: i32) -> i32 {
		self.max_stack + local
	}

	/// Java `public StackValueType fieldType()`.
	pub fn field_type(&self) -> StackValueType {
		let type_ = self
			.cls_data
			.get_const_pool_reader()
			.get_field_type(self.insn.get_index())
			.expect("NPE: CodeDecodeState.getSVType(null)");
		self.get_sv_type(&type_)
	}

	/// Java `public StackValueType getSVType(String type)`.
	pub fn get_sv_type(&self, type_: &JStr) -> StackValueType {
		if *type_ == JStr::from("J") || *type_ == JStr::from("D") {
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
