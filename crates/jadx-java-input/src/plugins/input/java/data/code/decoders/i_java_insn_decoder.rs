// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/IJavaInsnDecoder.java

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;

/// Java `public interface IJavaInsnDecoder`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementors `InvokeDecoder`,
/// `LoadConstDecoder`, `LookupSwitchDecoder`, `TableSwitchDecoder`, `WideDecoder`, plus the
/// lambdas in `JavaInsnsRegister` (covered by the blanket impl below).
///
/// JAVA: every implementor is immutable (only `final` primitive/enum fields), and instances are
/// stored in the `static final JavaInsnInfo[] INSN_INFO` table of `JavaInsnsRegister`; the
/// decoder is stored as `Option<Arc<dyn IJavaInsnDecoder + Send + Sync>>` in `JavaInsnInfo` (methods
/// take `&self`), so that constant can stay a `LazyLock` (PORTING.md rule 16).
///
/// `CodeDecodeState` is mutated by every decoder (reader position, stack, insn fields), so it is
/// passed as `&mut`. Decoders throw only `JavaClassParseException` (a `RuntimeException`), which
/// is an unwind, so no `JResult`.
pub trait IJavaInsnDecoder {
	/// Java `void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState);

	/// Java `default void skip(CodeDecodeState state) {}`.
	fn skip(&self, _state: &mut CodeDecodeState) {}
}

/// JAVA: `IJavaInsnDecoder` is used as a functional interface (`s -> s.lit(s.s1()).push(0)` in
/// `JavaInsnsRegister`); a lambda implements only `decode` and inherits the empty `skip`.
/// Lambdas whose Java body is a chained expression end it with `;` to return `()`.
impl<F> IJavaInsnDecoder for F
where
	F: Fn(&mut CodeDecodeState),
{
	fn decode(&self, state: &mut CodeDecodeState) {
		self(state);
	}
}
