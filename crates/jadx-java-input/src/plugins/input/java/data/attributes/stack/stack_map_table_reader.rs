// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackMapTableReader.java

use std::sync::Arc;

use jadx_java::java::util::HashMap;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::stack::stack_frame::StackFrame;
use crate::plugins::input::java::data::attributes::stack::stack_frame_type::StackFrameType;
use crate::plugins::input::java::data::attributes::stack::type_info_reader;
use crate::plugins::input::java::data::attributes::types::stack_map_table_attr::StackMapTableAttr;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public class StackMapTableReader implements IJavaAttributeReader`.
pub struct StackMapTableReader;

impl StackMapTableReader {
	pub fn new() -> StackMapTableReader {
		StackMapTableReader
	}

	/// Java `private StackFrame readFrame(DataReader reader, StackFrame prevFrame)`.
	fn read_frame(&self, reader: &DataReader, prev_frame: Option<&StackFrame>) -> StackFrame {
		let type_data = reader.read_u1();
		let frame_type = StackFrameType::get_type(type_data);
		// JAVA: FRAME_READERS.get(frameType) -- every StackFrameType has a reader; a null
		// frameType (unmapped tag) has none
		let frame_reader: Option<fn(&mut FrameContext<'_>)> = match frame_type {
			Some(StackFrameType::SAME_FRAME) => Some(|c| read_same(c, false)),
			Some(StackFrameType::SAME_FRAME_EXTENDED) => Some(|c| read_same(c, true)),
			Some(StackFrameType::SAME_LOCALS_1_STACK) => Some(|c| read_sl1s(c, false)),
			Some(StackFrameType::SAME_LOCALS_1_STACK_EXTENDED) => Some(|c| read_sl1s(c, true)),
			Some(StackFrameType::CHOP) => Some(read_chop),
			Some(StackFrameType::APPEND) => Some(read_append),
			Some(StackFrameType::FULL) => Some(read_full),
			None => None,
		};
		let Some(frame_reader) = frame_reader else {
			java_class_parse_exception::throw_new(format!(
				"Found unsupported stack frame type: {}",
				frame_type.map(|t| t.name()).unwrap_or("null")
			));
		};
		let mut frame_context = FrameContext::new(reader, type_data, prev_frame);
		frame_reader(&mut frame_context);
		frame_context.frame.expect("NPE: Objects.requireNonNull(frameContext.getFrame())")
	}
}

impl IJavaAttributeReader for StackMapTableReader {
	/// Java `public IJavaAttribute read(JavaClassData clsData, DataReader reader)`.
	fn read(&self, _cls_data: &JavaClassData, reader: &DataReader) -> Option<IJavaAttribute> {
		let count = reader.read_u2();
		// JAVA: new HashMap<>(count, 1)
		let mut map: HashMap<i32, StackFrame> = HashMap::with_capacity(count as usize);
		let mut prev_frame: Option<StackFrame> = None;
		for _ in 0..count {
			let frame = self.read_frame(reader, prev_frame.as_ref());
			map.insert(frame.get_offset(), frame.clone());
			prev_frame = Some(frame);
		}
		Some(IJavaAttribute::StackMapTableAttr(Arc::new(StackMapTableAttr::new(map))))
	}
}

/// Java `private static void readSame(FrameContext context, boolean extended)`.
fn read_same(context: &mut FrameContext<'_>, extended: bool) {
	let offset_delta: i32;
	let type_: StackFrameType;
	if extended {
		type_ = StackFrameType::SAME_FRAME_EXTENDED;
		offset_delta = context.data_reader.read_u2();
	} else {
		type_ = StackFrameType::SAME_FRAME;
		offset_delta = context.type_data;
	}
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), type_);
	frame.set_stack_size(0);
	frame.set_locals_count(get_prev_locals_count(context));
	context.frame = Some(frame);
}

/// Java `private static void readSL1S(FrameContext context, boolean extended)`.
fn read_sl1s(context: &mut FrameContext<'_>, extended: bool) {
	let reader = context.data_reader;
	let offset_delta: i32;
	let type_: StackFrameType;
	if extended {
		type_ = StackFrameType::SAME_LOCALS_1_STACK_EXTENDED;
		offset_delta = reader.read_u2();
	} else {
		type_ = StackFrameType::SAME_LOCALS_1_STACK;
		offset_delta = context.type_data - 64;
	}
	let stack_types = type_info_reader::read_type_info_list(reader, 1);
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), type_);
	frame.set_stack_size(1);
	frame.set_stack_value_types(stack_types);
	frame.set_locals_count(get_prev_locals_count(context));
	context.frame = Some(frame);
}

/// Java `private static void readChop(FrameContext context)`.
fn read_chop(context: &mut FrameContext<'_>) {
	let k = 251 - context.type_data;
	let offset_delta = context.data_reader.read_u2();
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), StackFrameType::CHOP);
	frame.set_stack_size(0);
	frame.set_locals_count(get_prev_locals_count(context) - k);
	context.frame = Some(frame);
}

/// Java `private static void readAppend(FrameContext context)`.
fn read_append(context: &mut FrameContext<'_>) {
	let reader = context.data_reader;
	let k = context.type_data - 251;
	let offset_delta = reader.read_u2();
	type_info_reader::skip_type_info_list(reader, k);
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), StackFrameType::APPEND);
	frame.set_stack_size(0);
	frame.set_locals_count(get_prev_locals_count(context) - k);
	context.frame = Some(frame);
}

/// Java `private static void readFull(FrameContext context)`.
fn read_full(context: &mut FrameContext<'_>) {
	let reader = context.data_reader;
	let offset_delta = reader.read_u2();
	let locals_count = reader.read_u2();
	type_info_reader::skip_type_info_list(reader, locals_count);
	let stack_size = reader.read_u2();
	let stack_types = type_info_reader::read_type_info_list(reader, stack_size);

	let mut frame = StackFrame::new(calc_offset(context, offset_delta), StackFrameType::FULL);
	frame.set_locals_count(locals_count);
	frame.set_stack_size(stack_size);
	frame.set_stack_value_types(stack_types);
	context.frame = Some(frame);
}

/// Java `private static int calcOffset(FrameContext context, int offsetDelta)`.
fn calc_offset(context: &FrameContext<'_>, offset_delta: i32) -> i32 {
	match context.prev_frame {
		None => offset_delta,
		Some(prev_frame) => prev_frame.get_offset() + offset_delta + 1,
	}
}

/// Java `private static int getPrevLocalsCount(FrameContext context)`.
fn get_prev_locals_count(context: &FrameContext<'_>) -> i32 {
	match context.prev_frame {
		None => 0,
		Some(prev_frame) => prev_frame.get_locals_count(),
	}
}

/// Java `private static final class FrameContext`.
struct FrameContext<'a> {
	data_reader: &'a DataReader,
	type_data: i32,
	prev_frame: Option<&'a StackFrame>,

	frame: Option<StackFrame>,
}

impl<'a> FrameContext<'a> {
	fn new(data_reader: &'a DataReader, type_data: i32, prev_frame: Option<&'a StackFrame>) -> FrameContext<'a> {
		FrameContext { data_reader, type_data, prev_frame, frame: None }
	}
}
