// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/StackState.java

use jadx_java::java::lang::{aset, System};
use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::stack::stack_frame::StackFrame;
use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;

/// Java `public class StackState`: the decoder's operand stack, tracking only the narrow/wide
/// kind of each slot.
// JAVA: no equals/hashCode override; held by value (OWNERSHIP.tsv: CodeDecodeState.stack,
// CodeDecodeState.jumpStack), and `copy()` is an explicit deep copy, so a plain value struct.
#[derive(Debug)]
pub struct StackState {
	pos: i32,
	stack: Box<[StackValueType]>,
}

impl StackState {
	/// Java `public StackState(int maxStack)`.
	// JAVA: `new StackValueType[maxStack]` is null-filled; OWNERSHIP.tsv types the elements as
	// non-null `StackValueType`, so the slots start as `NARROW`. Slots `0..=pos` are always
	// written before they are read (push/insert/fillFromFrame), so this is only observable in
	// `toString` when `pos + 1 < 0` (prints `NARROW` where Java prints `null`).
	// A negative `maxStack` (Java NegativeArraySizeException) panics on the allocation here.
	pub fn new_int(max_stack: i32) -> Self {
		StackState {
			pos: -1,
			stack: vec![StackValueType::NARROW; max_stack as usize].into_boxed_slice(),
		}
	}

	/// Java `private StackState(int pos, StackValueType[] stack)`.
	fn new_int_stack_value_type_arr(pos: i32, stack: Box<[StackValueType]>) -> Self {
		StackState { pos, stack }
	}

	/// Java `public StackState copy()`.
	pub fn copy(&self) -> StackState {
		// JAVA: Arrays.copyOf(stack, stack.length)
		StackState::new_int_stack_value_type_arr(self.pos, self.stack.clone())
	}

	/// Java `public StackState fillFromFrame(StackFrame frame)`: returns `this`.
	pub fn fill_from_frame(&mut self, frame: &StackFrame) -> &mut Self {
		let stack_size = frame.get_stack_size();
		self.pos = stack_size - 1;
		if stack_size > 0 {
			// JAVA: System.arraycopy(frame.getStackValueTypes(), 0, this.stack, 0, stackSize);
			// null source -> NPE, too-short arrays -> the JDK's ArrayIndexOutOfBoundsException.
			let src = frame.get_stack_value_types().expect("NPE: StackFrame.getStackValueTypes() is null");
			System::arraycopy(src, 0, &mut self.stack, 0, stack_size);
		}
		self
	}

	pub fn peek(&self) -> i32 {
		self.pos
	}

	pub fn peek_at(&self, at: i32) -> i32 {
		self.pos - at
	}

	pub fn peek_type_at(&self, at: i32) -> StackValueType {
		let p = self.pos - at;
		if self.check_stack_index(p) {
			return self.stack[p as usize];
		}
		StackValueType::NARROW
	}

	pub fn insert(&mut self, at: i32, r#type: StackValueType) -> i32 {
		let p = self.pos - at;
		// JAVA: System.arraycopy(stack, p, stack, p + 1, at); overlapping copy (memmove semantics);
		// then `stack[p] = type`, a `StackValueType[]` store. Bad indices throw the JDK's
		// ArrayIndexOutOfBoundsException (`push` can leave `pos == stack.length`).
		System::arraycopy_within(&mut self.stack, p, p.wrapping_add(1), at);
		aset(&mut self.stack, p, r#type);
		self.pos = self.pos.wrapping_add(1);
		p
	}

	pub fn push(&mut self, r#type: StackValueType) -> i32 {
		// JAVA: `int p = ++pos;`
		self.pos += 1;
		let p = self.pos;
		if self.check_stack_index(p) {
			self.stack[p as usize] = r#type;
		}
		p
	}

	fn check_stack_index(&self, p: i32) -> bool {
		p >= 0 && (p as usize) < self.stack.len()
	}

	pub fn pop(&mut self) -> i32 {
		// JAVA: `return pos--;` (post-decrement: returns the old value)
		let p = self.pos;
		self.pos -= 1;
		p
	}

	pub fn clear(&mut self) {
		self.pos = -1;
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		let size = self.pos + 1;
		let arr: String = if size == 0 {
			"empty".to_string()
		} else if size > 0 && (size as usize) < self.stack.len() {
			// JAVA: Arrays.toString(Arrays.copyOf(stack, size))
			arrays_to_string(&self.stack[..size as usize])
		} else {
			format!("{} (max)", arrays_to_string(&self.stack))
		};
		JStr::from(format!("Stack: {}: {}", size, arr))
	}
}

/// `Arrays.toString(Object[])`: `[a, b, c]`, `[]` for an empty array.
fn arrays_to_string(a: &[StackValueType]) -> String {
	let mut s = String::from("[");
	for (i, t) in a.iter().enumerate() {
		if i > 0 {
			s.push_str(", ");
		}
		s.push_str(t.name());
	}
	s.push(']');
	s
}

jadx_core::java_to_string_no_cx!(StackState);

#[cfg(test)]
mod tests {
	use super::*;
	use crate::plugins::input::java::data::attributes::stack::stack_frame_type::StackFrameType;
	use jadx_java::java::exceptions::{java_try, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION};

	fn aioobe(f: impl FnOnce()) -> String {
		let e = java_try(|| {
			f();
			Ok(())
		})
		.unwrap_err();
		assert!(e.is_instance_of(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION));
		e.get_message().unwrap().to_string()
	}

	/// `push` past `maxStack` skips the store but still moves `pos`; a following `insert` throws
	/// in Java's `System.arraycopy` (StackState.java:52).
	#[test]
	fn insert_after_overflow_is_arraycopy_aioobe() {
		let mut s = StackState::new_int(2);
		s.push(StackValueType::NARROW);
		s.push(StackValueType::NARROW);
		s.push(StackValueType::WIDE);
		assert_eq!(
			aioobe(|| {
				s.insert(1, StackValueType::WIDE);
			}),
			"arraycopy: last destination index 3 out of bounds for object array[2]"
		);
		// in range: memmove then store
		let mut s = StackState::new_int(3);
		s.push(StackValueType::WIDE);
		s.push(StackValueType::NARROW);
		assert_eq!(s.insert(1, StackValueType::NARROW), 0);
		assert_eq!(s.to_jstring().to_string(), "Stack: 3: [NARROW, WIDE, NARROW] (max)");
	}

	/// A frame larger than `maxStack` (StackState.java:29).
	#[test]
	fn fill_from_larger_frame_is_arraycopy_aioobe() {
		let mut f = StackFrame::new(0, StackFrameType::FULL);
		f.set_stack_size(3);
		f.set_stack_value_types(Some(vec![StackValueType::NARROW; 3].into_boxed_slice()));
		let mut s = StackState::new_int(2);
		assert_eq!(
			aioobe(|| {
				s.fill_from_frame(&f);
			}),
			"arraycopy: last destination index 3 out of bounds for object array[2]"
		);
	}
}
