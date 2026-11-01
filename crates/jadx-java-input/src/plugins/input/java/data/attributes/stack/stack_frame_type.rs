// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackFrameType.java

use std::sync::LazyLock;

/// Java `public enum StackFrameType`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StackFrameType {
	SAME_FRAME,
	SAME_LOCALS_1_STACK,
	SAME_LOCALS_1_STACK_EXTENDED,
	CHOP,
	SAME_FRAME_EXTENDED,
	APPEND,
	FULL,
}

const VALUES: [StackFrameType; 7] = [
	StackFrameType::SAME_FRAME,
	StackFrameType::SAME_LOCALS_1_STACK,
	StackFrameType::SAME_LOCALS_1_STACK_EXTENDED,
	StackFrameType::CHOP,
	StackFrameType::SAME_FRAME_EXTENDED,
	StackFrameType::APPEND,
	StackFrameType::FULL,
];

/// Java `private static final StackFrameType[] MAPPING = buildMapping()`.
static MAPPING: LazyLock<[Option<StackFrameType>; 256]> = LazyLock::new(build_mapping);

/// Java `private static StackFrameType[] buildMapping()`.
fn build_mapping() -> [Option<StackFrameType>; 256] {
	let mut mapping: [Option<StackFrameType>; 256] = [None; 256];
	for value in VALUES {
		for i in value.start()..=value.end() {
			mapping[i as usize] = Some(value);
		}
	}
	mapping
}

impl StackFrameType {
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

	/// Java `public static @Nullable StackFrameType getType(int data)`.
	pub fn get_type(data: i32) -> Option<StackFrameType> {
		MAPPING[data as usize]
	}

	/// Java `name()`.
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
}
