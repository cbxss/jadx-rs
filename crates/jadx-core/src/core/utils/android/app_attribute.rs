// Ported from jadx-core/src/main/java/jadx/core/utils/android/AppAttribute.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `public enum AppAttribute`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
/// Java `Enum.compareTo` (inherited `Comparable`) is ordinal order; the derived `Ord` orders by
/// discriminant, which is declaration order, i.e. `ordinal()`.
#[allow(non_camel_case_types)] // Java constant names (also `name()`), kept verbatim
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AppAttribute {
	APPLICATION_LABEL,
	MIN_SDK_VERSION,
	COMPILE_SDK_VERSION,
	TARGET_SDK_VERSION,
	VERSION_CODE,
	VERSION_NAME,
	MAIN_ACTIVITY,
	APPLICATION,
}

impl JavaEnum for AppAttribute {
	const VALUES: &'static [Self] = &[
		AppAttribute::APPLICATION_LABEL,
		AppAttribute::MIN_SDK_VERSION,
		AppAttribute::COMPILE_SDK_VERSION,
		AppAttribute::TARGET_SDK_VERSION,
		AppAttribute::VERSION_CODE,
		AppAttribute::VERSION_NAME,
		AppAttribute::MAIN_ACTIVITY,
		AppAttribute::APPLICATION,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl AppAttribute {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			AppAttribute::APPLICATION_LABEL => "APPLICATION_LABEL",
			AppAttribute::MIN_SDK_VERSION => "MIN_SDK_VERSION",
			AppAttribute::COMPILE_SDK_VERSION => "COMPILE_SDK_VERSION",
			AppAttribute::TARGET_SDK_VERSION => "TARGET_SDK_VERSION",
			AppAttribute::VERSION_CODE => "VERSION_CODE",
			AppAttribute::VERSION_NAME => "VERSION_NAME",
			AppAttribute::MAIN_ACTIVITY => "MAIN_ACTIVITY",
			AppAttribute::APPLICATION => "APPLICATION",
		}
	}

	/// `Enum.toString()` (not overridden in Java, so = `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
