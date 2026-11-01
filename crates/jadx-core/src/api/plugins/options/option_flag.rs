// Ported from jadx-core/src/main/java/jadx/api/plugins/options/OptionFlag.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum OptionFlag`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptionFlag {
	/// Store in project settings instead global (for jadx-gui)
	PER_PROJECT,

	/// Do not show this option in jadx-gui (useful if option is configured with custom ui)
	HIDE_IN_GUI,

	/// Option will be read-only in jadx-gui (can be used for calculated properties)
	DISABLE_IN_GUI,

	/// Add this flag only if the option does not affect generated code.
	/// If added, option value change will not cause code cache reset.
	NOT_CHANGING_CODE,
}

impl JavaEnum for OptionFlag {
	const VALUES: &'static [Self] = &[
		OptionFlag::PER_PROJECT,
		OptionFlag::HIDE_IN_GUI,
		OptionFlag::DISABLE_IN_GUI,
		OptionFlag::NOT_CHANGING_CODE,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl OptionFlag {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			OptionFlag::PER_PROJECT => "PER_PROJECT",
			OptionFlag::HIDE_IN_GUI => "HIDE_IN_GUI",
			OptionFlag::DISABLE_IN_GUI => "DISABLE_IN_GUI",
			OptionFlag::NOT_CHANGING_CODE => "NOT_CHANGING_CODE",
		}
	}

	/// Java `Enum.toString()` (not overridden in OptionFlag, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
