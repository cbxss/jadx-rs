//! `java.lang.String`: immutable UTF-16, lone surrogates allowed (DEX MUTF-8 strings contain
//! them). Ordering is UTF-16 code-unit order (`String.compareTo`), hashing is `String.hashCode`.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use super::exceptions::{throw, JavaThrowable, STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION};

#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct JStr(Arc<[u16]>);

impl JStr {
	pub fn new() -> JStr {
		JStr::default()
	}

	pub fn from_utf16(units: &[u16]) -> JStr {
		JStr(Arc::from(units))
	}

	pub fn as_utf16(&self) -> &[u16] {
		&self.0
	}

	/// `String.length()`: number of UTF-16 code units.
	pub fn len_utf16(&self) -> usize {
		self.0.len()
	}

	pub fn is_empty(&self) -> bool {
		self.0.is_empty()
	}

	/// `String.charAt(i)`; throws StringIndexOutOfBoundsException like Java.
	pub fn char_at(&self, i: i32) -> u16 {
		if i < 0 || i as usize >= self.0.len() {
			throw(JavaThrowable::new(
				&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Index {} out of bounds for length {}", i, self.0.len()),
			));
		}
		self.0[i as usize]
	}

	/// `String.codePointAt(i)`.
	pub fn code_point_at(&self, i: i32) -> i32 {
		let hi = self.char_at(i);
		let next = i as usize + 1;
		if (0xD800..0xDC00).contains(&hi) && next < self.0.len() {
			let lo = self.0[next];
			if (0xDC00..0xE000).contains(&lo) {
				return (((hi as i32 - 0xD800) << 10) | (lo as i32 - 0xDC00)) + 0x10000;
			}
		}
		hi as i32
	}

	/// `String.compareTo`: lexicographic by UTF-16 code unit, then by length.
	pub fn java_cmp(&self, other: &JStr) -> Ordering {
		self.0.as_ref().cmp(other.0.as_ref())
	}

	/// `String.hashCode()`.
	pub fn java_hash(&self) -> i32 {
		let mut h: i32 = 0;
		for &c in self.0.iter() {
			h = h.wrapping_mul(31).wrapping_add(c as i32);
		}
		h
	}

	/// `String.substring(begin, end)`.
	pub fn substring(&self, begin: i32, end: i32) -> JStr {
		let len = self.0.len() as i32;
		if begin < 0 || end > len || begin > end {
			throw(JavaThrowable::new(
				&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("begin {}, end {}, length {}", begin, end, len),
			));
		}
		JStr::from_utf16(&self.0[begin as usize..end as usize])
	}

	pub fn substring_from(&self, begin: i32) -> JStr {
		self.substring(begin, self.0.len() as i32)
	}

	/// `String.indexOf(String)`; -1 if absent.
	pub fn index_of(&self, s: &JStr) -> i32 {
		self.index_of_from(s, 0)
	}

	pub fn index_of_from(&self, s: &JStr, from: i32) -> i32 {
		let (h, n) = (&self.0, &s.0);
		let start = from.max(0) as usize;
		if n.is_empty() {
			return start.min(h.len()) as i32;
		}
		if n.len() > h.len() {
			return -1;
		}
		(start..=h.len() - n.len()).find(|&i| &h[i..i + n.len()] == n.as_ref()).map_or(-1, |i| i as i32)
	}

	/// `String.indexOf(int ch)` for a BMP char.
	pub fn index_of_char(&self, c: u16) -> i32 {
		self.0.iter().position(|&x| x == c).map_or(-1, |i| i as i32)
	}

	pub fn last_index_of_char(&self, c: u16) -> i32 {
		self.0.iter().rposition(|&x| x == c).map_or(-1, |i| i as i32)
	}

	pub fn last_index_of(&self, s: &JStr) -> i32 {
		let (h, n) = (&self.0, &s.0);
		if n.len() > h.len() {
			return -1;
		}
		(0..=h.len() - n.len()).rev().find(|&i| &h[i..i + n.len()] == n.as_ref()).map_or(-1, |i| i as i32)
	}

	pub fn starts_with(&self, p: &JStr) -> bool {
		self.0.starts_with(&p.0)
	}

	pub fn ends_with(&self, p: &JStr) -> bool {
		self.0.ends_with(&p.0)
	}

	pub fn contains(&self, s: &JStr) -> bool {
		self.index_of(s) >= 0
	}

	pub fn concat(&self, other: &JStr) -> JStr {
		let mut v = Vec::with_capacity(self.0.len() + other.0.len());
		v.extend_from_slice(&self.0);
		v.extend_from_slice(&other.0);
		JStr(Arc::from(v))
	}

	/// `String.replace(CharSequence, CharSequence)`: all non-overlapping occurrences, left to right.
	pub fn replace(&self, target: &JStr, repl: &JStr) -> JStr {
		let (h, t) = (&self.0, &target.0);
		let mut out = Vec::with_capacity(h.len());
		if t.is_empty() {
			for &c in h.iter() {
				out.extend_from_slice(&repl.0);
				out.push(c);
			}
			out.extend_from_slice(&repl.0);
			return JStr(Arc::from(out));
		}
		let mut i = 0;
		while i < h.len() {
			if h.len() - i >= t.len() && &h[i..i + t.len()] == t.as_ref() {
				out.extend_from_slice(&repl.0);
				i += t.len();
			} else {
				out.push(h[i]);
				i += 1;
			}
		}
		JStr(Arc::from(out))
	}

	/// For logs/debugging only: lone surrogates become U+FFFD. Never use for output or ordering.
	pub fn to_string_lossy(&self) -> String {
		String::from_utf16_lossy(&self.0)
	}
}

/// `StringBuilder`: UTF-16, so lone surrogates from DEX strings survive into output.
#[derive(Clone, Default, Debug)]
pub struct JStrBuilder(Vec<u16>);

impl JStrBuilder {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn append(&mut self, s: &JStr) -> &mut Self {
		self.0.extend_from_slice(&s.0);
		self
	}

	/// Append ASCII/BMP literal text or Rust-formatted numbers.
	pub fn append_str(&mut self, s: &str) -> &mut Self {
		self.0.extend(s.encode_utf16());
		self
	}

	pub fn append_char(&mut self, c: u16) -> &mut Self {
		self.0.push(c);
		self
	}

	pub fn len_utf16(&self) -> usize {
		self.0.len()
	}

	pub fn set_length(&mut self, len: usize) {
		self.0.resize(len, 0);
	}

	pub fn build(&self) -> JStr {
		JStr::from_utf16(&self.0)
	}
}

impl From<&str> for JStr {
	fn from(s: &str) -> JStr {
		let v: Vec<u16> = s.encode_utf16().collect();
		JStr(Arc::from(v))
	}
}

impl From<String> for JStr {
	fn from(s: String) -> JStr {
		JStr::from(s.as_str())
	}
}

impl PartialEq<str> for JStr {
	fn eq(&self, other: &str) -> bool {
		self.0.iter().copied().eq(other.encode_utf16())
	}
}

impl PartialEq<&str> for JStr {
	fn eq(&self, other: &&str) -> bool {
		*self == **other
	}
}

/// Writes UTF-16 as text; lone surrogates as U+FFFD (jadx escapes them before output).
impl fmt::Display for JStr {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		for c in char::decode_utf16(self.0.iter().copied()) {
			fmt::Write::write_char(f, c.unwrap_or('\u{FFFD}'))?;
		}
		Ok(())
	}
}

impl fmt::Debug for JStr {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(self, f)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn java_hash_matches_java() {
		assert_eq!(JStr::from("").java_hash(), 0);
		assert_eq!(JStr::from("hello").java_hash(), 99162322);
		assert_eq!(JStr::from("polygenelubricants").java_hash(), i32::MIN);
	}

	#[test]
	fn compare_is_utf16_order() {
		// U+FF61 vs U+1F600 (surrogate pair D83D DE00): UTF-16 order puts the emoji first,
		// UTF-8/char order puts it last.
		let a = JStr::from("\u{FF61}");
		let b = JStr::from("\u{1F600}");
		assert_eq!(b.java_cmp(&a), Ordering::Less);
		assert_eq!(JStr::from("ab").java_cmp(&JStr::from("abc")), Ordering::Less);
	}

	#[test]
	fn lone_surrogate_preserved() {
		let s = JStr::from_utf16(&[0x61, 0xD800, 0x62]);
		assert_eq!(s.len_utf16(), 3);
		assert_eq!(s.char_at(1), 0xD800);
		assert_eq!(s.code_point_at(1), 0xD800);
	}

	#[test]
	fn replace_and_index() {
		let s = JStr::from("a.b.c");
		assert_eq!(s.replace(&".".into(), &"/".into()), "a/b/c");
		assert_eq!(s.index_of(&"b".into()), 2);
		assert_eq!(s.last_index_of_char(b'.' as u16), 3);
		assert_eq!(JStr::from("ab").replace(&"".into(), &"-".into()), "-a-b-");
	}
}
