// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackFrameType.java

use std::sync::LazyLock;

use jadx_java::java::exceptions::{throw, JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION};
use jadx_java::java::util::JavaEnum;
use jadx_java::java::JStr;

/// Java `public enum StackFrameType`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no
/// `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum StackFrameType {
	SAME_FRAME,
	SAME_LOCALS_1_STACK,
	SAME_LOCALS_1_STACK_EXTENDED,
	CHOP,
	SAME_FRAME_EXTENDED,
	APPEND,
	FULL,
}

impl JavaEnum for StackFrameType {
	const VALUES: &'static [Self] = &[
		StackFrameType::SAME_FRAME,
		StackFrameType::SAME_LOCALS_1_STACK,
		StackFrameType::SAME_LOCALS_1_STACK_EXTENDED,
		StackFrameType::CHOP,
		StackFrameType::SAME_FRAME_EXTENDED,
		StackFrameType::APPEND,
		StackFrameType::FULL,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

/// Java `private static final StackFrameType[] MAPPING = buildMapping();`
// JAVA: array slots default to null -> `None` (tags 128..=246 are reserved and stay unmapped).
static MAPPING: LazyLock<[Option<StackFrameType>; 256]> = LazyLock::new(StackFrameType::build_mapping);

impl StackFrameType {
	/// Java `private final int start` (constructor argument, constant per constant).
	fn start(self) -> i32 {
		match self {
			StackFrameType::SAME_FRAME => 0,
			StackFrameType::SAME_LOCALS_1_STACK => 64,
			StackFrameType::SAME_LOCALS_1_STACK_EXTENDED => 247,
			StackFrameType::CHOP => 248,
			StackFrameType::SAME_FRAME_EXTENDED => 251,
			StackFrameType::APPEND => 252,
			StackFrameType::FULL => 255,
		}
	}

	/// Java `private final int end` (constructor argument, constant per constant).
	fn end(self) -> i32 {
		match self {
			StackFrameType::SAME_FRAME => 63,
			StackFrameType::SAME_LOCALS_1_STACK => 127,
			StackFrameType::SAME_LOCALS_1_STACK_EXTENDED => 247,
			StackFrameType::CHOP => 250,
			StackFrameType::SAME_FRAME_EXTENDED => 251,
			StackFrameType::APPEND => 254,
			StackFrameType::FULL => 255,
		}
	}

	fn build_mapping() -> [Option<StackFrameType>; 256] {
		let mut mapping: [Option<StackFrameType>; 256] = [None; 256];
		for &value in StackFrameType::VALUES {
			let mut i = value.start();
			while i <= value.end() {
				mapping[i as usize] = Some(value);
				i += 1;
			}
		}
		mapping
	}

	/// Java `public static @Nullable StackFrameType getType(int data)`.
	pub fn get_type(data: i32) -> Option<StackFrameType> {
		// JAVA: `MAPPING[data]` throws ArrayIndexOutOfBoundsException outside 0..256.
		if data < 0 || data >= MAPPING.len() as i32 {
			throw(JavaThrowable::new(
				&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Index {} out of bounds for length {}", data, MAPPING.len()),
			));
		}
		MAPPING[data as usize]
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			StackFrameType::SAME_FRAME => "SAME_FRAME",
			StackFrameType::SAME_LOCALS_1_STACK => "SAME_LOCALS_1_STACK",
			StackFrameType::SAME_LOCALS_1_STACK_EXTENDED => "SAME_LOCALS_1_STACK_EXTENDED",
			StackFrameType::CHOP => "CHOP",
			StackFrameType::SAME_FRAME_EXTENDED => "SAME_FRAME_EXTENDED",
			StackFrameType::APPEND => "APPEND",
			StackFrameType::FULL => "FULL",
		}
	}

	/// Java `Enum.toString()` (not overridden, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

jadx_core::java_to_string_no_cx!(StackFrameType);
