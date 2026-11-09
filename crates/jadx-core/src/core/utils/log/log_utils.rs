// Ported from jadx-core/src/main/java/jadx/core/utils/log/LogUtils.java

//! `public class LogUtils`: escape input from untrusted sources before it is passed to a logger.
//! Suggested by CodeQL: https://codeql.github.com/codeql-query-help/java/java-log-injection/
//!
//! `LogUtils` has only static members, so they are free functions in this module.

use crate::java::{JStr, JStrBuilder};

/// `private static final Pattern REPLACE_PATTERN = Pattern.compile("[^\\w\\.:;, -]");`
///
/// `java.util.regex` is not available in `crate::java`, and the Rust `regex` crate works on UTF-8
/// `str` (it cannot represent lone surrogates that a Java `String` may hold). The pattern is
/// therefore matched by hand with the same semantics: `\w` is ASCII-only `[a-zA-Z_0-9]` (no
/// `UNICODE_CHARACTER_CLASS`), the matcher walks code points (a valid surrogate pair is one code
/// point, a lone surrogate is one code point), and every code point that is not in the class is
/// one match.
#[allow(dead_code)] // documents the Java pattern; the matcher below implements it
const REPLACE_PATTERN: &str = "[^\\w\\.:;, -]";

/// `"."`, the `replaceAll` replacement string.
const REPLACEMENT: u16 = b'.' as u16;

/// Whether the single UTF-16 unit `c` is inside `[\w\.:;, -]` (ASCII only). Any non-ASCII unit,
/// including every surrogate, is outside the class.
fn is_allowed(c: u16) -> bool {
	matches!(c, 0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A)
		|| matches!(c, 0x5F | 0x2E | 0x3A | 0x3B | 0x2C | 0x20 | 0x2D)
}

/// `public static String escape(String input)`:
/// `if (input == null) return "null";` then `REPLACE_PATTERN.matcher(input).replaceAll(".")`.
pub fn escape_string(input: &JStr) -> JStr {
	// JAVA: input == null → return "null"; unreachable: no Java caller passes a null String
	// (guide rule 3), so the parameter is not an Option.
	// PORTING.md §32 D5: read through the unit view (no widened copy).
	let units = input.units();
	let mut sb = JStrBuilder::new();
	let mut i = 0;
	while i < units.len() {
		let c = units.at(i);
		// One code point: a valid surrogate pair is consumed as a single match.
		if (0xD800..=0xDBFF).contains(&c) && i + 1 < units.len() && (0xDC00..=0xDFFF).contains(&units.at(i + 1)) {
			sb.append_char(REPLACEMENT);
			i += 2;
			continue;
		}
		if is_allowed(c) {
			sb.append_char(c);
		} else {
			sb.append_char(REPLACEMENT);
		}
		i += 1;
	}
	sb.build()
}

/// `public static String escape(byte[] input)`:
/// `if (input == null) return "null";` then `escape(new String(input, StandardCharsets.UTF_8))`.
pub fn escape_byte_arr(input: &[u8]) -> JStr {
	// JAVA: input == null → return "null"; unreachable: no Java caller passes a null byte[]
	// (guide rule 3), so the parameter is not an Option.
	// `new String(bytes, UTF_8)` replaces malformed sequences with U+FFFD, as `from_utf8_lossy` does.
	// JAVA-DIVERGENCE (DIVERGENCES.md needed): the replacement count can differ for malformed input.
	// Verified on JDK 25: `ED A0 80` (encoded surrogate) → 1 U+FFFD in Java, 3 in Rust, so the
	// escaped output has a different length. `E2 82`, `E0 80 80`, `F0 9F 98`, `C3`, `FF 41`, `E2 41`
	// match. No Java caller in jadx-core passes a byte[] (only jadx-gui ADB, out of v1 scope).
	let decoded = JStr::from(String::from_utf8_lossy(input).into_owned());
	escape_string(&decoded)
}
