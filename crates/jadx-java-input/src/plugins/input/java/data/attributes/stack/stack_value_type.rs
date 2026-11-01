// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackValueType.java

/// Java `public enum StackValueType`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StackValueType {
	NARROW, // int, float, etc
	WIDE,   // long, double
}

impl StackValueType {
	/// Java `name()`.
	pub fn name(self) -> &'static str {
		match self {
			StackValueType::NARROW => "NARROW",
			StackValueType::WIDE => "WIDE",
		}
	}
}
