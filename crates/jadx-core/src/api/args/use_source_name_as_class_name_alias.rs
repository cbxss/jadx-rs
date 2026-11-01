// Ported from jadx-core/src/main/java/jadx/api/args/UseSourceNameAsClassNameAlias.java

use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::java::JStrBuilder;
use crate::jthrow;

/// Java `enum UseSourceNameAsClassNameAlias`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UseSourceNameAsClassNameAlias {
	ALWAYS,
	IF_BETTER,
	NEVER,
}

impl JavaEnum for UseSourceNameAsClassNameAlias {
	const VALUES: &'static [Self] = &[
		UseSourceNameAsClassNameAlias::ALWAYS,
		UseSourceNameAsClassNameAlias::IF_BETTER,
		UseSourceNameAsClassNameAlias::NEVER,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl UseSourceNameAsClassNameAlias {
	/// Java compiler-generated `UseSourceNameAsClassNameAlias.valueOf(String)` (`Enum.valueOf`): exact
	/// constant-name lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK
	/// message. Unchecked in Java, so it unwinds rather than returning `Result`.
	pub fn value_of(name: JStr) -> UseSourceNameAsClassNameAlias {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(
			ILLEGAL_ARGUMENT_EXCEPTION,
			"No enum constant jadx.api.args.UseSourceNameAsClassNameAlias.{}",
			name
		);
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			UseSourceNameAsClassNameAlias::ALWAYS => "ALWAYS",
			UseSourceNameAsClassNameAlias::IF_BETTER => "IF_BETTER",
			UseSourceNameAsClassNameAlias::NEVER => "NEVER",
		}
	}

	/// Java `Enum.toString()` (not overridden here, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java `@Deprecated public boolean toBoolean()`.
	#[deprecated(note = "Use UseSourceNameAsClassNameAlias directly.")]
	pub fn to_boolean(self) -> bool {
		match self {
			UseSourceNameAsClassNameAlias::IF_BETTER => true,
			UseSourceNameAsClassNameAlias::NEVER => false,
			UseSourceNameAsClassNameAlias::ALWAYS => {
				// throw new JadxRuntimeException("No match between " + this + " and boolean");
				let mut message = JStrBuilder::new();
				message
					.append_str("No match between ")
					.append(&self.to_jstring())
					.append_str(" and boolean");
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
			}
			// JAVA: default branch unreachable — all constants of the enum are matched above
			#[allow(unreachable_patterns)]
			_ => {
				// throw new JadxRuntimeException("Unhandled strategy: " + this);
				let mut message = JStrBuilder::new();
				message.append_str("Unhandled strategy: ").append(&self.to_jstring());
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
			}
		}
	}
}

/// Java `public static UseSourceNameAsClassNameAlias getDefault()`.
pub fn get_default() -> UseSourceNameAsClassNameAlias {
	UseSourceNameAsClassNameAlias::NEVER
}

/// Java `@Deprecated public static UseSourceNameAsClassNameAlias create(boolean useSourceNameAsAlias)`.
#[deprecated(note = "Use UseSourceNameAsClassNameAlias directly.")]
pub fn create(use_source_name_as_alias: bool) -> UseSourceNameAsClassNameAlias {
	if use_source_name_as_alias {
		UseSourceNameAsClassNameAlias::IF_BETTER
	} else {
		UseSourceNameAsClassNameAlias::NEVER
	}
}
