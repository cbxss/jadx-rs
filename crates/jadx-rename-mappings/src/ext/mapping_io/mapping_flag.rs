// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/MappingFlag.java

use jadx_java::java::util::{EnumSet, JavaEnum};
use jadx_java::java::JStr;

/// Java `enum MappingFlag` (mapping-io 0.8.0): flags a `MappingVisitor` reports through
/// `getFlags()` to request special handling from the mapping source. Equality is Java enum
/// identity (`==`), i.e. variant equality.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MappingFlag {
	/// Indication that the visitor may require multiple passes.
	NeedsMultiplePasses,
	/// Requirement that metadata has to be provided in the header.
	NeedsHeaderMetadata,
	/// Requirement that metadata keys are unique.
	NeedsMetadataUniqueness,
	/// Requirement that an element has to be visited only once within a pass.
	NeedsElementUniqueness,
	/// Requirement that source field descriptors have to be supplied.
	NeedsSrcFieldDesc,
	/// Requirement that source method descriptors have to be supplied.
	NeedsSrcMethodDesc,
	/// Requirement that destination field descriptors have to be supplied.
	NeedsDstFieldDesc,
	/// Requirement that destination method descriptors have to be supplied.
	NeedsDstMethodDesc,
}

impl JavaEnum for MappingFlag {
	const VALUES: &'static [Self] = &[
		MappingFlag::NeedsMultiplePasses,
		MappingFlag::NeedsHeaderMetadata,
		MappingFlag::NeedsMetadataUniqueness,
		MappingFlag::NeedsElementUniqueness,
		MappingFlag::NeedsSrcFieldDesc,
		MappingFlag::NeedsSrcMethodDesc,
		MappingFlag::NeedsDstFieldDesc,
		MappingFlag::NeedsDstMethodDesc,
	];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl MappingFlag {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			MappingFlag::NeedsMultiplePasses => "NEEDS_MULTIPLE_PASSES",
			MappingFlag::NeedsHeaderMetadata => "NEEDS_HEADER_METADATA",
			MappingFlag::NeedsMetadataUniqueness => "NEEDS_METADATA_UNIQUENESS",
			MappingFlag::NeedsElementUniqueness => "NEEDS_ELEMENT_UNIQUENESS",
			MappingFlag::NeedsSrcFieldDesc => "NEEDS_SRC_FIELD_DESC",
			MappingFlag::NeedsSrcMethodDesc => "NEEDS_SRC_METHOD_DESC",
			MappingFlag::NeedsDstFieldDesc => "NEEDS_DST_FIELD_DESC",
			MappingFlag::NeedsDstMethodDesc => "NEEDS_DST_METHOD_DESC",
		}
	}

	/// Java `Enum.toString()` (not overridden, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java `MappingFlag.NONE` = `Collections.unmodifiableSet(EnumSet.noneOf(MappingFlag.class))`
	/// (PORTING.md 19: `MappingFlag.NONE` → `EnumSet::none_of()`). `EnumSet` is `Copy`, so a
	/// fresh empty value keeps the unmodifiable contract of the shared constant.
	pub fn none() -> EnumSet<MappingFlag> {
		EnumSet::none_of()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Constant names in declaration order, as `javap -p net.fabricmc.mappingio.MappingFlag`
	/// on mapping-io-0.8.0.jar lists them (= `Arrays.toString(MappingFlag.values())`).
	const JAVA_NAMES: [&str; 8] = [
		"NEEDS_MULTIPLE_PASSES",
		"NEEDS_HEADER_METADATA",
		"NEEDS_METADATA_UNIQUENESS",
		"NEEDS_ELEMENT_UNIQUENESS",
		"NEEDS_SRC_FIELD_DESC",
		"NEEDS_SRC_METHOD_DESC",
		"NEEDS_DST_FIELD_DESC",
		"NEEDS_DST_METHOD_DESC",
	];

	#[test]
	fn values_names_and_ordinals_match_java() {
		assert_eq!(MappingFlag::VALUES.len(), 8);
		for (i, f) in MappingFlag::VALUES.iter().enumerate() {
			assert_eq!(f.ordinal(), i);
			assert_eq!(f.name(), JAVA_NAMES[i]);
			assert_eq!(f.to_jstring().to_string(), JAVA_NAMES[i]);
		}
	}

	#[test]
	fn none_is_empty() {
		let none = MappingFlag::none();
		assert!(none.is_empty());
		for f in MappingFlag::VALUES {
			assert!(!none.contains(*f));
		}
	}

	#[test]
	fn enum_set_iterates_in_ordinal_order() {
		let mut s = EnumSet::none_of();
		s.add(MappingFlag::NeedsDstMethodDesc);
		s.add(MappingFlag::NeedsMultiplePasses);
		s.add(MappingFlag::NeedsSrcFieldDesc);
		let names: Vec<_> = s.iter().map(MappingFlag::name).collect();
		assert_eq!(names, ["NEEDS_MULTIPLE_PASSES", "NEEDS_SRC_FIELD_DESC", "NEEDS_DST_METHOD_DESC"]);
	}
}
