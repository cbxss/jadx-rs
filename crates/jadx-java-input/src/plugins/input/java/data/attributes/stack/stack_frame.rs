// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackFrame.java

use crate::plugins::input::java::data::attributes::stack::stack_frame_type::StackFrameType;
use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;

/// Java `public class StackFrame`.
#[derive(Clone, Debug)]
pub struct StackFrame {
	offset: i32,
	type_: StackFrameType,

	stack_size: i32,
	stack_value_types: Option<Vec<StackValueType>>,
	locals_count: i32,
}

impl StackFrame {
	/// Java `public StackFrame(int offset, StackFrameType type)`.
	pub fn new(offset: i32, type_: StackFrameType) -> StackFrame {
		StackFrame { offset, type_, stack_size: 0, stack_value_types: None, locals_count: 0 }
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset
	}

	/// Java `public StackFrameType getType()`.
	pub fn get_type(&self) -> StackFrameType {
		self.type_
	}

	/// Java `public int getLocalsCount()`.
	pub fn get_locals_count(&self) -> i32 {
		self.locals_count
	}

	/// Java `public void setLocalsCount(int localsCount)`.
	pub fn set_locals_count(&mut self, locals_count: i32) {
		self.locals_count = locals_count;
	}

	/// Java `public int getStackSize()`.
	pub fn get_stack_size(&self) -> i32 {
		self.stack_size
	}

	/// Java `public void setStackSize(int stackSize)`.
	pub fn set_stack_size(&mut self, stack_size: i32) {
		self.stack_size = stack_size;
	}

	/// Java `public StackValueType[] getStackValueTypes()`.
	pub fn get_stack_value_types(&self) -> Option<&[StackValueType]> {
		self.stack_value_types.as_deref()
	}

	/// Java `public void setStackValueTypes(StackValueType[] stackValueTypes)`.
	pub fn set_stack_value_types(&mut self, stack_value_types: Vec<StackValueType>) {
		self.stack_value_types = Some(stack_value_types);
	}
}
