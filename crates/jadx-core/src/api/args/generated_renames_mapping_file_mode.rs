// Ported from jadx-core/src/main/java/jadx/api/args/GeneratedRenamesMappingFileMode.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum GeneratedRenamesMappingFileMode`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GeneratedRenamesMappingFileMode {
	/// Load if found, don't save (default)
	READ,

	/// Load if found, save only if new (don't overwrite)
	READ_OR_SAVE,

	/// Don't load, always save
	OVERWRITE,

	/// Don't load and don't save
	IGNORE,
}

impl JavaEnum for GeneratedRenamesMappingFileMode {
	const VALUES: &'static [Self] = &[
		GeneratedRenamesMappingFileMode::READ,
		GeneratedRenamesMappingFileMode::READ_OR_SAVE,
		GeneratedRenamesMappingFileMode::OVERWRITE,
		GeneratedRenamesMappingFileMode::IGNORE,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl GeneratedRenamesMappingFileMode {
	/// Java compiler-generated `GeneratedRenamesMappingFileMode.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> GeneratedRenamesMappingFileMode {
		for &e in <Self as crate::java::util::JavaEnum>::VALUES {
			if name == e.name() {
				return e;
			}
		}
		crate::java::exceptions::throw(crate::java::JavaThrowable::new(
			&crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
			format!("No enum constant jadx.api.args.GeneratedRenamesMappingFileMode.{}", name),
		))
	}

	/// Java `public boolean shouldRead()`.
	pub fn should_read(self) -> bool {
		self == GeneratedRenamesMappingFileMode::READ || self == GeneratedRenamesMappingFileMode::READ_OR_SAVE
	}

	/// Java `public boolean shouldWrite()`.
	pub fn should_write(self) -> bool {
		self == GeneratedRenamesMappingFileMode::READ_OR_SAVE || self == GeneratedRenamesMappingFileMode::OVERWRITE
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			GeneratedRenamesMappingFileMode::READ => "READ",
			GeneratedRenamesMappingFileMode::READ_OR_SAVE => "READ_OR_SAVE",
			GeneratedRenamesMappingFileMode::OVERWRITE => "OVERWRITE",
			GeneratedRenamesMappingFileMode::IGNORE => "IGNORE",
		}
	}

	/// Java `Enum.toString()` (not overridden here, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `public static GeneratedRenamesMappingFileMode getDefault()`.
pub fn get_default() -> GeneratedRenamesMappingFileMode {
	GeneratedRenamesMappingFileMode::READ
}
