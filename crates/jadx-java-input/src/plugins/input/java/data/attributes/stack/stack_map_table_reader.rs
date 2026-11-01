// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackMapTableReader.java

use std::sync::LazyLock;

use jadx_java::java::exceptions::throw;
use jadx_java::java::util::{EnumMap, HashMap};
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use super::stack_frame::StackFrame;
use super::stack_frame_type::StackFrameType;
use super::type_info_reader::TypeInfoReader;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::types::stack_map_table_attr::StackMapTableAttr;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public class StackMapTableReader implements IJavaAttributeReader` (stateless).
pub struct StackMapTableReader;

impl StackMapTableReader {
	/// Java implicit default constructor.
	pub fn new() -> Self {
		StackMapTableReader
	}
}

impl Default for StackMapTableReader {
	fn default() -> Self {
		StackMapTableReader::new()
	}
}

impl IJavaAttributeReader for StackMapTableReader {
	fn read(&self, _cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		let count = reader.read_u2();
		// JAVA: `new HashMap<>(count, 1)`: the load factor 1 only changes when the table resizes;
		// the map is only looked up (`StackMapTableAttr.getFor`), never iterated, so the default
		// load factor is unobservable. `count` comes from readU2, so it is in 0..=0xFFFF.
		let mut map: HashMap<i32, StackFrame> = HashMap::with_capacity(count as usize);
		let mut prev_frame: Option<StackFrame> = None;
		for _i in 0..count {
			let frame = self.read_frame(reader, prev_frame.as_ref());
			// JAVA: the same frame object is both stored in the map and kept as `prevFrame`; frames
			// are never mutated after `readFrame` returns, so a copy is equivalent.
			map.insert(frame.get_offset(), frame.clone());
			prev_frame = Some(frame);
		}
		Shared::new(StackMapTableAttr::new(map)).upcast(|a| a as _)
	}
}

/// Java `Consumer<FrameContext>`.
type FrameReader = fn(&mut FrameContext<'_>);

/// Java `private static final Map<StackFrameType, Consumer<FrameContext>> FRAME_READERS = registerReaders();`
static FRAME_READERS: LazyLock<EnumMap<StackFrameType, FrameReader>> = LazyLock::new(register_readers);

fn register_readers() -> EnumMap<StackFrameType, FrameReader> {
	let mut map: EnumMap<StackFrameType, FrameReader> = EnumMap::new();
	map.put(StackFrameType::SAME_FRAME, |context| read_same(context, false));
	map.put(StackFrameType::SAME_FRAME_EXTENDED, |context| read_same(context, true));
	map.put(StackFrameType::SAME_LOCALS_1_STACK, |context| read_sl1s(context, false));
	map.put(StackFrameType::SAME_LOCALS_1_STACK_EXTENDED, |context| read_sl1s(context, true));
	map.put(StackFrameType::CHOP, read_chop);
	map.put(StackFrameType::APPEND, read_append);
	map.put(StackFrameType::FULL, read_full);
	map
}

impl StackMapTableReader {
	fn read_frame(&self, reader: &DataReader, prev_frame: Option<&StackFrame>) -> StackFrame {
		let type_data = reader.read_u1();
		let frame_type: Option<StackFrameType> = StackFrameType::get_type(type_data);
		// JAVA: `EnumMap.get(null)` returns null (no NPE), so a null frame type falls into the
		// unsupported branch below.
		let frame_reader: Option<FrameReader> = frame_type.and_then(|t| FRAME_READERS.get(t).copied());
		let frame_reader = match frame_reader {
			Some(r) => r,
			None => {
				// JAVA: `"..." + frameType` prints "null" for a null enum, else `name()`.
				let type_str = match frame_type {
					Some(t) => t.name(),
					None => "null",
				};
				throw(java_class_parse_exception::new_string(JStr::from(format!(
					"Found unsupported stack frame type: {}",
					type_str
				))));
			}
		};
		// JAVA: the context holds the same `DataReader` reference (Rust `alias()` = shared offset).
		let mut frame_context = FrameContext::new(reader.alias(), type_data, prev_frame);
		frame_reader(&mut frame_context);
		// JAVA: `Objects.requireNonNull(frameContext.getFrame())`; the context is dropped here, so
		// the frame is moved out instead of copied.
		frame_context.frame.take().expect("NPE: Objects.requireNonNull(frameContext.getFrame())")
	}
}

fn read_same(context: &mut FrameContext<'_>, extended: bool) {
	let offset_delta: i32;
	let r#type: StackFrameType;
	if extended {
		r#type = StackFrameType::SAME_FRAME_EXTENDED;
		offset_delta = context.get_data_reader().read_u2();
	} else {
		r#type = StackFrameType::SAME_FRAME;
		offset_delta = context.get_type_data();
	}
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), r#type);
	frame.set_stack_size(0);
	frame.set_locals_count(get_prev_locals_count(context));
	context.set_frame(frame);
}

fn read_sl1s(context: &mut FrameContext<'_>, extended: bool) {
	let mut reader = context.get_data_reader();
	let offset_delta: i32;
	let r#type: StackFrameType;
	if extended {
		r#type = StackFrameType::SAME_LOCALS_1_STACK_EXTENDED;
		offset_delta = reader.read_u2();
	} else {
		r#type = StackFrameType::SAME_LOCALS_1_STACK;
		offset_delta = context.get_type_data().wrapping_sub(64);
	}
	let stack_types = TypeInfoReader::read_type_info_list(&mut reader, 1);
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), r#type);
	frame.set_stack_size(1);
	frame.set_stack_value_types(Some(stack_types));
	frame.set_locals_count(get_prev_locals_count(context));
	context.set_frame(frame);
}

fn read_chop(context: &mut FrameContext<'_>) {
	let k = 251i32.wrapping_sub(context.get_type_data());
	let offset_delta = context.get_data_reader().read_u2();
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), StackFrameType::CHOP);
	frame.set_stack_size(0);
	frame.set_locals_count(get_prev_locals_count(context).wrapping_sub(k));
	context.set_frame(frame);
}

fn read_append(context: &mut FrameContext<'_>) {
	let mut reader = context.get_data_reader();
	let k = context.get_type_data().wrapping_sub(251);
	let offset_delta = reader.read_u2();
	TypeInfoReader::skip_type_info_list(&mut reader, k);
	let mut frame = StackFrame::new(calc_offset(context, offset_delta), StackFrameType::APPEND);
	frame.set_stack_size(0);
	// JAVA: kept exactly as in Java (`- k`, although an APPEND frame adds locals).
	frame.set_locals_count(get_prev_locals_count(context).wrapping_sub(k));
	context.set_frame(frame);
}

fn read_full(context: &mut FrameContext<'_>) {
	let mut reader = context.get_data_reader();
	let offset_delta = reader.read_u2();
	let locals_count = reader.read_u2();
	TypeInfoReader::skip_type_info_list(&mut reader, locals_count);
	let stack_size = reader.read_u2();
	let stack_types = TypeInfoReader::read_type_info_list(&mut reader, stack_size);

	let mut frame = StackFrame::new(calc_offset(context, offset_delta), StackFrameType::FULL);
	frame.set_locals_count(locals_count);
	frame.set_stack_size(stack_size);
	frame.set_stack_value_types(Some(stack_types));
	context.set_frame(frame);
}

fn calc_offset(context: &FrameContext<'_>, offset_delta: i32) -> i32 {
	let prev_frame = context.get_prev_frame();
	match prev_frame {
		None => offset_delta,
		Some(prev_frame) => prev_frame.get_offset().wrapping_add(offset_delta).wrapping_add(1),
	}
}

fn get_prev_locals_count(context: &FrameContext<'_>) -> i32 {
	let prev_frame = context.get_prev_frame();
	match prev_frame {
		None => 0,
		Some(prev_frame) => prev_frame.get_locals_count(),
	}
}

/// Java `private static final class FrameContext`.
// JAVA: `dataReader` is a `DataReader` handle (Clone = same Java reference, shared offset).
// `prevFrame` is null for the first frame -> `Option`; it is only read, so it is borrowed from the
// caller's loop. `frame` defaults to null until a frame reader sets it.
struct FrameContext<'a> {
	data_reader: DataReader,
	type_data: i32,
	prev_frame: Option<&'a StackFrame>,

	frame: Option<StackFrame>,
}

impl<'a> FrameContext<'a> {
	fn new(data_reader: DataReader, type_data: i32, prev_frame: Option<&'a StackFrame>) -> Self {
		FrameContext { data_reader, type_data, prev_frame, frame: None }
	}

	/// Java `getDataReader()`: returns the same reader (handle copy, shared offset).
	fn get_data_reader(&self) -> DataReader {
		self.data_reader.alias()
	}

	fn get_type_data(&self) -> i32 {
		self.type_data
	}

	fn get_prev_frame(&self) -> Option<&'a StackFrame> {
		self.prev_frame
	}

	#[allow(dead_code)]
	fn get_frame(&self) -> Option<&StackFrame> {
		self.frame.as_ref()
	}

	fn set_frame(&mut self, frame: StackFrame) {
		self.frame = Some(frame);
	}
}
