// Ported from jadx-core/src/main/java/jadx/api/security/JadxSecurityFlag.java

use crate::java::jstr::JStr;
use crate::java::util::{EnumSet, JavaEnum};

/// Java `public enum JadxSecurityFlag`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JadxSecurityFlag {
	VERIFY_APP_PACKAGE,
	SECURE_XML_PARSER,
	SECURE_ZIP_READER,
	SANITIZE_STRINGS,
}

impl JavaEnum for JadxSecurityFlag {
	const VALUES: &'static [Self] = &[
		JadxSecurityFlag::VERIFY_APP_PACKAGE,
		JadxSecurityFlag::SECURE_XML_PARSER,
		JadxSecurityFlag::SECURE_ZIP_READER,
		JadxSecurityFlag::SANITIZE_STRINGS,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl JadxSecurityFlag {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			JadxSecurityFlag::VERIFY_APP_PACKAGE => "VERIFY_APP_PACKAGE",
			JadxSecurityFlag::SECURE_XML_PARSER => "SECURE_XML_PARSER",
			JadxSecurityFlag::SECURE_ZIP_READER => "SECURE_ZIP_READER",
			JadxSecurityFlag::SANITIZE_STRINGS => "SANITIZE_STRINGS",
		}
	}

	/// Java `Enum.toString()` (not overridden in JadxSecurityFlag, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(JadxSecurityFlag);

/// Java `public static Set<JadxSecurityFlag> all()`: `EnumSet.allOf(JadxSecurityFlag.class)`.
/// The static type is `Set`; the runtime object is an `EnumSet`, so the Rust return is
/// `EnumSet<JadxSecurityFlag>`.
pub fn all() -> EnumSet<JadxSecurityFlag> {
	let mut set = EnumSet::none_of();
	for flag in JadxSecurityFlag::VALUES {
		set.add(*flag);
	}
	set
}

/// Java `public static Set<JadxSecurityFlag> none()`: `EnumSet.noneOf(JadxSecurityFlag.class)`.
pub fn none() -> EnumSet<JadxSecurityFlag> {
	EnumSet::none_of()
}
