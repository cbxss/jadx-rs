// Ported from jadx-core/src/main/java/jadx/api/args/UserRenamesMappingsMode.java

use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::jthrow;

/// Java `enum UserRenamesMappingsMode`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UserRenamesMappingsMode {
	/// Just read, user can save manually (default)
	READ,

	/// Read and autosave after every change
	READ_AND_AUTOSAVE_EVERY_CHANGE,

	/// Read and autosave before exiting the app or closing the project
	READ_AND_AUTOSAVE_BEFORE_CLOSING,

	/// Don't load and don't save
	IGNORE,
}

impl JavaEnum for UserRenamesMappingsMode {
	const VALUES: &'static [Self] = &[
		UserRenamesMappingsMode::READ,
		UserRenamesMappingsMode::READ_AND_AUTOSAVE_EVERY_CHANGE,
		UserRenamesMappingsMode::READ_AND_AUTOSAVE_BEFORE_CLOSING,
		UserRenamesMappingsMode::IGNORE,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl UserRenamesMappingsMode {
	/// Java compiler-generated `UserRenamesMappingsMode.valueOf(String)` (`Enum.valueOf`): exact
	/// constant-name lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK
	/// message. Unchecked in Java, so it unwinds rather than returning `Result`.
	pub fn value_of(name: JStr) -> UserRenamesMappingsMode {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant jadx.api.args.UserRenamesMappingsMode.{}", name);
	}

	/// Java `public boolean shouldRead()`.
	pub fn should_read(self) -> bool {
		self != UserRenamesMappingsMode::IGNORE
	}

	/// Java `public boolean shouldWrite()`.
	pub fn should_write(self) -> bool {
		self == UserRenamesMappingsMode::READ_AND_AUTOSAVE_EVERY_CHANGE
			|| self == UserRenamesMappingsMode::READ_AND_AUTOSAVE_BEFORE_CLOSING
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			UserRenamesMappingsMode::READ => "READ",
			UserRenamesMappingsMode::READ_AND_AUTOSAVE_EVERY_CHANGE => "READ_AND_AUTOSAVE_EVERY_CHANGE",
			UserRenamesMappingsMode::READ_AND_AUTOSAVE_BEFORE_CLOSING => "READ_AND_AUTOSAVE_BEFORE_CLOSING",
			UserRenamesMappingsMode::IGNORE => "IGNORE",
		}
	}

	/// Java `Enum.toString()` (not overridden here, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `public static UserRenamesMappingsMode getDefault()`.
pub fn get_default() -> UserRenamesMappingsMode {
	UserRenamesMappingsMode::READ
}

crate::java_to_string_no_cx!(UserRenamesMappingsMode);
