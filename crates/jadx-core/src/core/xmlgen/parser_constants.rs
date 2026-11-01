// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ParserConstants.java

use std::sync::LazyLock;

use crate::java::util::HashMap;
use crate::java::JStr;

/// Java: `public class ParserConstants` — a constants holder used as the superclass of
/// `CommonBinaryParser` and `ValuesParser`. It has no instance fields; the `protected static final`
/// members are module-level items that subclasses reach as `parser_constants::X`.
#[derive(Clone, Debug, Default)]
pub struct ParserConstants;

impl ParserConstants {
	pub fn new() -> ParserConstants {
		ParserConstants
	}
}

pub const ANDROID_NS_URL: &str = "http://schemas.android.com/apk/res/android";
pub const ANDROID_NS_VALUE: &str = "android";

/**
 * Chunk types as defined in frameworks/base/libs/androidfw/include/androidfw/ResourceTypes.h (AOSP)
 */
pub const RES_NULL_TYPE: i32 = 0x0000;
pub const RES_STRING_POOL_TYPE: i32 = 0x0001;
pub const RES_TABLE_TYPE: i32 = 0x0002;

pub const RES_XML_TYPE: i32 = 0x0003;
pub const RES_XML_FIRST_CHUNK_TYPE: i32 = 0x0100;
pub const RES_XML_START_NAMESPACE_TYPE: i32 = 0x0100;
pub const RES_XML_END_NAMESPACE_TYPE: i32 = 0x0101;
pub const RES_XML_START_ELEMENT_TYPE: i32 = 0x0102;
pub const RES_XML_END_ELEMENT_TYPE: i32 = 0x0103;
pub const RES_XML_CDATA_TYPE: i32 = 0x0104;
pub const RES_XML_LAST_CHUNK_TYPE: i32 = 0x017f;
pub const RES_XML_RESOURCE_MAP_TYPE: i32 = 0x0180;

pub const RES_TABLE_PACKAGE_TYPE: i32 = 0x0200; // 512
pub const RES_TABLE_TYPE_TYPE: i32 = 0x0201; // 513
pub const RES_TABLE_TYPE_SPEC_TYPE: i32 = 0x0202; // 514
pub const RES_TABLE_TYPE_LIBRARY: i32 = 0x0203; // 515
pub const RES_TABLE_TYPE_OVERLAY: i32 = 0x0204; // 516
pub const RES_TABLE_TYPE_OVERLAY_POLICY: i32 = 0x0205; // 517
pub const RES_TABLE_TYPE_STAGED_ALIAS: i32 = 0x0206; // 518

/**
 * Type constants
 */
// Contains no data.
pub const TYPE_NULL: i32 = 0x00;
// The 'data' holds a ResTable_ref, a reference to another resource table entry.
pub const TYPE_REFERENCE: i32 = 0x01;
// The 'data' holds an attribute resource identifier.
pub const TYPE_ATTRIBUTE: i32 = 0x02;
// The 'data' holds an index into the containing resource table's global value string pool.
pub const TYPE_STRING: i32 = 0x03;
// The 'data' holds a single-precision floating point number.
pub const TYPE_FLOAT: i32 = 0x04;
// The 'data' holds a complex number encoding a dimension value, such as "100in".
pub const TYPE_DIMENSION: i32 = 0x05;
// The 'data' holds a complex number encoding a fraction of a container.
pub const TYPE_FRACTION: i32 = 0x06;

/**
 * The 'data' holds a dynamic reference, a reference to another resource table entry.
 * See https://github.com/skylot/jadx/issues/919
 */
pub const TYPE_DYNAMIC_REFERENCE: i32 = 0x07;

/**
 * According to the sources of apktool this type seem to be related to themes
 * See https://github.com/skylot/jadx/issues/919
 */
pub const TYPE_DYNAMIC_ATTRIBUTE: i32 = 0x08;
// Beginning of integer flavors...
pub const TYPE_FIRST_INT: i32 = 0x10;
// The 'data' is a raw integer value of the form n..n.
pub const TYPE_INT_DEC: i32 = 0x10;
// The 'data' is a raw integer value of the form 0xn..n.
pub const TYPE_INT_HEX: i32 = 0x11;
// The 'data' is either 0 or 1, for input "false" or "true" respectively.
pub const TYPE_INT_BOOLEAN: i32 = 0x12;
// Beginning of color integer flavors...
pub const TYPE_FIRST_COLOR_INT: i32 = 0x1c;
// The 'data' is a raw integer value of the form #aarrggbb.
pub const TYPE_INT_COLOR_ARGB8: i32 = 0x1c;
// The 'data' is a raw integer value of the form #rrggbb.
pub const TYPE_INT_COLOR_RGB8: i32 = 0x1d;
// The 'data' is a raw integer value of the form #argb.
pub const TYPE_INT_COLOR_ARGB4: i32 = 0x1e;
// The 'data' is a raw integer value of the form #rgb.
pub const TYPE_INT_COLOR_RGB4: i32 = 0x1f;
// ...end of integer flavors.
pub const TYPE_LAST_COLOR_INT: i32 = 0x1f;
// ...end of integer flavors.
pub const TYPE_LAST_INT: i32 = 0x1f;

// Where the unit type information is. This gives us 16 possible
// types, as defined below.
pub const COMPLEX_UNIT_SHIFT: i32 = 0;
pub const COMPLEX_UNIT_MASK: i32 = 0xf;

// TYPE_DIMENSION: Value is raw pixels.
pub const COMPLEX_UNIT_PX: i32 = 0;
// TYPE_DIMENSION: Value is Device Independent Pixels.
pub const COMPLEX_UNIT_DIP: i32 = 1;
// TYPE_DIMENSION: Value is a Scaled device independent Pixels.
pub const COMPLEX_UNIT_SP: i32 = 2;
// TYPE_DIMENSION: Value is in points.
pub const COMPLEX_UNIT_PT: i32 = 3;
// TYPE_DIMENSION: Value is in inches.
pub const COMPLEX_UNIT_IN: i32 = 4;
// TYPE_DIMENSION: Value is in millimeters.
pub const COMPLEX_UNIT_MM: i32 = 5;

// TYPE_FRACTION: A basic fraction of the overall size.
pub const COMPLEX_UNIT_FRACTION: i32 = 0;
// TYPE_FRACTION: A fraction of the parent size.
pub const COMPLEX_UNIT_FRACTION_PARENT: i32 = 1;

// Where the radix information is, telling where the decimal place
// appears in the mantissa. This give us 4 possible fixed point
// representations as defined below.
pub const COMPLEX_RADIX_SHIFT: i32 = 4;
pub const COMPLEX_RADIX_MASK: i32 = 0x3;

// The mantissa is an integral number -- i.e., 0xnnnnnn.0
pub const COMPLEX_RADIX_23P0: i32 = 0;
// The mantissa magnitude is 16 bits -- i.e, 0xnnnn.nn
pub const COMPLEX_RADIX_16P7: i32 = 1;
// The mantissa magnitude is 8 bits -- i.e, 0xnn.nnnn
pub const COMPLEX_RADIX_8P15: i32 = 2;
// The mantissa magnitude is 0 bits -- i.e, 0x0.nnnnnn
pub const COMPLEX_RADIX_0P23: i32 = 3;

// Where the actual value is. This gives us 23 bits of
// precision. The top bit is the sign.
pub const COMPLEX_MANTISSA_SHIFT: i32 = 8;
pub const COMPLEX_MANTISSA_MASK: i32 = 0xffffff;

// Java: `1.0f / (1 << COMPLEX_MANTISSA_SHIFT)` is float division, widened to double.
pub const MANTISSA_MULT: f64 = (1.0f32 / (1i32 << COMPLEX_MANTISSA_SHIFT) as f32) as f64;
// Java: each element is a float expression promoted to double before `* MANTISSA_MULT`.
pub static RADIX_MULTS: [f64; 4] = [
	1.0f32 as f64 * MANTISSA_MULT,
	(1.0f32 / (1i32 << 7) as f32) as f64 * MANTISSA_MULT,
	(1.0f32 / (1i32 << 15) as f32) as f64 * MANTISSA_MULT,
	(1.0f32 / (1i32 << 23) as f32) as f64 * MANTISSA_MULT,
];

/**
 * String pool flags
 */
pub const SORTED_FLAG: i32 = 1;
pub const UTF8_FLAG: i32 = 1 << 8;

/**
 * ResTable_type
 */
pub const NO_ENTRY: i32 = 0xFFFFFFFFu32 as i32;

// If set, the entry is sparse, and encodes both the entry ID and offset into each entry,
// and a binary search is used to find the key. Only available on platforms >= O.
// Mark any types that use this with a v26 qualifier to prevent runtime issues on older
// platforms.
pub const FLAG_SPARSE: i32 = 0x01;
// If set, the offsets to the entries are encoded in 16-bit, real_offset = offset * 4u
// An 16-bit offset of 0xffffu means a NO_ENTRY
pub const FLAG_OFFSET16: i32 = 0x02;

/**
 * ResTable_entry
 */
// If set, this is a complex entry, holding a set of name/value mappings.
// It is followed by an array of ResTable_map structures.
pub const FLAG_COMPLEX: i32 = 0x0001;
// If set, this resource has been declared public, so libraries are allowed to reference it.
pub const FLAG_PUBLIC: i32 = 0x0002;
// If set, this is a weak resource and may be overridden by strong resources of the same name/type.
// This is only useful during linking with other resource tables.
pub const FLAG_WEAK: i32 = 0x0004;
// If set, this is a compact entry with data type and value directly
// encoded in the entry, see ResTable_entry::compact
pub const FLAG_COMPACT: i32 = 0x0008;

/**
 * ResTable_map
 */
pub const ATTR_TYPE: i32 = make_res_internal(0);
// For integral attributes, this is the minimum value it can hold.
pub const ATTR_MIN: i32 = make_res_internal(1);
// For integral attributes, this is the maximum value it can hold.
pub const ATTR_MAX: i32 = make_res_internal(2);
// Localization of this resource is can be encouraged or required with an aapt flag if this is set
pub const ATTR_L10N: i32 = make_res_internal(3);

// for plural support, see android.content.res.PluralRules#attrForQuantity(int)
pub const ATTR_OTHER: i32 = make_res_internal(4);
pub const ATTR_ZERO: i32 = make_res_internal(5);
pub const ATTR_ONE: i32 = make_res_internal(6);
pub const ATTR_TWO: i32 = make_res_internal(7);
pub const ATTR_FEW: i32 = make_res_internal(8);
pub const ATTR_MANY: i32 = make_res_internal(9);

pub static PLURALS_MAP: LazyLock<HashMap<i32, JStr>> = LazyLock::new(|| {
	let mut plurals_map = HashMap::new();
	plurals_map.insert(ATTR_OTHER, JStr::from("other"));
	plurals_map.insert(ATTR_ZERO, JStr::from("zero"));
	plurals_map.insert(ATTR_ONE, JStr::from("one"));
	plurals_map.insert(ATTR_TWO, JStr::from("two"));
	plurals_map.insert(ATTR_FEW, JStr::from("few"));
	plurals_map.insert(ATTR_MANY, JStr::from("many"));
	plurals_map
});

const fn make_res_internal(entry: i32) -> i32 {
	0x01000000 | entry & 0xFFFF
}

pub fn is_res_internal_id(resid: i32) -> bool {
	(resid & 0xFFFF0000u32 as i32) != 0 && (resid & 0xFF0000) == 0
}

// Bit mask of allowed types, for use with ATTR_TYPE.
pub const ATTR_TYPE_ANY: i32 = 0x0000FFFF;
// Attribute holds a references to another resource.
pub const ATTR_TYPE_REFERENCE: i32 = 1;
// Attribute holds a generic string.
pub const ATTR_TYPE_STRING: i32 = 1 << 1;
// Attribute holds an integer value. ATTR_MIN and ATTR_MIN can
// optionally specify a constrained range of possible integer values.
pub const ATTR_TYPE_INTEGER: i32 = 1 << 2;
// Attribute holds a boolean integer.
pub const ATTR_TYPE_BOOLEAN: i32 = 1 << 3;
// Attribute holds a color value.
pub const ATTR_TYPE_COLOR: i32 = 1 << 4;
// Attribute holds a floating point value.
pub const ATTR_TYPE_FLOAT: i32 = 1 << 5;
// Attribute holds a dimension value, such as "20px".
pub const ATTR_TYPE_DIMENSION: i32 = 1 << 6;
// Attribute holds a fraction value, such as "20%".
pub const ATTR_TYPE_FRACTION: i32 = 1 << 7;
// Attribute holds an enumeration. The enumeration values are
// supplied as additional entries in the map.
pub const ATTR_TYPE_ENUM: i32 = 1 << 16;
// Attribute holds a bitmaks of flags. The flag bit values are
// supplied as additional entries in the map.
pub const ATTR_TYPE_FLAGS: i32 = 1 << 17;

// Enum of localization modes, for use with ATTR_L10N
pub const ATTR_L10N_NOT_REQUIRED: i32 = 0;
pub const ATTR_L10N_SUGGESTED: i32 = 1;
