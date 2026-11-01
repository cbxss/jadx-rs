// Ported from jadx-core/src/main/java/jadx/core/utils/StringUtils.java

use std::sync::LazyLock;

use crate::api::args::integer_format::IntegerFormat;
use crate::api::jadx_args::JadxArgs;
use crate::core::deobf::name_mapper;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::fmt;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::list::JList;
use crate::jthrow;

/// Java `class StringUtils` (value type, identity equality; owned by `RootNode.stringUtils`).
#[derive(Clone, Debug)]
pub struct StringUtils {
	escape_unicode: bool,
	integer_format: IntegerFormat,
}

static DEFAULT_INSTANCE: LazyLock<StringUtils> = LazyLock::new(|| StringUtils::new(&JadxArgs::new()));
const WHITES: &str = " \t\r\n\u{000C}\u{0008}";
static WORD_SEPARATORS: LazyLock<JStr> =
	LazyLock::new(|| JStr::from(format!("{}{}", WHITES, "(\")<,>{}=+-*/|[]\\:;'.`~!#^&")));

pub fn get_instance() -> &'static StringUtils {
	&DEFAULT_INSTANCE
}

/// `StringBuilder.appendCodePoint(int)`.
fn append_code_point(sb: &mut JStrBuilder, code_point: i32) {
	if code_point >= 0x10000 {
		let cp = code_point - 0x10000;
		sb.append_char((0xD800 + (cp >> 10)) as u16);
		sb.append_char((0xDC00 + (cp & 0x3FF)) as u16);
	} else {
		sb.append_char(code_point as u16);
	}
}

impl StringUtils {
	pub fn new(args: &JadxArgs) -> StringUtils {
		StringUtils {
			escape_unicode: args.is_escape_unicode(),
			integer_format: args.get_integer_format(),
		}
	}

	pub fn get_integer_format(&self) -> IntegerFormat {
		self.integer_format
	}
}

pub fn visit_code_points(str: &JStr, mut visitor: impl FnMut(i32)) {
	let len = str.len_utf16() as i32;
	let mut offset = 0;
	while offset < len {
		let code_point = str.code_point_at(offset);
		visitor(code_point);
		// Character.charCount
		offset += if code_point >= 0x10000 { 2 } else { 1 };
	}
}

impl StringUtils {
	pub fn unescape_string(&self, str: &JStr) -> JStr {
		let len = str.len_utf16();
		if len == 0 {
			return JStr::from("\"\"");
		}
		let mut res = JStrBuilder::new();
		res.append_char(b'"' as u16);
		visit_code_points(str, |code_point| self.process_code_point(code_point, &mut res));
		res.append_char(b'"' as u16);
		res.build()
	}

	fn process_code_point(&self, code_point: i32, res: &mut JStrBuilder) {
		let str = self.get_special_string_for_code_point(code_point);
		if let Some(str) = str {
			res.append_str(str);
			return;
		}
		if self.is_escape_needed_for_code_point(code_point) {
			res.append_str("\\u").append_str(&format!("{:04x}", code_point));
		} else {
			append_code_point(res, code_point);
		}
	}

	fn is_escape_needed_for_code_point(&self, code_point: i32) -> bool {
		if code_point < 32 {
			return true;
		}
		if code_point < 127 {
			return false;
		}
		if self.escape_unicode {
			return true;
		}
		!name_mapper::is_printable_code_point(code_point)
	}

	/// Represent single char the best way possible
	pub fn unescape_char_char_boolean(&self, c: u16, explicit_cast: bool) -> JStr {
		if c == b'\'' as u16 {
			return JStr::from("'\\''");
		}
		let str = self.get_special_string_for_code_point(c as i32);
		if let Some(str) = str {
			return JStr::from(format!("'{}'", str));
		}
		if c >= 127 && self.escape_unicode {
			return JStr::from(format!("'\\u{:04x}'", c as i32));
		}
		if name_mapper::is_printable_char(c) {
			let mut sb = JStrBuilder::new();
			sb.append_str("'").append_char(c).append_char(b'\'' as u16);
			return sb.build();
		}
		let int_str = (c as i32).to_string();
		if explicit_cast {
			JStr::from(format!("(char) {}", int_str))
		} else {
			JStr::from(int_str)
		}
	}

	pub fn unescape_char_char(&self, ch: u16) -> JStr {
		self.unescape_char_char_boolean(ch, false)
	}

	fn get_special_string_for_code_point(&self, c: i32) -> Option<&'static str> {
		match c {
			0x0A /* '\n' */ => Some("\\n"),
			0x0D /* '\r' */ => Some("\\r"),
			0x09 /* '\t' */ => Some("\\t"),
			0x08 /* '\b' */ => Some("\\b"),
			0x0C /* '\f' */ => Some("\\f"),
			0x27 /* '\'' */ => Some("'"),
			0x22 /* '"' */ => Some("\\\""),
			0x5C /* '\\' */ => Some("\\\\"),

			_ => None,
		}
	}
}

pub fn escape(str: &JStr) -> JStr {
	let len = str.len_utf16() as i32;
	let mut sb = JStrBuilder::new();
	for i in 0..len {
		let c = str.char_at(i);
		match c {
			0x2E /* '.' */ | 0x2F /* '/' */ | 0x3B /* ';' */ | 0x24 /* '$' */ | 0x20 /* ' ' */
			| 0x2C /* ',' */ | 0x3C /* '<' */ => {
				sb.append_char(b'_' as u16);
			}

			0x5B /* '[' */ => {
				sb.append_char(b'A' as u16);
			}

			0x5D /* ']' */ | 0x3E /* '>' */ | 0x3F /* '?' */ | 0x2A /* '*' */ => {}

			_ => {
				sb.append_char(c);
			}
		}
	}
	sb.build()
}

pub fn escape_xml(str: &JStr) -> JStr {
	let len = str.len_utf16() as i32;
	let mut sb = JStrBuilder::new();
	for i in 0..len {
		let c = str.char_at(i);
		let replace = escape_xml_char(c);
		if let Some(replace) = replace {
			sb.append(&replace);
		} else {
			sb.append_char(c);
		}
	}
	sb.build()
}

pub fn escape_res_value(str: &JStr) -> JStr {
	let len = str.len_utf16() as i32;
	let mut sb = JStrBuilder::new();
	for i in 0..len {
		let c = str.char_at(i);
		common_escape_and_append(&mut sb, c);
	}
	sb.build()
}

pub fn escape_res_str_value(str: &JStr) -> JStr {
	let len = str.len_utf16() as i32;
	let mut sb = JStrBuilder::new();
	for i in 0..len {
		let c = str.char_at(i);
		match c {
			0x22 /* '"' */ => {
				sb.append_str("\\\"");
			}
			0x27 /* '\'' */ => {
				sb.append_str("\\'");
			}
			_ => {
				common_escape_and_append(&mut sb, c);
			}
		}
	}
	sb.build()
}

fn escape_xml_char(c: u16) -> Option<JStr> {
	if c <= 0x1F {
		return Some(JStr::from(format!("\\{}", c as i32)));
	}
	match c {
		0x26 /* '&' */ => Some(JStr::from("&amp;")),
		0x3C /* '<' */ => Some(JStr::from("&lt;")),
		0x3E /* '>' */ => Some(JStr::from("&gt;")),
		0x22 /* '"' */ => Some(JStr::from("&quot;")),
		0x27 /* '\'' */ => Some(JStr::from("&apos;")),
		0x5C /* '\\' */ => Some(JStr::from("\\\\")),
		_ => None,
	}
}

fn escape_white_space_char(c: u16) -> Option<JStr> {
	match c {
		0x0A /* '\n' */ => Some(JStr::from("\\n")),
		0x0D /* '\r' */ => Some(JStr::from("\\r")),
		0x09 /* '\t' */ => Some(JStr::from("\\t")),
		0x08 /* '\b' */ => Some(JStr::from("\\b")),
		0x0C /* '\f' */ => Some(JStr::from("\\f")),
		_ => None,
	}
}

fn common_escape_and_append(sb: &mut JStrBuilder, c: u16) {
	let mut replace = escape_white_space_char(c);
	if replace.is_none() {
		replace = escape_xml_char(c);
	}
	if let Some(replace) = replace {
		sb.append(&replace);
	} else {
		sb.append_char(c);
	}
}

pub fn not_empty(str: Option<&JStr>) -> bool {
	matches!(str, Some(s) if !s.is_empty())
}

pub fn is_empty(str: Option<&JStr>) -> bool {
	match str {
		None => true,
		Some(s) => s.is_empty(),
	}
}

pub fn not_blank(str: Option<&JStr>) -> bool {
	// `!str.trim().isEmpty()`: String.trim() strips chars <= ' ' at both ends, so the trimmed
	// string is non-empty iff some char is > ' '.
	not_empty(str) && str.expect("NPE").as_utf16().iter().any(|&c| c > b' ' as u16)
}

pub fn count_matches(str: &JStr, sub_str: &JStr) -> i32 {
	// JAVA: str == null || subStr == null unreachable — callers pass non-null strings
	if str.is_empty() || sub_str.is_empty() {
		return 0;
	}
	let sub_str_len = sub_str.len_utf16() as i32;
	let mut count = 0;
	let mut idx = 0;
	loop {
		idx = str.index_of_from(sub_str, idx);
		if idx == -1 {
			break;
		}
		count += 1;
		idx += sub_str_len;
	}
	count
}

pub fn contains_char(str: &JStr, ch: u16) -> bool {
	str.index_of_char(ch) != -1
}

pub fn remove_char(str: &JStr, ch: u16) -> JStr {
	let pos = str.index_of_char(ch);
	if pos == -1 {
		return str.clone();
	}
	let ch_str = JStr::from_utf16(&[ch]);
	let mut sb = JStrBuilder::new();
	let mut cur;
	let mut next = pos;
	cur = 0;
	loop {
		sb.append(&str.substring(cur, next));
		cur = next + 1;
		next = str.index_of_from(&ch_str, cur);
		if next == -1 {
			sb.append(&str.substring(cur, str.len_utf16() as i32));
			break;
		}
	}
	sb.build()
}

/// returns how many lines does it have between start to pos in content.
pub fn count_lines_by_pos(content: &JStr, pos: i32, start: i32) -> i32 {
	if start >= pos {
		return 0;
	}
	let nl = JStr::from("\n");
	let mut count = 0;
	let mut temp_pos = start;
	loop {
		temp_pos = content.index_of_from(&nl, temp_pos);
		if temp_pos == -1 {
			break;
		}
		if temp_pos >= pos {
			break;
		}
		count += 1;
		temp_pos += 1;
		if !(temp_pos < content.len_utf16() as i32) {
			break;
		}
	}
	count
}

/// returns lines that contain pos to end if end is not -1.
pub fn get_line(content: &JStr, pos: i32, mut end: i32) -> JStr {
	let content_len = content.len_utf16() as i32;
	if pos >= content_len {
		return JStr::from("");
	}
	if end != -1 {
		if end > content_len {
			end = content_len - 1;
		}
	} else {
		end = pos + 1;
	}
	// get to line head
	// `content.lastIndexOf("\n", pos)` (JStr has no from-variant of last_index_of)
	let mut head_pos = if pos < 0 {
		-1
	} else {
		let units = content.as_utf16();
		let from = (pos as usize).min(units.len().saturating_sub(1));
		units[..=from].iter().rposition(|&c| c == b'\n' as u16).map_or(-1, |i| i as i32)
	};
	if head_pos == -1 {
		head_pos = 0;
	}
	// get to line end
	let mut end_pos = content.index_of_from(&JStr::from("\n"), end);
	if end_pos == -1 {
		end_pos = content_len;
	}
	content.substring(head_pos, end_pos)
}

pub fn is_white(chr: u16) -> bool {
	JStr::from(WHITES).index_of_char(chr) != -1
}

pub fn is_word_separator(chr: u16) -> bool {
	WORD_SEPARATORS.index_of_char(chr) != -1
}

pub fn split_by_fixed_string(content: &JStr, split_str: &JStr) -> JList<JStr> {
	if is_empty(Some(content)) {
		return JList::empty_list();
	}
	let mut parts = JList::new();
	let split_len = split_str.len_utf16() as i32;
	let mut pos = 0;
	loop {
		let split = content.index_of_from(split_str, pos);
		if split == -1 {
			parts.add(content.substring_from(pos));
			return parts;
		}
		parts.add(content.substring(pos, split));
		pos = split + split_len;
	}
}

pub fn remove_suffix(str: &JStr, suffix: &JStr) -> JStr {
	if str.ends_with(suffix) {
		return str.substring(0, str.len_utf16() as i32 - suffix.len_utf16() as i32);
	}
	str.clone()
}

pub fn get_prefix(str: &JStr, delim: &JStr) -> Option<JStr> {
	let idx = str.index_of(delim);
	if idx != -1 {
		return Some(str.substring(0, idx));
	}
	None
}

pub fn get_date_text() -> JStr {
	// JAVA: return new SimpleDateFormat("HH:mm:ss").format(new Date());
	// PORTING table: -> crate::java::text::format_local_time_hh_mm_ss() (shim not yet present)
	todo!("needs crate::java::text::format_local_time_hh_mm_ss() (StringUtils.java:408: SimpleDateFormat(\"HH:mm:ss\").format(new Date()))")
}

impl StringUtils {
	fn format_number(&self, number: i64, bytes_len: i32, mut cast: bool) -> JStr {
		let num_str: JStr;
		if self.integer_format.is_hexadecimal() {
			let hex_str = JStr::from(fmt::long_to_hex_string(number));
			if number < 0 {
				// cut leading 'f' for negative numbers to match number type length
				let len = hex_str.len_utf16() as i32;
				num_str = JStr::from("0x").concat(&hex_str.substring(len - bytes_len * 2, len));
				// force cast, because unsigned negative numbers are bigger
				// than signed max value allowed by compiler
				cast = true;
			} else {
				num_str = JStr::from("0x").concat(&hex_str);
			}
		} else {
			num_str = JStr::from(number.to_string());
		}
		if bytes_len == 8 && (number == i64::MIN || number.wrapping_abs() >= i32::MAX as i64) {
			// force cast for long values bigger than min/max int
			// to resolve compiler error: "integer number too large"
			cast = true;
		}
		if cast {
			if bytes_len == 8 {
				let mut sb = JStrBuilder::new();
				sb.append(&num_str).append_char(b'L' as u16);
				return sb.build();
			}
			return JStr::from(get_cast_str(bytes_len)).concat(&num_str);
		}
		num_str
	}
}

fn get_cast_str(bytes_len: i32) -> &'static str {
	match bytes_len {
		1 => "(byte) ",
		2 => "(short) ",
		4 => "(int) ",
		8 => "(long) ",
		_ => jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected number type length: {}", bytes_len),
	}
}

impl StringUtils {
	pub fn format_byte(&self, l: i64, cast: bool) -> JStr {
		self.format_number(l, 1, cast)
	}

	pub fn format_short(&self, l: i64, cast: bool) -> JStr {
		if self.integer_format == IntegerFormat::AUTO {
			match l as i16 {
				i16::MAX => return JStr::from("Short.MAX_VALUE"),
				i16::MIN => return JStr::from("Short.MIN_VALUE"),
				_ => {}
			}
		}
		self.format_number(l, 2, cast)
	}

	pub fn format_integer(&self, l: i64, cast: bool) -> JStr {
		if self.integer_format == IntegerFormat::AUTO {
			match l as i32 {
				i32::MAX => return JStr::from("Integer.MAX_VALUE"),
				i32::MIN => return JStr::from("Integer.MIN_VALUE"),
				_ => {}
			}
		}
		self.format_number(l, 4, cast)
	}

	pub fn format_long(&self, l: i64, cast: bool) -> JStr {
		if self.integer_format == IntegerFormat::AUTO {
			if l == i64::MAX {
				return JStr::from("Long.MAX_VALUE");
			}
			if l == i64::MIN {
				return JStr::from("Long.MIN_VALUE");
			}
		}
		self.format_number(l, 8, cast)
	}
}

pub fn format_double(d: f64) -> JStr {
	if d.is_nan() {
		return JStr::from("Double.NaN");
	}
	if d == f64::NEG_INFINITY {
		return JStr::from("Double.NEGATIVE_INFINITY");
	}
	if d == f64::INFINITY {
		return JStr::from("Double.POSITIVE_INFINITY");
	}
	// Double.MIN_VALUE: smallest positive subnormal
	if d == f64::from_bits(1) {
		return JStr::from("Double.MIN_VALUE");
	}
	if d == f64::MAX {
		return JStr::from("Double.MAX_VALUE");
	}
	// Double.MIN_NORMAL
	if d == f64::MIN_POSITIVE {
		return JStr::from("Double.MIN_NORMAL");
	}
	JStr::from(format!("{}d", fmt::double_to_string(d)))
}

pub fn format_float(f: f32) -> JStr {
	if f.is_nan() {
		return JStr::from("Float.NaN");
	}
	if f == f32::NEG_INFINITY {
		return JStr::from("Float.NEGATIVE_INFINITY");
	}
	if f == f32::INFINITY {
		return JStr::from("Float.POSITIVE_INFINITY");
	}
	// Float.MIN_VALUE: smallest positive subnormal
	if f == f32::from_bits(1) {
		return JStr::from("Float.MIN_VALUE");
	}
	if f == f32::MAX {
		return JStr::from("Float.MAX_VALUE");
	}
	// Float.MIN_NORMAL
	if f == f32::MIN_POSITIVE {
		return JStr::from("Float.MIN_NORMAL");
	}
	JStr::from(format!("{}f", fmt::float_to_string(f)))
}

pub fn capitalize_first_char(str: &JStr) -> JStr {
	if is_empty(Some(str)) {
		return str.clone();
	}
	let c = str.char_at(0);
	// Character.toUpperCase(char): simple (1:1) mapping. Rust's to_uppercase is the full mapping;
	// the only chars whose full mapping is multi-char but whose simple mapping is a different
	// single char are the Greek iota-subscript lowercase letters (SpecialCasing.txt), handled
	// explicitly. Every other multi-char full mapping has simple mapping == the char itself.
	let upper = match c {
		0x1F80..=0x1F87 | 0x1F90..=0x1F97 | 0x1FA0..=0x1FA7 => c + 8,
		0x1FB3 | 0x1FC3 | 0x1FF3 => c + 9,
		_ => match char::from_u32(c as u32) {
		Some(ch) => {
			let mut it = ch.to_uppercase();
			match (it.next(), it.next()) {
				(Some(u), None) if (u as u32) < 0x10000 => u as u32 as u16,
				_ => c,
			}
		}
		None => c,
		},
	};
	let mut sb = JStrBuilder::new();
	sb.append_char(upper).append(&str.substring_from(1));
	sb.build()
}
