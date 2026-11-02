// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/MappingUtil.java
//! `MappingUtil` (final class, private constructor) → module statics + free functions.
//! Overloads named by OwnershipGen's rule (`mapDesc(String, Map)` → `map_desc_string_map`).
//! Exception texts are those of JDK 25 (`Preconditions.outOfBoundsCheckFromToIndex`), checked
//! with jshell against the 0.8.0 jar.

use std::sync::LazyLock;

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION,
	NEGATIVE_ARRAY_SIZE_EXCEPTION, STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
};
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;

pub static NS_SOURCE_FALLBACK: LazyLock<JStr> = LazyLock::new(|| JStr::from("source"));
pub static NS_TARGET_FALLBACK: LazyLock<JStr> = LazyLock::new(|| JStr::from("target"));

/// `String.indexOf(int ch, int fromIndex)` (negative `from` = 0).
fn index_of_char_from(s: &[u16], c: u16, from: i32) -> i32 {
	let start = from.max(0) as usize;
	if start >= s.len() {
		return -1;
	}
	s[start..].iter().position(|&x| x == c).map_or(-1, |i| (start + i) as i32)
}

/// JDK `Range [from, to) out of bounds for length len` check.
fn check_from_to(class: &'static ThrowableClass, from: i32, to: i32, len: usize) {
	let len = len as i32;
	if from < 0 || from > to || to > len {
		throw(JavaThrowable::new(class, format!("Range [{}, {}) out of bounds for length {}", from, to, len)));
	}
}

/// `String.substring(begin, end)` (JDK 25 message).
fn substring(s: &[u16], begin: i32, end: i32) -> JStr {
	check_from_to(&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION, begin, end, s.len());
	JStr::from_utf16(&s[begin as usize..end as usize])
}

/// `StringBuilder.append(CharSequence s, int start, int end)` (JDK 25 message).
fn append_range(sb: &mut Vec<u16>, s: &[u16], start: i32, end: i32) {
	check_from_to(&INDEX_OUT_OF_BOUNDS_EXCEPTION, start, end, s.len());
	sb.extend_from_slice(&s[start as usize..end as usize]);
}

/// `mapDesc(String desc, Map<String, String> clsMap)`.
pub fn map_desc_string_map(desc: &JStr, cls_map: &HashMap<JStr, JStr>) -> JStr {
	map_desc_string_int_int_map(desc, 0, desc.len_utf16() as i32, cls_map)
}

/// `mapDesc(String desc, int start, int end, Map<String, String> clsMap)`.
/// Like the library, the `'L'` / `';'` searches are not bounded by `end`.
pub fn map_desc_string_int_int_map(desc: &JStr, mut start: i32, end: i32, cls_map: &HashMap<JStr, JStr>) -> JStr {
	let d = desc.as_utf16();
	let mut ret: Option<Vec<u16>> = None;
	let mut search_start = start;
	loop {
		let cls_start = index_of_char_from(d, b'L' as u16, search_start);
		if cls_start < 0 {
			break;
		}
		let cls_end = index_of_char_from(d, b';' as u16, cls_start + 1);
		if cls_end < 0 {
			throw(JavaThrowable::without_message(&ILLEGAL_ARGUMENT_EXCEPTION));
		}
		let cls = substring(d, cls_start + 1, cls_end);
		if let Some(mapped) = cls_map.get(&cls) {
			let sb = ret.get_or_insert_with(|| {
				let cap = end - start;
				if cap < 0 {
					throw(JavaThrowable::new(&NEGATIVE_ARRAY_SIZE_EXCEPTION, cap.to_string()));
				}
				Vec::with_capacity(cap as usize)
			});
			append_range(sb, d, start, cls_start + 1);
			sb.extend_from_slice(mapped.as_utf16());
			start = cls_end;
		}
		search_start = cls_end + 1;
	}
	match ret {
		None => substring(d, start, end),
		Some(mut sb) => {
			append_range(&mut sb, d, start, end);
			JStr::from_utf16(&sb)
		}
	}
}

/// Package-private `toArray(String s)`: `s != null ? new String[] { s } : null`.
#[allow(dead_code)]
pub(crate) fn to_array(s: Option<&JStr>) -> Option<Vec<JStr>> {
	s.map(|s| vec![s.clone()])
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;

	fn cls_map() -> HashMap<JStr, JStr> {
		let mut m = HashMap::new();
		m.insert(JStr::from("a/B"), JStr::from("x/Y"));
		m.insert(JStr::from("C"), JStr::from("Q"));
		m.insert(JStr::from(""), JStr::from("E"));
		m
	}

	/// Result rendered as the jshell fixture prints it: `[result]` or `Throwable.toString()`.
	fn run(f: impl FnOnce() -> JStr) -> String {
		match java_try(|| Ok(f())) {
			Ok(s) => format!("[{}]", s),
			Err(t) => t.to_string(),
		}
	}

	#[test]
	fn constants() {
		assert_eq!(NS_SOURCE_FALLBACK.to_string(), "source");
		assert_eq!(NS_TARGET_FALLBACK.to_string(), "target");
	}

	/// Expected output from jshell + mapping-io-0.8.0.jar (JDK 25.0.4.1).
	#[test]
	fn map_desc_whole_matches_jshell() {
		let m = cls_map();
		let cases = [
			("(La/B;I[La/B;)La/C;", "[(Lx/Y;I[Lx/Y;)La/C;]"),
			("La/B;", "[Lx/Y;]"),
			("I", "[I]"),
			("", "[]"),
			("LC;LC;", "[LQ;LQ;]"),
			("L;", "[LE;]"),
			("(La/B;", "[(Lx/Y;]"),
			("Lfoo;La/B;JLC;", "[Lfoo;Lx/Y;JLQ;]"),
			("(La/B", "java.lang.IllegalArgumentException"),
		];
		for (desc, expected) in cases {
			let d = JStr::from(desc);
			assert_eq!(run(|| map_desc_string_map(&d, &m)), expected, "desc {desc}");
		}
	}

	#[test]
	fn map_desc_range_matches_jshell() {
		let m = cls_map();
		let cases = [
			("XLa/B;LC;Z", 1, 6, "java.lang.IndexOutOfBoundsException: Range [8, 6) out of bounds for length 10"),
			("La/B;LC;", 0, 3, "java.lang.IndexOutOfBoundsException: Range [7, 3) out of bounds for length 8"),
			("La/B;LC;", 6, 8, "[C;]"),
			("LC;LC;", 3, 1, "java.lang.NegativeArraySizeException: -2"),
			("IIII", 3, 1, "java.lang.StringIndexOutOfBoundsException: Range [3, 1) out of bounds for length 4"),
			("La/B;", 0, 9, "java.lang.IndexOutOfBoundsException: Range [4, 9) out of bounds for length 5"),
			("La/Bx", 0, 5, "java.lang.IllegalArgumentException"),
			("LC;", -1, 3, "java.lang.IndexOutOfBoundsException: Range [-1, 1) out of bounds for length 3"),
			("LC;LC;", 1, 3, "java.lang.IndexOutOfBoundsException: Range [5, 3) out of bounds for length 6"),
			("ILC;", 2, 1, "java.lang.StringIndexOutOfBoundsException: Range [2, 1) out of bounds for length 4"),
		];
		for (desc, s, e, expected) in cases {
			let d = JStr::from(desc);
			assert_eq!(run(|| map_desc_string_int_int_map(&d, s, e, &m)), expected, "desc {desc} [{s}, {e})");
		}
	}

	#[test]
	fn to_array_wraps() {
		assert_eq!(to_array(None), None);
		assert_eq!(to_array(Some(&JStr::from("a"))), Some(vec![JStr::from("a")]));
	}
}
