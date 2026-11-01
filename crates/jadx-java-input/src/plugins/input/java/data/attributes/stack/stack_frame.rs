// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackFrame.java

use super::stack_frame_type::StackFrameType;
use super::stack_value_type::StackValueType;

/// Java `public class StackFrame`.
// JAVA: no equals/hashCode override; frames are only stored in a map keyed by offset and
// referenced as `prevFrame` (OWNERSHIP.tsv: held by value), so a plain value struct suffices.
#[derive(Clone, Debug)]
pub struct StackFrame {
	offset: i32,
	r#type: StackFrameType,

	stack_size: i32,
	// JAVA: `StackValueType[] stackValueTypes` defaults to null (not set by every reader branch).
	stack_value_types: Option<Box<[StackValueType]>>,
	locals_count: i32,
}

impl StackFrame {
	/// Java `public StackFrame(int offset, StackFrameType type)`.
	pub fn new(offset: i32, r#type: StackFrameType) -> Self {
		StackFrame {
			offset,
			r#type,
			// JAVA: int fields default to 0, reference fields to null.
			stack_size: 0,
			stack_value_types: None,
			locals_count: 0,
		}
	}

	pub fn get_offset(&self) -> i32 {
		self.offset
	}

	pub fn get_type(&self) -> StackFrameType {
		self.r#type
	}

	pub fn get_locals_count(&self) -> i32 {
		self.locals_count
	}

	pub fn set_locals_count(&mut self, locals_count: i32) {
		self.locals_count = locals_count;
	}

	pub fn get_stack_size(&self) -> i32 {
		self.stack_size
	}

	pub fn set_stack_size(&mut self, stack_size: i32) {
		self.stack_size = stack_size;
	}

	/// Java `public StackValueType[] getStackValueTypes()`; `None` is Java `null`.
	pub fn get_stack_value_types(&self) -> Option<&[StackValueType]> {
		self.stack_value_types.as_deref()
	}

	pub fn set_stack_value_types(&mut self, stack_value_types: Option<Box<[StackValueType]>>) {
		self.stack_value_types = stack_value_types;
	}
}
