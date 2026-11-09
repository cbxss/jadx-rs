// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/tiny/Tiny2Util.java
//! `Tiny2Util` (final class, private constructor) → module statics + free functions.
//! Reference: `javap -c -p -constants` of mapping-io-0.8.0.jar; texts checked with jshell.
//!
//! `java.io.Writer` has no shared-core counterpart: `writeEscaped(String, Writer)` writes into
//! any [`EscapeSink`] (the two `Writer.write` overloads it calls), implemented here for
//! [`JStrBuilder`] and `Vec<u16>` (UTF-16, so lone surrogates pass through as in Java).

use std::sync::LazyLock;

use jadx_java::java::exceptions::RUNTIME_EXCEPTION;
use jadx_java::java::{JResult, JStr, JStrBuilder};
use jadx_java::jthrow;

/// `private static final String toEscape = "\\\n\r\u0000\t"`.
const TO_ESCAPE: [u16; 5] = [b'\\' as u16, b'\n' as u16, b'\r' as u16, 0, b'\t' as u16];
/// `private static final String escaped = "\\nr0t"`.
const ESCAPED: [u16; 5] = [b'\\' as u16, b'n' as u16, b'r' as u16, b'0' as u16, b't' as u16];

/// `static final String escapedNamesProperty = "escaped-names"` (package-private).
pub static ESCAPED_NAMES_PROPERTY: LazyLock<JStr> = LazyLock::new(|| JStr::from("escaped-names"));

/// The subset of `java.io.Writer` used by `writeEscaped`.
pub trait EscapeSink {
	/// `Writer.write(String str, int off, int len)` with `off..off+len` already in bounds.
	fn write_units(&mut self, units: &[u16]) -> JResult<()>;
	/// `Writer.write(int c)` (the low 16 bits).
	fn write_char(&mut self, c: u16) -> JResult<()>;
}

impl EscapeSink for JStrBuilder {
	fn write_units(&mut self, units: &[u16]) -> JResult<()> {
		for &u in units {
			self.append_char(u);
		}
		Ok(())
	}

	fn write_char(&mut self, c: u16) -> JResult<()> {
		self.append_char(c);
		Ok(())
	}
}

impl EscapeSink for Vec<u16> {
	fn write_units(&mut self, units: &[u16]) -> JResult<()> {
		self.extend_from_slice(units);
		Ok(())
	}

	fn write_char(&mut self, c: u16) -> JResult<()> {
		self.push(c);
		Ok(())
	}
}

/// `toEscape.indexOf(c)`.
fn to_escape_index(c: u16) -> i32 {
	TO_ESCAPE.iter().position(|&x| x == c).map_or(-1, |i| i as i32)
}

/// `escaped.indexOf(c)`.
fn escaped_index(c: u16) -> i32 {
	ESCAPED.iter().position(|&x| x == c).map_or(-1, |i| i as i32)
}

/// `public static boolean needEscape(String s)`.
pub fn need_escape(s: &JStr) -> bool {
	s.as_utf16().iter().any(|&c| to_escape_index(c) >= 0)
}

/// `public static void writeEscaped(String s, Writer out) throws IOException`.
pub fn write_escaped<W: EscapeSink + ?Sized>(s: &JStr, out: &mut W) -> JResult<()> {
	let units = &*s.as_utf16();
	let len = units.len();
	let mut start = 0usize;

	for pos in 0..len {
		let idx = to_escape_index(units[pos]);

		if idx >= 0 {
			out.write_units(&units[start..pos])?;
			out.write_char(b'\\' as u16)?;
			out.write_char(ESCAPED[idx as usize])?;
			start = pos + 1;
		}
	}

	out.write_units(&units[start..len])
}

/// `public static String unescape(String str)`. Malformed input unwinds `RuntimeException`
/// ("incomplete escape sequence at the end" / "invalid escape character: \<c>").
pub fn unescape(str: &JStr) -> JStr {
	let s = &*str.as_utf16();
	let mut pos = index_of_char_from(s, b'\\' as u16, 0);
	if pos < 0 {
		return str.clone();
	}

	let mut ret: Vec<u16> = Vec::with_capacity(s.len() - 1);
	let mut start = 0usize;

	loop {
		ret.extend_from_slice(&s[start..pos as usize]);
		pos += 1;
		if pos as usize >= s.len() {
			jthrow!(RUNTIME_EXCEPTION, "incomplete escape sequence at the end");
		}
		let c = s[pos as usize];
		let type_ = escaped_index(c);
		if type_ < 0 {
			jthrow!(RUNTIME_EXCEPTION, "invalid escape character: \\{}", String::from_utf16_lossy(&[c]));
		}
		ret.push(TO_ESCAPE[type_ as usize]);
		start = pos as usize + 1;
		pos = index_of_char_from(s, b'\\' as u16, start as i32);
		if pos < 0 {
			break;
		}
	}

	ret.extend_from_slice(&s[start..]);
	JStr::from_utf16(&ret)
}

/// `String.indexOf(int ch, int fromIndex)`.
fn index_of_char_from(s: &[u16], c: u16, from: i32) -> i32 {
	let start = from.max(0) as usize;
	if start >= s.len() {
		return -1;
	}
	s[start..].iter().position(|&x| x == c).map_or(-1, |i| (start + i) as i32)
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;

	fn show(units: &[u16]) -> String {
		String::from_utf16_lossy(units)
			.replace('\n', "<LF>")
			.replace('\r', "<CR>")
			.replace('\0', "<NUL>")
			.replace('\t', "<TAB>")
	}

	/// Printed by jshell against mapping-io-0.8.0.jar:
	/// ```text
	/// for (String s : ins) { var w = new StringWriter(); Tiny2Util.writeEscaped(s, w); String e = w.toString();
	///   System.out.println(Tiny2Util.needEscape(s) + " [" + <e with LF/CR/NUL/TAB shown> + "] rt=" + Tiny2Util.unescape(e).equals(s)); }
	/// ```
	#[test]
	fn escape_matches_real_library() {
		let ins: Vec<Vec<u16>> = vec![
			"".encode_utf16().collect(),
			"abc".encode_utf16().collect(),
			"a\\b".encode_utf16().collect(),
			"a\nb\rc\0d\te\\".encode_utf16().collect(),
			"\\\\".encode_utf16().collect(),
			"x\u{1}y".encode_utf16().collect(),
			vec![0xD800, b'z' as u16],
		];
		let expected = [
			"false [] rt=true",
			"false [abc] rt=true",
			"true [a\\\\b] rt=true",
			"true [a\\nb\\rc\\0d\\te\\\\] rt=true",
			"true [\\\\\\\\] rt=true",
			"false [x\u{1}y] rt=true",
		];
		for (i, units) in ins.iter().enumerate() {
			let s = JStr::from_utf16(units);
			let mut w: Vec<u16> = Vec::new();
			write_escaped(&s, &mut w).unwrap();
			let mut b = JStrBuilder::new();
			write_escaped(&s, &mut b).unwrap();
			assert_eq!(b.build().as_utf16(), &w[..]);
			let rt = unescape(&JStr::from_utf16(&w)) == s;
			if i < expected.len() {
				assert_eq!(format!("{} [{}] rt={}", need_escape(&s), show(&w), rt), expected[i]);
			} else {
				// lone surrogate passes through untouched (jshell printed "false [?z] rt=true")
				assert!(!need_escape(&s));
				assert_eq!(w, *units);
				assert!(rt);
			}
		}
	}

	/// jshell: `try { Tiny2Util.unescape(s) } catch (Exception ex) { ex.getClass().getName() + ": " + ex.getMessage() }`.
	#[test]
	fn unescape_errors_match_real_library() {
		let cases = [
			("abc\\", "java.lang.RuntimeException: incomplete escape sequence at the end"),
			("a\\x", "java.lang.RuntimeException: invalid escape character: \\x"),
			("\\", "java.lang.RuntimeException: incomplete escape sequence at the end"),
			("a\\nb\\", "java.lang.RuntimeException: incomplete escape sequence at the end"),
			("a\\Nb", "java.lang.RuntimeException: invalid escape character: \\N"),
			("q\\\\\\", "java.lang.RuntimeException: incomplete escape sequence at the end"),
		];
		for (input, expected) in cases {
			let s = JStr::from(input);
			let e = java_try(|| Ok(unescape(&s))).expect_err(input);
			assert!(e.is_instance_of(&RUNTIME_EXCEPTION));
			let msg = e.get_message().map(|m| m.to_string_lossy()).unwrap_or_default();
			assert_eq!(format!("{}: {}", e.class.name, msg), expected);
		}
	}

	#[test]
	fn unescape_matches_real_library() {
		// jshell: unescape("a\\\\b\\tc\\0d") → "a\b<TAB>c<NUL>d"
		let u = unescape(&JStr::from("a\\\\b\\tc\\0d"));
		assert_eq!(show(&u.as_utf16()), "a\\b<TAB>c<NUL>d");
		assert_eq!(unescape(&JStr::from("plain")), JStr::from("plain"));
		assert_eq!(&*ESCAPED_NAMES_PROPERTY, &JStr::from("escaped-names"));
	}
}
