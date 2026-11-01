// Hand-written shared code for jadx-kotlin-metadata: Flags bit layout (HAS_ANNOTATIONS, VISIBILITY, MODALITY, CLASS_KIND, IS_DATA, ...)
//
// `org.jetbrains.kotlin.metadata.deserialization.Flags` (Kotlin v2.3.10): each enum field is
// `bitWidth(values)` bits wide (Visibility: 6 values → 3 bits, Modality: 4 → 2, Class.Kind: 7 → 3,
// MemberKind: 4 → 2), boolean fields 1 bit, laid out in declaration order.

/// A boolean flag field (`Flags.BooleanFlagField`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BooleanFlagField {
	pub offset: u32,
}

impl BooleanFlagField {
	/// `get(flags)`.
	pub const fn get(self, flags: i32) -> bool {
		flags & (1 << self.offset) != 0
	}

	/// `toFlags(true)` (the mask of the flag).
	pub const fn mask(self) -> i32 {
		1 << self.offset
	}
}

/// An enum flag field: `offset` and `bit_width` (`Flags.FlagField`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnumFlagField {
	pub offset: u32,
	pub bit_width: u32,
}

impl EnumFlagField {
	/// The raw enum number stored in `flags`.
	pub const fn get_number(self, flags: i32) -> i32 {
		(flags & (((1 << self.bit_width) - 1) << self.offset)) >> self.offset
	}
}

// Common for declarations
pub const HAS_ANNOTATIONS: BooleanFlagField = BooleanFlagField { offset: 0 };
pub const VISIBILITY: EnumFlagField = EnumFlagField { offset: 1, bit_width: 3 };
pub const MODALITY: EnumFlagField = EnumFlagField { offset: 4, bit_width: 2 };

// Class
pub const CLASS_KIND: EnumFlagField = EnumFlagField { offset: 6, bit_width: 3 };
pub const IS_INNER: BooleanFlagField = BooleanFlagField { offset: 9 };
pub const IS_DATA: BooleanFlagField = BooleanFlagField { offset: 10 };
pub const IS_EXTERNAL_CLASS: BooleanFlagField = BooleanFlagField { offset: 11 };
pub const IS_EXPECT_CLASS: BooleanFlagField = BooleanFlagField { offset: 12 };
pub const IS_VALUE_CLASS: BooleanFlagField = BooleanFlagField { offset: 13 };
pub const IS_FUN_INTERFACE: BooleanFlagField = BooleanFlagField { offset: 14 };
pub const HAS_ENUM_ENTRIES: BooleanFlagField = BooleanFlagField { offset: 15 };

// Callables
pub const MEMBER_KIND: EnumFlagField = EnumFlagField { offset: 6, bit_width: 2 };

// Properties
pub const IS_VAR: BooleanFlagField = BooleanFlagField { offset: 8 };
pub const HAS_GETTER: BooleanFlagField = BooleanFlagField { offset: 9 };
pub const HAS_SETTER: BooleanFlagField = BooleanFlagField { offset: 10 };

// Annotation argument values
pub const IS_UNSIGNED: BooleanFlagField = BooleanFlagField { offset: 0 };
