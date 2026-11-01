// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeUpdateFlags.java

use std::sync::LazyLock;

use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::util::{EnumSet, JavaEnum};

/// Java `enum FlagsEnum` (package-private, nested in `TypeUpdateFlags`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub(crate) enum FlagsEnum {
	ALLOW_WIDER,
	IGNORE_SAME,
	IGNORE_UNKNOWN,
	KEEP_GENERICS,
}

impl FlagsEnum {
	/// `Enum.name()`.
	pub(crate) fn name(self) -> &'static str {
		match self {
			FlagsEnum::ALLOW_WIDER => "ALLOW_WIDER",
			FlagsEnum::IGNORE_SAME => "IGNORE_SAME",
			FlagsEnum::IGNORE_UNKNOWN => "IGNORE_UNKNOWN",
			FlagsEnum::KEEP_GENERICS => "KEEP_GENERICS",
		}
	}
}

impl JavaEnum for FlagsEnum {
	/// Java `FlagsEnum.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		FlagsEnum::ALLOW_WIDER,
		FlagsEnum::IGNORE_SAME,
		FlagsEnum::IGNORE_UNKNOWN,
		FlagsEnum::KEEP_GENERICS,
	];

	fn ordinal(self) -> usize {
		match self {
			FlagsEnum::ALLOW_WIDER => 0,
			FlagsEnum::IGNORE_SAME => 1,
			FlagsEnum::IGNORE_UNKNOWN => 2,
			FlagsEnum::KEEP_GENERICS => 3,
		}
	}
}

/// Java `TypeUpdateFlags`. Java `==` on it is identity (no `equals`), so no `PartialEq` derive.
/// Identity is not observable in the port: Java never compares `TypeUpdateFlags` with `==`
/// (grep of jadx-core), so the `Copy` value type is kept.
#[derive(Clone, Copy)]
pub(crate) struct TypeUpdateFlags {
	/// Java `Set<FlagsEnum>`. OWNERSHIP.tsv says `java_util::HashSet<FlagsEnum>` (identity-hash
	/// keys), but Java `build` only ever creates an `EnumSet` (`EnumSet.noneOf` / `copyOf`), so the
	/// runtime set is ordinal-ordered and `toString` is deterministic. Using `EnumSet` here is a
	/// deliberate deviation from the generated row; it needs a `tools/ownership/overrides.tsv` row
	/// (`TypeUpdateFlags.flags` -> `EnumSet<FlagsEnum>`, reason: `build()` only creates EnumSet).
	flags: EnumSet<FlagsEnum>,
}

pub(crate) static FLAGS_EMPTY: LazyLock<TypeUpdateFlags> = LazyLock::new(|| build(&[]));
pub(crate) static FLAGS_WIDER: LazyLock<TypeUpdateFlags> =
	LazyLock::new(|| build(&[FlagsEnum::ALLOW_WIDER]));
pub(crate) static FLAGS_WIDER_IGNORE_SAME: LazyLock<TypeUpdateFlags> =
	LazyLock::new(|| build(&[FlagsEnum::ALLOW_WIDER, FlagsEnum::IGNORE_SAME]));
pub(crate) static FLAGS_APPLY_DEBUG: LazyLock<TypeUpdateFlags> =
	LazyLock::new(|| build(&[FlagsEnum::ALLOW_WIDER, FlagsEnum::KEEP_GENERICS, FlagsEnum::IGNORE_UNKNOWN]));

/// Java `private static TypeUpdateFlags build(FlagsEnum... flags)` (varargs → slice).
fn build(flags: &[FlagsEnum]) -> TypeUpdateFlags {
	let set: EnumSet<FlagsEnum>;
	if flags.is_empty() {
		set = EnumSet::none_of();
	} else {
		// JAVA: EnumSet.copyOf(List.of(flags))
		let mut copied = EnumSet::none_of();
		for f in flags {
			copied.add(*f);
		}
		set = copied;
	}
	TypeUpdateFlags::new(set)
}

impl TypeUpdateFlags {
	/// Java `private TypeUpdateFlags(Set<FlagsEnum> flags)`.
	pub(crate) fn new(flags: EnumSet<FlagsEnum>) -> TypeUpdateFlags {
		TypeUpdateFlags { flags }
	}

	pub(crate) fn is_allow_wider(&self) -> bool {
		self.flags.contains(FlagsEnum::ALLOW_WIDER)
	}

	pub(crate) fn is_ignore_same(&self) -> bool {
		self.flags.contains(FlagsEnum::IGNORE_SAME)
	}

	pub(crate) fn is_ignore_unknown(&self) -> bool {
		self.flags.contains(FlagsEnum::IGNORE_UNKNOWN)
	}

	pub(crate) fn is_keep_generics(&self) -> bool {
		self.flags.contains(FlagsEnum::KEEP_GENERICS)
	}

	/// Java `flags.toString()` (`AbstractCollection.toString`: `[A, B]`, ordinal order, enum
	/// `toString` = `name()`).
	pub(crate) fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("[");
		let mut first = true;
		for f in self.flags.iter() {
			if !first {
				sb.append_str(", ");
			}
			first = false;
			sb.append_str(f.name());
		}
		sb.append_str("]");
		sb.build()
	}
}

crate::java_to_string_no_cx!(TypeUpdateFlags);

impl std::fmt::Display for TypeUpdateFlags {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
