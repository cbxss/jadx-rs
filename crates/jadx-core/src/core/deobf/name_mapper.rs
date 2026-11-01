// Ported from jadx-core/src/main/java/jadx/core/deobf/NameMapper.java

//! Java class `NameMapper` (private constructor) has only static members; they are free
//! functions here.

use std::sync::LazyLock;

use crate::core::utils::string_utils;
use crate::java::util::HashSet;
use crate::java::{Character, JStr, JStrBuilder};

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

/// `Character.isJavaIdentifierStart(int)`.
fn character_is_java_identifier_start(code_point: i32) -> bool {
	Character::is_java_identifier_start(code_point)
}

/// `Character.isJavaIdentifierPart(int)`.
fn character_is_java_identifier_part(code_point: i32) -> bool {
	Character::is_java_identifier_part(code_point)
}

/// `Character.isISOControl(int)`: `[\u0000-\u001F]` or `[\u007F-\u009F]` (JDK definition).
fn character_is_iso_control(code_point: i32) -> bool {
	code_point <= 0x9F && (code_point >= 0x7F || (code_point >> 5) == 0)
}

/// `Character.isWhitespace(int)`.
fn character_is_whitespace(code_point: i32) -> bool {
	Character::is_whitespace(code_point)
}

/// `Character.getType(int)` checked against CONTROL / FORMAT / PRIVATE_USE / SURROGATE /
/// UNASSIGNED.
fn character_type_is_control_format_private_use_surrogate_or_unassigned(code_point: i32) -> bool {
	// JAVA: switch (Character.getType(codePoint)) { case CONTROL: case FORMAT: case PRIVATE_USE:
	// case SURROGATE: case UNASSIGNED: return false; }
	let t = Character::get_type(code_point);
	t == Character::CONTROL
		|| t == Character::FORMAT
		|| t == Character::PRIVATE_USE
		|| t == Character::SURROGATE
		|| t == Character::UNASSIGNED
}

/// Java `public static final Pattern VALID_JAVA_IDENTIFIER` — pattern source. No regex in the
/// shared core: matching is hand-written in [`valid_java_identifier_matches`].
pub const VALID_JAVA_IDENTIFIER: &str = "\\p{javaJavaIdentifierStart}\\p{javaJavaIdentifierPart}*";

/// `VALID_JAVA_IDENTIFIER.matcher(str).matches()`: whole string, by code point
/// (`\p{javaJavaIdentifierStart}` = `Character.isJavaIdentifierStart`,
/// `\p{javaJavaIdentifierPart}` = `Character.isJavaIdentifierPart`).
pub fn valid_java_identifier_matches(str: &JStr) -> bool {
	matches_identifier_range(str, 0, str.len_utf16() as i32)
}

/// Matches `\p{javaJavaIdentifierStart}\p{javaJavaIdentifierPart}*` against `str[start..end)`.
fn matches_identifier_range(str: &JStr, start: i32, end: i32) -> bool {
	if start >= end {
		return false;
	}
	let first = str.code_point_at(start);
	if !character_is_java_identifier_start(first) {
		return false;
	}
	let mut offset = start + char_count(first);
	while offset < end {
		let cp = str.code_point_at(offset);
		if !character_is_java_identifier_part(cp) {
			return false;
		}
		offset += char_count(cp);
	}
	true
}

/// Java `private static final Pattern VALID_JAVA_FULL_IDENTIFIER =
/// Pattern.compile("(" + VALID_JAVA_IDENTIFIER + "\\.)*" + VALID_JAVA_IDENTIFIER)`.
/// `matcher(str).matches()`: `'.'` is never a Java identifier part, so the match is exactly
/// "every `'.'`-separated segment matches `VALID_JAVA_IDENTIFIER`" (no backtracking choices).
fn valid_java_full_identifier_matches(str: &JStr) -> bool {
	let len = str.len_utf16() as i32;
	let mut seg_start = 0;
	let mut i = 0;
	while i < len {
		if str.char_at(i) == b'.' as u16 {
			if !matches_identifier_range(str, seg_start, i) {
				return false;
			}
			seg_start = i + 1;
		}
		i += 1;
	}
	matches_identifier_range(str, seg_start, len)
}

/// Java `private static final Set<String> RESERVED_NAMES` (lookup-only).
static RESERVED_NAMES: LazyLock<HashSet<JStr>> = LazyLock::new(|| {
	let mut set = HashSet::new();
	for s in [
		"_",
		"abstract",
		"assert",
		"boolean",
		"break",
		"byte",
		"case",
		"catch",
		"char",
		"class",
		"const",
		"continue",
		"default",
		"do",
		"double",
		"else",
		"enum",
		"extends",
		"false",
		"final",
		"finally",
		"float",
		"for",
		"goto",
		"if",
		"implements",
		"import",
		"instanceof",
		"int",
		"interface",
		"long",
		"native",
		"new",
		"null",
		"package",
		"private",
		"protected",
		"public",
		"return",
		"short",
		"static",
		"strictfp",
		"super",
		"switch",
		"synchronized",
		"this",
		"throw",
		"throws",
		"transient",
		"true",
		"try",
		"void",
		"volatile",
		"while",
	] {
		set.add(JStr::from(s));
	}
	set
});

pub fn is_reserved(str: &JStr) -> bool {
	RESERVED_NAMES.contains(str)
}

pub fn is_valid_identifier(str: &JStr) -> bool {
	string_utils::not_empty(Some(str)) && !is_reserved(str) && valid_java_identifier_matches(str)
}

pub fn is_valid_full_identifier(str: &JStr) -> bool {
	string_utils::not_empty(Some(str)) && !is_reserved(str) && valid_java_full_identifier_matches(str)
}

pub fn is_valid_and_printable(str: &JStr) -> bool {
	is_valid_identifier(str) && is_all_chars_printable(str)
}

pub fn is_valid_identifier_start(code_point: i32) -> bool {
	character_is_java_identifier_start(code_point)
}

pub fn is_valid_identifier_part(code_point: i32) -> bool {
	character_is_java_identifier_part(code_point)
}

pub fn is_printable_char(c: u16) -> bool {
	32 <= c && c <= 126
}

pub fn is_printable_ascii_code_point(c: i32) -> bool {
	32 <= c && c <= 126
}

pub fn is_printable_code_point(code_point: i32) -> bool {
	if character_is_iso_control(code_point) {
		return false;
	}
	if character_is_whitespace(code_point) {
		// don't print whitespaces other than standard one
		return code_point == ' ' as i32;
	}
	if character_type_is_control_format_private_use_surrogate_or_unassigned(code_point) {
		return false;
	}
	true
}

pub fn is_all_chars_printable(str: &JStr) -> bool {
	let len = str.len_utf16() as i32;
	let mut offset = 0;
	while offset < len {
		let code_point = str.code_point_at(offset);
		if !is_printable_ascii_code_point(code_point) {
			return false;
		}
		offset += char_count(code_point);
	}
	true
}

/// Return modified string with removed:
/// - not printable chars (including unicode)
/// - chars not valid for java identifier part
///
/// Note: this 'middle' method must be used with prefixed string:
/// - can leave invalid chars for java identifier start (i.e numbers)
/// - result not checked for reserved words
pub fn remove_invalid_chars_middle(name: &JStr) -> JStr {
	if is_valid_identifier(name) && is_all_chars_printable(name) {
		return name.clone();
	}
	// JAVA: new StringBuilder(len) — capacity only
	let mut sb = JStrBuilder::new();
	string_utils::visit_code_points(name, |code_point| {
		if is_printable_ascii_code_point(code_point) && is_valid_identifier_part(code_point) {
			append_code_point(&mut sb, code_point);
		}
	});
	sb.build()
}

/// Return string with removed invalid chars, see [`remove_invalid_chars_middle`]
///
/// Prepend prefix if first char is not valid as java identifier start char.
pub fn remove_invalid_chars(name: &JStr, prefix: &JStr) -> JStr {
	let result = remove_invalid_chars_middle(name);
	if !result.is_empty() {
		let code_point = result.code_point_at(0);
		if !is_valid_identifier_start(code_point) {
			return prefix.concat(&result);
		}
	}
	result
}

pub fn remove_non_printable_characters(name: &JStr) -> JStr {
	// JAVA: new StringBuilder(name.length()) — capacity only
	let mut sb = JStrBuilder::new();
	string_utils::visit_code_points(name, |code_point| {
		if is_printable_ascii_code_point(code_point) {
			append_code_point(&mut sb, code_point);
		}
	});
	sb.build()
}
