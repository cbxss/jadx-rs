// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/data/RawBootstrapMethod.java

/// Java `public class RawBootstrapMethod`.
pub struct RawBootstrapMethod {
	method_handle_idx: i32,
	args: Vec<i32>,
}

impl RawBootstrapMethod {
	/// Java `public RawBootstrapMethod(int methodHandleIdx, int[] args)`.
	pub fn new(method_handle_idx: i32, args: Vec<i32>) -> RawBootstrapMethod {
		RawBootstrapMethod { method_handle_idx, args }
	}

	/// Java `public int getMethodHandleIdx()`.
	pub fn get_method_handle_idx(&self) -> i32 {
		self.method_handle_idx
	}

	/// Java `public int[] getArgs()`.
	pub fn get_args(&self) -> &[i32] {
		&self.args
	}
}
