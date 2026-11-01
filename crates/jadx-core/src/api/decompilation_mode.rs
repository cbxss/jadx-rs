// Ported from jadx-core/src/main/java/jadx/api/DecompilationMode.java

use crate::java::exceptions::{ILLEGAL_ARGUMENT_EXCEPTION, RUNTIME_EXCEPTION};
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::jthrow;

/// Java `public enum DecompilationMode`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecompilationMode {
	/// Trying best options (default)
	AUTO,

	/// Restore code structure (normal java code)
	RESTRUCTURE,

	/// Simplified instructions (linear with goto's)
	SIMPLE,

	/// Raw instructions without modifications
	FALLBACK,
}

impl JavaEnum for DecompilationMode {
	const VALUES: &'static [Self] = &[
		DecompilationMode::AUTO,
		DecompilationMode::RESTRUCTURE,
		DecompilationMode::SIMPLE,
		DecompilationMode::FALLBACK,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl DecompilationMode {
	/// Java compiler-generated `DecompilationMode.valueOf(String)` (`Enum.valueOf`): exact
	/// constant-name lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK
	/// message. (A null name would be an NPE in Java; `JStr` is never null here.)
	pub fn value_of(name: JStr) -> DecompilationMode {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant jadx.api.DecompilationMode.{}", name);
	}

	/// Java `public boolean isSpecial()`.
	pub fn is_special(self) -> bool {
		match self {
			DecompilationMode::AUTO | DecompilationMode::RESTRUCTURE => false,
			DecompilationMode::SIMPLE | DecompilationMode::FALLBACK => true,
			// JAVA: `default:` arm, unreachable — the enum is closed and all four constants are
			// listed above. Kept so the Java throw is still expressed.
			#[allow(unreachable_patterns)]
			_ => jthrow!(
				RUNTIME_EXCEPTION,
				"Unexpected decompilation mode: {}",
				self.to_jstring()
			),
		}
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			DecompilationMode::AUTO => "AUTO",
			DecompilationMode::RESTRUCTURE => "RESTRUCTURE",
			DecompilationMode::SIMPLE => "SIMPLE",
			DecompilationMode::FALLBACK => "FALLBACK",
		}
	}

	/// Java `Enum.toString()` (not overridden in DecompilationMode, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
