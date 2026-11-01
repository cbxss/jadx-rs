// Ported from jadx-core/src/main/java/jadx/api/args/ResourceNameSource.java

use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::jthrow;

/// Java `enum ResourceNameSource`: resources original name source (for deobfuscation).
/// Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResourceNameSource {
	/// Automatically select best name (default)
	AUTO,
	/// Force use resources provided names
	RESOURCES,
	/// Force use resources names from R class
	CODE,
}

impl JavaEnum for ResourceNameSource {
	const VALUES: &'static [Self] = &[
		ResourceNameSource::AUTO,
		ResourceNameSource::RESOURCES,
		ResourceNameSource::CODE,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ResourceNameSource {
	/// Java compiler-generated `ResourceNameSource.valueOf(String)` (`Enum.valueOf`): exact
	/// constant-name lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK
	/// message.
	pub fn value_of(name: JStr) -> ResourceNameSource {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant jadx.api.args.ResourceNameSource.{}", name);
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ResourceNameSource::AUTO => "AUTO",
			ResourceNameSource::RESOURCES => "RESOURCES",
			ResourceNameSource::CODE => "CODE",
		}
	}

	/// Java `Enum.toString()` (not overridden in ResourceNameSource, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(ResourceNameSource);
