// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/StackState.java

use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::stack::stack_frame::StackFrame;
use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;

/// Java `public class StackState`. The array starts filled with nulls (`None`).
#[derive(Clone, Debug)]
pub struct StackState {
	pos: i32,
	stack: Vec<Option<StackValueType>>,
}

impl StackState {
	/// Java `public StackState(int maxStack)`.
	pub fn new(max_stack: i32) -> StackState {
		StackState { pos: -1, stack: vec![None; max_stack as usize] }
	}

	/// Java `public StackState copy()`.
	pub fn copy(&self) -> StackState {
		StackState { pos: self.pos, stack: self.stack.clone() }
	}

	/// Java `public StackState fillFromFrame(StackFrame frame)`: returns `this`.
	pub fn fill_from_frame(mut self, frame: &StackFrame) -> StackState {
		let stack_size = frame.get_stack_size();
		self.pos = stack_size - 1;
		if stack_size > 0 {
			// JAVA: System.arraycopy(frame.getStackValueTypes(), 0, this.stack, 0, stackSize)
			let src = frame.get_stack_value_types().expect("NPE: StackFrame.stackValueTypes");
			for i in 0..stack_size as usize {
				self.stack[i] = Some(src[i]);
			}
		}
		self
	}

	/// Java `public int peek()`.
	pub fn peek(&self) -> i32 {
		self.pos
	}

	/// Java `public int peekAt(int at)`.
	pub fn peek_at(&self, at: i32) -> i32 {
		self.pos - at
	}

	/// Java `public StackValueType peekTypeAt(int at)`: may return null (an unset slot).
	pub fn peek_type_at(&self, at: i32) -> Option<StackValueType> {
		let p = self.pos - at;
		if self.check_stack_index(p) {
			return self.stack[p as usize];
		}
		Some(StackValueType::NARROW)
	}

	/// Java `public int insert(int at, StackValueType type)`.
	pub fn insert(&mut self, at: i32, type_: StackValueType) -> i32 {
		let p = self.pos - at;
		// JAVA: System.arraycopy(stack, p, stack, p + 1, at)
		let p_u = p as usize;
		let at_u = at as usize;
		if p < 0 || p_u + 1 + at_u > self.stack.len() {
			panic!("IndexOutOfBoundsException: arraycopy: last destination index {} out of bounds for length {}", p + 1 + at, self.stack.len());
		}
		self.stack.copy_within(p_u..p_u + at_u, p_u + 1);
		self.stack[p_u] = Some(type_);
		self.pos += 1;
		p
	}

	/// Java `public int push(StackValueType type)`.
	/// The array slot may receive null (`peekTypeAt` result passed on), hence `Into<Option<..>>`.
	pub fn push(&mut self, type_: impl Into<Option<StackValueType>>) -> i32 {
		self.pos += 1;
		let p = self.pos;
		if self.check_stack_index(p) {
			self.stack[p as usize] = type_.into();
		}
		p
	}

	/// Java `private boolean checkStackIndex(int p)`.
	fn check_stack_index(&self, p: i32) -> bool {
		p >= 0 && (p as usize) < self.stack.len()
	}

	/// Java `public int pop()`.
	pub fn pop(&mut self) -> i32 {
		let p = self.pos;
		self.pos -= 1;
		p
	}

	/// Java `public void clear()`.
	pub fn clear(&mut self) {
		self.pos = -1;
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		fn arr(items: &[Option<StackValueType>]) -> String {
			let parts: Vec<&str> = items.iter().map(|t| t.map(|t| t.name()).unwrap_or("null")).collect();
			format!("[{}]", parts.join(", "))
		}
		let size = self.pos + 1;
		let arr_str = if size == 0 {
			"empty".to_string()
		} else if size > 0 && (size as usize) < self.stack.len() {
			arr(&self.stack[..size as usize])
		} else {
			format!("{} (max)", arr(&self.stack))
		};
		JStr::from(format!("Stack: {}: {}", size, arr_str))
	}
}
