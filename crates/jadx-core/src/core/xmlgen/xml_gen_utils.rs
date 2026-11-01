// Ported from jadx-core/src/main/java/jadx/core/xmlgen/XmlGenUtils.java

// NOTE (shared-core gap, reported): `crate::java` has no `java.io` module yet. Like the rest of the
// port (common_file_utils.rs, parser_stream.rs, template_file.rs) this file uses
// `crate::java::io::{InputStream, ByteArrayOutputStream}` with the JDK's shape.
// `NumberFormat.getInstance(Locale.ROOT)` has no shared-core counterpart either; `doubleToString`
// reproduces its `#,##0.###` pattern (with max 4 fraction digits) locally, see `format_root`.

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::core::xmlgen::parser_constants::{
	ATTR_TYPE_BOOLEAN, ATTR_TYPE_COLOR, ATTR_TYPE_DIMENSION, ATTR_TYPE_FLOAT, ATTR_TYPE_FRACTION,
	ATTR_TYPE_INTEGER, ATTR_TYPE_REFERENCE, ATTR_TYPE_STRING, COMPLEX_MANTISSA_MASK, COMPLEX_MANTISSA_SHIFT,
	COMPLEX_RADIX_MASK, COMPLEX_RADIX_SHIFT, COMPLEX_UNIT_DIP, COMPLEX_UNIT_FRACTION,
	COMPLEX_UNIT_FRACTION_PARENT, COMPLEX_UNIT_IN, COMPLEX_UNIT_MASK, COMPLEX_UNIT_MM, COMPLEX_UNIT_PT,
	COMPLEX_UNIT_PX, COMPLEX_UNIT_SP, RADIX_MULTS,
};
use crate::core::xmlgen::resource_storage::ResourceStorage;
use crate::ir::Shared;
use crate::java::fmt::int_to_hex_string;
use crate::java::io::{ByteArrayOutputStream, InputStream};
use crate::java::util::HashSet;
use crate::java::{JResult, JStr, JStrBuilder};

// Java: `private XmlGenUtils() {}` — utility class, no instances; static methods are free functions.

/// Java `public static byte[] readData(InputStream i) throws IOException`
pub fn read_data(i: &mut dyn InputStream) -> JResult<Vec<i8>> {
	let mut buffer = ByteArrayOutputStream::new();
	let mut data: Vec<i8> = vec![0i8; 16384];
	let mut read: i32;
	loop {
		let len = data.len() as i32;
		read = i.read_byte_arr_int_int(&mut data, 0, len)?;
		if read == -1 {
			break;
		}
		// Java: ByteArrayOutputStream.write(byte[], int, int) declares no checked exception.
		buffer.write_byte_arr_int_int(&data, 0, read);
	}
	Ok(buffer.to_byte_array())
}

/// Java `public static ICodeInfo makeXmlDump(ICodeWriter writer, ResourceStorage resStorage)`
pub fn make_xml_dump(writer: &Shared<dyn ICodeWriter>, res_storage: &ResourceStorage) -> Shared<dyn ICodeInfo> {
	let mut writer = writer.get();
	writer.add_string(&JStr::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>"));
	writer.start_line_string(&JStr::from("<resources>"));
	writer.inc_indent();

	let mut added_values: HashSet<JStr> = HashSet::new();
	for ri in res_storage.get_resources() {
		let ri = ri.get();
		let key = {
			let mut sb = JStrBuilder::new();
			sb.append(ri.get_type_name()).append_char(b'.' as u16).append(ri.get_key_name());
			sb.build()
		};
		if added_values.add(key) {
			// Java: String.format("<public type=\"%s\" name=\"%s\" id=\"0x%08x\" />", ..)
			let mut sb = JStrBuilder::new();
			sb.append_str("<public type=\"")
				.append(ri.get_type_name())
				.append_str("\" name=\"")
				.append(ri.get_key_name())
				.append_str("\" id=\"0x")
				.append_str(&format!("{:08x}", ri.get_id() as u32))
				.append_str("\" />");
			let format = sb.build();
			writer.start_line_string(&format);
		}
	}
	writer.dec_indent();
	writer.start_line_string(&JStr::from("</resources>"));
	writer.finish()
}

/// Java `public static String decodeComplex(int data, boolean isFraction)`
pub fn decode_complex(data: i32, is_fraction: bool) -> JStr {
	// Java precedence: `data & (MASK << SHIFT)`, and `(data >> RADIX_SHIFT) & RADIX_MASK`.
	let mut value: f64 = (data & (COMPLEX_MANTISSA_MASK << COMPLEX_MANTISSA_SHIFT)) as f64
		* RADIX_MULTS[((data >> COMPLEX_RADIX_SHIFT) & COMPLEX_RADIX_MASK) as usize];
	let unit_type: i32 = data & COMPLEX_UNIT_MASK;
	let unit: String;
	if is_fraction {
		value *= 100.0;
		match unit_type {
			COMPLEX_UNIT_FRACTION => {
				unit = "%".to_string();
			}
			COMPLEX_UNIT_FRACTION_PARENT => {
				unit = "%p".to_string();
			}

			_ => {
				unit = format!("?f{}", int_to_hex_string(unit_type));
			}
		}
	} else {
		match unit_type {
			COMPLEX_UNIT_PX => {
				unit = "px".to_string();
			}
			COMPLEX_UNIT_DIP => {
				unit = "dp".to_string();
			}
			COMPLEX_UNIT_SP => {
				unit = "sp".to_string();
			}
			COMPLEX_UNIT_PT => {
				unit = "pt".to_string();
			}
			COMPLEX_UNIT_IN => {
				unit = "in".to_string();
			}
			COMPLEX_UNIT_MM => {
				unit = "mm".to_string();
			}

			_ => {
				unit = format!("?d{}", int_to_hex_string(unit_type));
			}
		}
	}
	let mut sb = JStrBuilder::new();
	sb.append(&double_to_string(value)).append_str(&unit);
	sb.build()
}

/// Java `public static String doubleToString(double value)`
pub fn double_to_string(value: f64) -> JStr {
	if double_compare(value, value.floor()) == 0 && !value.is_infinite() {
		// Java `(int) value`: saturating, NaN -> 0 (same as Rust `as i32`).
		return JStr::from((value as i32).to_string());
	}
	// remove trailing zeroes
	// Java: NumberFormat f = NumberFormat.getInstance(Locale.ROOT);
	//       f.setMaximumFractionDigits(4); f.setMinimumIntegerDigits(1); return f.format(value);
	JStr::from(format_root(value, 4))
}

/// Java `public static String floatToString(float value)`
pub fn float_to_string(value: f32) -> JStr {
	double_to_string(value as f64)
}

/// Java `public static String getAttrTypeAsString(int type)` (returns null when no flag is set).
pub fn get_attr_type_as_string(type_: i32) -> Option<JStr> {
	let mut s = String::new();
	if (type_ & ATTR_TYPE_REFERENCE) != 0 {
		s += "|reference";
	}
	if (type_ & ATTR_TYPE_STRING) != 0 {
		s += "|string";
	}
	if (type_ & ATTR_TYPE_INTEGER) != 0 {
		s += "|integer";
	}
	if (type_ & ATTR_TYPE_BOOLEAN) != 0 {
		s += "|boolean";
	}
	if (type_ & ATTR_TYPE_COLOR) != 0 {
		s += "|color";
	}
	if (type_ & ATTR_TYPE_FLOAT) != 0 {
		s += "|float";
	}
	if (type_ & ATTR_TYPE_DIMENSION) != 0 {
		s += "|dimension";
	}
	if (type_ & ATTR_TYPE_FRACTION) != 0 {
		s += "|fraction";
	}
	if s.is_empty() {
		return None;
	}
	// All literals are ASCII, so the UTF-16 substring(1) equals dropping the first byte.
	Some(JStr::from(s).substring_from(1))
}

/// Java `Double.compare(a, b)`: -0.0 < 0.0, NaN equal to itself and greater than everything.
fn double_compare(a: f64, b: f64) -> i32 {
	if a < b {
		return -1;
	}
	if a > b {
		return 1;
	}
	let this_bits = double_to_long_bits(a);
	let another_bits = double_to_long_bits(b);
	if this_bits == another_bits {
		0
	} else if this_bits < another_bits {
		-1
	} else {
		1
	}
}

/// Java `Double.doubleToLongBits` (canonical NaN).
fn double_to_long_bits(d: f64) -> i64 {
	if d.is_nan() {
		0x7ff8000000000000i64
	} else {
		d.to_bits() as i64
	}
}

/// `NumberFormat.getInstance(Locale.ROOT)` (`DecimalFormat` pattern `#,##0.###`, grouping size 3,
/// `RoundingMode.HALF_EVEN` on the exact binary value) with `setMaximumFractionDigits(max_frac)`
/// and `setMinimumIntegerDigits(1)`. Locale.ROOT symbols: '-' minus, '.' decimal, ',' grouping,
/// "\u{221e}" infinity, "NaN".
fn format_root(value: f64, max_frac: usize) -> String {
	if value.is_nan() {
		return "NaN".to_string();
	}
	// DecimalFormat keeps the sign of negative values (including ones that round to zero).
	let negative = value < 0.0 || (value == 0.0 && value.is_sign_negative());
	let abs = value.abs();
	let mut out = String::new();
	if negative {
		out.push('-');
	}
	if abs.is_infinite() {
		out.push('\u{221e}');
		return out;
	}
	// Rust fixed-precision formatting rounds the exact binary value half-to-even, matching the
	// JDK's DecimalFormat (JDK-7131459 fix) for HALF_EVEN.
	let fixed = format!("{:.*}", max_frac, abs);
	let (int_part, frac_part) = match fixed.split_once('.') {
		Some((i, f)) => (i.to_string(), f.trim_end_matches('0').to_string()),
		None => (fixed.clone(), String::new()),
	};
	// grouping by 3 in the integer part
	let digits: Vec<char> = int_part.chars().collect();
	let n = digits.len();
	for (idx, c) in digits.iter().enumerate() {
		if idx > 0 && (n - idx) % 3 == 0 {
			out.push(',');
		}
		out.push(*c);
	}
	if !frac_part.is_empty() {
		out.push('.');
		out.push_str(&frac_part);
	}
	out
}
