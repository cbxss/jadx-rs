// Ported from jadx-core/src/main/java/jadx/core/export/ExportGradleType.java

use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::jthrow;

/// Java `enum ExportGradleType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExportGradleType {
	AUTO,
	ANDROID_APP,
	ANDROID_LIBRARY,
	SIMPLE_JAVA,
}

impl JavaEnum for ExportGradleType {
	const VALUES: &'static [Self] = &[
		ExportGradleType::AUTO,
		ExportGradleType::ANDROID_APP,
		ExportGradleType::ANDROID_LIBRARY,
		ExportGradleType::SIMPLE_JAVA,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ExportGradleType {
	/// Java compiler-generated `ExportGradleType.valueOf(String)` (`Enum.valueOf`): exact
	/// constant-name lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK
	/// message. (A null name would be an NPE in Java; `JStr` is never null here.)
	pub fn value_of(name: JStr) -> ExportGradleType {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(
			ILLEGAL_ARGUMENT_EXCEPTION,
			"No enum constant jadx.core.export.ExportGradleType.{}",
			name
		);
	}

	/// Java constant field `desc` (`final String desc`), one literal per constant.
	fn desc_str(self) -> &'static str {
		match self {
			ExportGradleType::AUTO => "Auto",
			ExportGradleType::ANDROID_APP => "Android App",
			ExportGradleType::ANDROID_LIBRARY => "Android Library",
			ExportGradleType::SIMPLE_JAVA => "Simple Java",
		}
	}

	/// Java `public String getDesc()`.
	pub fn get_desc(self) -> JStr {
		JStr::from(self.desc_str())
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ExportGradleType::AUTO => "AUTO",
			ExportGradleType::ANDROID_APP => "ANDROID_APP",
			ExportGradleType::ANDROID_LIBRARY => "ANDROID_LIBRARY",
			ExportGradleType::SIMPLE_JAVA => "SIMPLE_JAVA",
		}
	}

	/// Java `@Override public String toString()`: returns `desc`.
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.desc_str())
	}
}

crate::java_to_string_no_cx!(ExportGradleType);
