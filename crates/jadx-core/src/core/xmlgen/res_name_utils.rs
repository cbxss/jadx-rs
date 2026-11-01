// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResNameUtils.java

//! Java class `ResNameUtils` (package-private, private constructor) has only static members;
//! they are free functions here.

use crate::core::deobf::name_mapper;
use crate::java::{JStr, JStrBuilder};

/// `Character.charCount(cp)`.
fn char_count(cp: i32) -> i32 {
	if cp >= 0x10000 { 2 } else { 1 }
}

/// `StringBuilder.appendCodePoint(cp)`.
fn append_code_point(sb: &mut JStrBuilder, cp: i32) {
	if cp >= 0x10000 {
		let v = cp - 0x10000;
		sb.append_char((0xD800 + (v >> 10)) as u16);
		sb.append_char((0xDC00 + (v & 0x3FF)) as u16);
	} else {
		sb.append_char(cp as u16);
	}
}

/// Sanitizes the name so that it can be used as a resource name.
/// By resource name is meant that:
/// - It can be used by aapt2 as a resource entry name.
/// - It can be converted to a valid R class field name.
///
/// If the `name` is already a valid resource name, the method returns it unchanged.
/// If not, the method creates a valid resource name based on `name`, appends the
/// `postfix`, and returns the result.
pub(crate) fn sanitize_as_resource_name(name: &JStr, postfix: &JStr, allow_non_printable: bool) -> JStr {
	if name.is_empty() {
		return postfix.clone();
	}

	// JAVA: new StringBuilder(name.length() + 1) — capacity only
	let mut sb = JStrBuilder::new();
	let mut name_changed = false;

	let mut cp = name.code_point_at(0);
	if is_valid_resource_name_start(cp, allow_non_printable) {
		append_code_point(&mut sb, cp);
	} else {
		sb.append_char(b'_' as u16);
		name_changed = true;

		if is_valid_resource_name_part(cp, allow_non_printable) {
			append_code_point(&mut sb, cp);
		}
	}

	let mut i = char_count(cp);
	while i < name.len_utf16() as i32 {
		cp = name.code_point_at(i);
		if is_valid_resource_name_part(cp, allow_non_printable) {
			append_code_point(&mut sb, cp);
		} else {
			sb.append_char(b'_' as u16);
			name_changed = true;
		}
		i += char_count(cp);
	}

	let sanitized_name = sb.build();
	if name_mapper::is_reserved(&sanitized_name) {
		name_changed = true;
	}

	if name_changed { sanitized_name.concat(postfix) } else { sanitized_name }
}

/// Converts the resource name to a field name of the R class.
pub(crate) fn convert_to_r_field_name(resource_name: &JStr) -> JStr {
	// JAVA: String.replace(char, char) — same result as the CharSequence overload for one char
	resource_name.replace(&JStr::from("."), &JStr::from("_"))
}

/// Determines whether the code point may be part of a resource name as the first character (aapt2 +
/// R class gen).
fn is_valid_resource_name_start(code_point: i32, allow_non_printable: bool) -> bool {
	(allow_non_printable || name_mapper::is_printable_ascii_code_point(code_point))
		&& (is_valid_aapt2_resource_name_start(code_point) && name_mapper::is_valid_identifier_start(code_point))
}

/// Determines whether the code point may be part of a resource name as other than the first
/// character
/// (aapt2 + R class gen).
fn is_valid_resource_name_part(code_point: i32, allow_non_printable: bool) -> bool {
	(allow_non_printable || name_mapper::is_printable_ascii_code_point(code_point))
		&& ((is_valid_aapt2_resource_name_part(code_point) && name_mapper::is_valid_identifier_part(code_point))
			|| code_point == '.' as i32)
}

/// Determines whether the code point may be part of a resource name as the first character (aapt2).
///
/// Source: <https://cs.android.com/android/platform/superproject/+/android15-release:frameworks/base/tools/aapt2/text/Unicode.cpp;l=112>
fn is_valid_aapt2_resource_name_start(code_point: i32) -> bool {
	is_xid_start(code_point) || code_point == '_' as i32
}

/// Determines whether the code point may be part of a resource name as other than the first
/// character (aapt2).
///
/// Source: <https://cs.android.com/android/platform/superproject/+/android15-release:frameworks/base/tools/aapt2/text/Unicode.cpp;l=118>
fn is_valid_aapt2_resource_name_part(code_point: i32) -> bool {
	is_xid_continue(code_point) || code_point == '.' as i32 || code_point == '-' as i32
}

fn is_xid_start(code_point: i32) -> bool {
	// TODO: Need to implement a full check if the code point is XID_Start.
	code_point < 0x0370 && is_unicode_identifier_start(code_point)
}

fn is_xid_continue(code_point: i32) -> bool {
	// TODO: Need to implement a full check if the code point is XID_Continue.
	code_point < 0x0370 && (is_unicode_identifier_part(code_point) && !is_identifier_ignorable(code_point))
}

/// `Character.isUnicodeIdentifierStart(int)`.
fn is_unicode_identifier_start(_code_point: i32) -> bool {
	todo!("needs crate::java::<character>: Character.isUnicodeIdentifierStart(int) (ResNameUtils.java:115)")
}

/// `Character.isUnicodeIdentifierPart(int)`.
fn is_unicode_identifier_part(_code_point: i32) -> bool {
	todo!("needs crate::java::<character>: Character.isUnicodeIdentifierPart(int) (ResNameUtils.java:121)")
}

/// `Character.isIdentifierIgnorable(int)`.
fn is_identifier_ignorable(_code_point: i32) -> bool {
	todo!("needs crate::java::<character>: Character.isIdentifierIgnorable(int) (ResNameUtils.java:121)")
}
