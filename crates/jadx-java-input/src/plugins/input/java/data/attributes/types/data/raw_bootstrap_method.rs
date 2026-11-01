// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/data/RawBootstrapMethod.java

// JAVA: plain value class; Java never compares instances (identity equality per TYPES.tsv),
// so no PartialEq is derived.
#[derive(Debug, Clone)]
pub struct RawBootstrapMethod {
	method_handle_idx: i32,
	// JAVA: int[] args -> Box<[i32]> (OWNERSHIP.tsv)
	args: Box<[i32]>,
}

impl RawBootstrapMethod {
	pub fn new(method_handle_idx: i32, args: Box<[i32]>) -> Self {
		Self { method_handle_idx, args }
	}

	pub fn get_method_handle_idx(&self) -> i32 {
		self.method_handle_idx
	}

	// JAVA: returns the shared int[]; callers only read it.
	pub fn get_args(&self) -> &[i32] {
		&self.args
	}
}
