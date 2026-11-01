// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/IJavaInsnDecoder.java

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;

/// Java `public interface IJavaInsnDecoder`.
pub trait IJavaInsnDecoder: Send + Sync {
	fn decode(&self, state: &mut CodeDecodeState);

	fn skip(&self, state: &mut CodeDecodeState) {
		let _ = state;
	}
}

/// Java lambdas `s -> ...` / method references used as decoders (no `skip` override).
impl<F> IJavaInsnDecoder for F
where
	F: Fn(&mut CodeDecodeState) + Send + Sync,
{
	fn decode(&self, state: &mut CodeDecodeState) {
		self(state)
	}
}
