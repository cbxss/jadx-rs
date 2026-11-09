//! `java.lang.String`: immutable UTF-16, lone surrogates allowed (DEX MUTF-8 strings contain
//! them). Ordering is UTF-16 code-unit order (`String.compareTo`), hashing is `String.hashCode`.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use super::exceptions::{throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION, STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION};
use super::lang;

#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct JStr(Arc<[u16]>);

impl JStr {
	pub fn new() -> JStr {
		JStr::default()
	}

	pub fn from_utf16(units: &[u16]) -> JStr {
		JStr(Arc::from(units))
	}

	/// Wraps an already built buffer without copying it (not Java; PORTING.md 24g C7).
	pub fn from_arc(units: Arc<[u16]>) -> JStr {
		JStr(units)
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
		// PORTING.md 31 b) C5: same ordering as the element-by-element slice comparison (first
		// differing code unit, else length), with the common prefix skipped eight units at a time
		// (array equality compiles to wide compares) and the same storage short-cut to Equal.
		let a: &[u16] = &self.0;
		let b: &[u16] = &other.0;
		if a.len() == b.len() && std::ptr::eq(a.as_ptr(), b.as_ptr()) {
			return Ordering::Equal;
		}
		let n = a.len().min(b.len());
		let mut i = 0;
		while i + 8 <= n {
			let x: &[u16; 8] = a[i..i + 8].try_into().unwrap();
			let y: &[u16; 8] = b[i..i + 8].try_into().unwrap();
			if x != y {
				break;
			}
			i += 8;
		}
		while i < n {
			let (x, y) = (a[i], b[i]);
			if x != y {
				return x.cmp(&y);
			}
			i += 1;
		}
		a.len().cmp(&b.len())
	}

	/// `String.hashCode()`.
	pub fn java_hash(&self) -> i32 {
		java_hash_units(&self.0)
	}

	/// `String.substring(begin, end)`.
	pub fn substring(&self, begin: i32, end: i32) -> JStr {
		let len = self.0.len() as i32;
		if begin < 0 || end > len || begin > end {
			throw(JavaThrowable::new(
				&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				// JDK 25 `checkBoundsBeginEnd` → `Preconditions.checkFromToIndex` (SIOOBE formatter)
				format!("Range [{}, {}) out of bounds for length {}", begin, end, len),
			));
		}
		JStr::from_utf16(&self.0[begin as usize..end as usize])
	}

	/// `substring(begin, end).replace(old, new)` for one-unit `old`/`new` in one allocation (not a
	/// Java method; PORTING.md 24g C7). Same bounds check and result as the two calls.
	pub fn substring_replace_char(&self, begin: i32, end: i32, old: u16, new: u16) -> JStr {
		let len = self.0.len() as i32;
		if begin < 0 || end > len || begin > end {
			throw(JavaThrowable::new(
				&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				// JDK 25 `checkBoundsBeginEnd` → `Preconditions.checkFromToIndex` (SIOOBE formatter)
				format!("Range [{}, {}) out of bounds for length {}", begin, end, len),
			));
		}
		JStr(self.0[begin as usize..end as usize].iter().map(|&c| if c == old { new } else { c }).collect())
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
		let mut out = Vec::new();
		if t.len() != 1 {
			out.reserve_exact(h.len());
		}
		if t.is_empty() {
			for &c in h.iter() {
				out.extend_from_slice(&repl.0);
				out.push(c);
			}
			out.extend_from_slice(&repl.0);
			return JStr(Arc::from(out));
		}
		if t.len() == 1 {
			// One-unit target (`replace('/', '.')` and the like): no slice compare per unit, one
			// allocation (PORTING.md 24g C7). Same result as the general loop below.
			let (tc, r) = (t[0], &repl.0);
			if r.len() == 1 {
				let rc = r[0];
				return JStr(h.iter().map(|&c| if c == tc { rc } else { c }).collect());
			}
			for &c in h.iter() {
				if c == tc {
					out.extend_from_slice(r);
				} else {
					out.push(c);
				}
			}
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

	/// `String.trim()`: strips code units `<= U+0020` from both ends.
	pub fn trim(&self) -> JStr {
		let u = &self.0;
		let mut st = 0;
		let mut len = u.len();
		while st < len && u[st] <= 0x20 {
			st += 1;
		}
		while st < len && u[len - 1] <= 0x20 {
			len -= 1;
		}
		if st == 0 && len == u.len() { self.clone() } else { JStr::from_utf16(&u[st..len]) }
	}

	/// `String.toLowerCase()`. The port assumes a root-like default locale (no Turkish /
	/// Lithuanian / Azeri tailoring), so this is `toLowerCase(Locale.ROOT)`.
	pub fn to_lower_case(&self) -> JStr {
		self.to_lower_case_root()
	}

	/// `String.toLowerCase(Locale.ROOT)`: simple mapping per code point, except `İ` (U+0130) →
	/// `i̇` and the contextual final sigma (`Σ` → `ς`). Lone surrogates are kept.
	pub fn to_lower_case_root(&self) -> JStr {
		let u = &self.0;
		let mut out = Vec::with_capacity(u.len());
		let mut i = 0;
		while i < u.len() {
			let (cp, n) = lang::cp_at(u, i);
			match cp {
				0x130 => out.extend_from_slice(&[0x69, 0x307]),
				0x3A3 => out.push(if lang::is_final_cased(u, i) { 0x3C2 } else { 0x3C3 }),
				_ => lang::push_code_point(lang::Character::to_lower_case_int(cp), &mut out),
			}
			i += n;
		}
		JStr(Arc::from(out))
	}

	/// `String.toUpperCase()`; root-like default locale assumed (see `to_lower_case`).
	pub fn to_upper_case(&self) -> JStr {
		self.to_upper_case_root()
	}

	/// `String.toUpperCase(Locale.ROOT)`: full case mapping (`ß` → `SS`). Lone surrogates are kept.
	pub fn to_upper_case_root(&self) -> JStr {
		let u = &self.0;
		let mut out = Vec::with_capacity(u.len());
		let mut i = 0;
		while i < u.len() {
			let (cp, n) = lang::cp_at(u, i);
			lang::push_upper_full(cp, &mut out);
			i += n;
		}
		JStr(Arc::from(out))
	}

	/// `String.equalsIgnoreCase(String)` (non-null argument): same length, and each pair of
	/// chars (code points for surrogate pairs in both) is equal, equal after
	/// `Character.toUpperCase`, or equal after `toLowerCase(toUpperCase(..))`.
	pub fn equals_ignore_case(&self, other: &JStr) -> bool {
		let (a, b) = (&self.0, &other.0);
		if a.len() != b.len() {
			return false;
		}
		let mut i = 0;
		while i < a.len() {
			let (c1, c2) = (a[i] as i32, b[i] as i32);
			i += 1;
			if c1 == c2 {
				continue;
			}
			let (mut cp1, mut cp2) = (c1, c2);
			let is_hi = |c: i32| (0xD800..0xDC00).contains(&c);
			let is_lo = |c: u16| (0xDC00..0xE000).contains(&c);
			if is_hi(c1) && is_hi(c2) && i < a.len() && is_lo(a[i]) && is_lo(b[i]) {
				cp1 = lang::cp_at(a, i - 1).0;
				cp2 = lang::cp_at(b, i - 1).0;
				i += 1;
			} else if is_lo(c1 as u16) && is_lo(c2 as u16) && i >= 2 && is_hi(a[i - 2] as i32) && is_hi(b[i - 2] as i32) {
				// High surrogates matched as chars; compare the pairs as code points (JDK 16+).
				cp1 = lang::cp_at(a, i - 2).0;
				cp2 = lang::cp_at(b, i - 2).0;
			}
			let u1 = lang::Character::to_upper_case_int(cp1);
			let u2 = lang::Character::to_upper_case_int(cp2);
			if u1 == u2 {
				continue;
			}
			if lang::Character::to_lower_case_int(u1) == lang::Character::to_lower_case_int(u2) {
				continue;
			}
			return false;
		}
		true
	}

	/// `String.split(regex)` = `split(regex, 0)`: trailing empty strings removed.
	pub fn split(&self, regex: &JStr) -> Vec<JStr> {
		self.split_limit(regex, 0)
	}

	/// `String.split(regex, limit)` for the regexes jadx uses: a literal (no regex
	/// metacharacters, e.g. `" "`, `","`, `"\r\n"`) or a backslash-escaped non-alphanumeric
	/// char (`"\\."`). Any other regex panics (unsupported). No match → `[this]` (so `""` →
	/// `[""]`); leading and interior empty strings are kept; `limit > 0` caps the pieces (the
	/// last holds the rest); `limit == 0` drops trailing empty strings.
	pub fn split_limit(&self, regex: &JStr, limit: i32) -> Vec<JStr> {
		const META: &[u8] = b".$|()[]{}^?*+\\";
		let r = regex.as_utf16();
		let is_meta = |c: u16| c < 0x80 && META.contains(&(c as u8));
		let needle: &[u16] = if r.len() == 2 && r[0] == b'\\' as u16 && !(r[1] < 0x80 && (r[1] as u8).is_ascii_alphanumeric()) {
			&r[1..]
		} else if !r.is_empty() && !r.iter().any(|&c| is_meta(c)) {
			r
		} else {
			panic!("JStr::split: unsupported regex {:?}", regex)
		};
		let u = &self.0;
		let limited = limit > 0;
		let mut list: Vec<JStr> = Vec::new();
		let mut off = 0usize;
		let mut found_any = false;
		let mut pos = 0usize;
		while pos + needle.len() <= u.len() {
			if &u[pos..pos + needle.len()] != needle {
				pos += 1;
				continue;
			}
			found_any = true;
			if !limited || (list.len() as i32) < limit - 1 {
				list.push(JStr::from_utf16(&u[off..pos]));
				off = pos + needle.len();
				pos = off;
			} else {
				break;
			}
		}
		if !found_any {
			return vec![self.clone()];
		}
		if !limited || (list.len() as i32) < limit {
			list.push(JStr::from_utf16(&u[off..]));
		}
		if limit == 0 {
			while list.last().is_some_and(|s| s.is_empty()) {
				list.pop();
			}
		}
		list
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

	/// `append(String)` with a possibly-null argument: `None` appends `"null"` (Java
	/// `String.valueOf`).
	pub fn append_nullable(&mut self, s: Option<&JStr>) -> &mut Self {
		match s {
			Some(s) => self.append(s),
			None => self.append_str("null"),
		}
	}

	/// `StringBuilder.appendCodePoint(int)`: a BMP code point is appended as one unit, a
	/// supplementary one as a surrogate pair (`Character.toChars`); anything else throws
	/// `IllegalArgumentException`.
	pub fn append_code_point(&mut self, code_point: i32) -> &mut Self {
		if (code_point as u32) >> 16 == 0 {
			// Character.isBmpCodePoint
			self.0.push(code_point as u16);
		} else if (code_point as u32) < 0x11_0000 {
			// Character.isValidCodePoint -> Character.toSurrogates
			let cp = code_point as u32;
			// highSurrogate: (cp >>> 10) + (MIN_HIGH_SURROGATE - (MIN_SUPPLEMENTARY_CODE_POINT >>> 10))
			self.0.push(((cp >> 10) + (0xD800 - (0x10000 >> 10))) as u16);
			// lowSurrogate: (cp & 0x3ff) + MIN_LOW_SURROGATE
			self.0.push(((cp & 0x3FF) + 0xDC00) as u16);
		} else {
			throw(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				format!("Not a valid Unicode code point: 0x{:X}", code_point),
			));
		}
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

	/// PORTING.md 31 a M2: the builder's UTF-16 units, borrowed (Java code reads the builder
	/// through `toString()` / `substring`; this lets a caller build the one `String` it needs
	/// without an intermediate copy).
	pub fn as_utf16(&self) -> &[u16] {
		&self.0
	}

	/// PORTING.md 31 a M2: `StringBuilder.append(CharSequence)` with another builder
	/// (Java `buf.append(code.buf)`): appends its units without building a `String` first.
	pub fn append_builder(&mut self, other: &JStrBuilder) -> &mut Self {
		self.0.extend_from_slice(&other.0);
		self
	}
}

/// `String.valueOf(Object)` for a possibly-null string: `None` -> `"null"`.
pub fn value_of_nullable(s: Option<&JStr>) -> JStr {
	match s {
		Some(s) => s.clone(),
		None => JStr::from("null"),
	}
}

// ---- Kotlin stdlib String helpers (PORTING.md 19l) ----

/// Kotlin `Char.isWhitespace()`: `Character.isWhitespace(c) || Character.isSpaceChar(c)`.
/// `Character.isSpaceChar` is general category Zs / Zl / Zp.
fn kt_is_whitespace(c: u16) -> bool {
	let cp = c as i32;
	lang::Character::is_whitespace(cp)
		|| matches!(
			lang::Character::get_type(cp),
			lang::Character::SPACE_SEPARATOR | lang::Character::LINE_SEPARATOR | lang::Character::PARAGRAPH_SEPARATOR
		)
}

/// Kotlin `CharSequence.trim()` / `String.trim()`: strips UTF-16 units from both ends while
/// Kotlin `Char.isWhitespace` holds. Distinct from Java `String.trim()` ([`JStr::trim`]).
pub fn kt_trim(s: &JStr) -> JStr {
	let u = s.as_utf16();
	let mut start = 0;
	let mut end = u.len();
	while start < end && kt_is_whitespace(u[start]) {
		start += 1;
	}
	while end > start && kt_is_whitespace(u[end - 1]) {
		end -= 1;
	}
	if start == 0 && end == u.len() { s.clone() } else { JStr::from_utf16(&u[start..end]) }
}

/// Kotlin `String.substringBefore(Char)`: whole string when the delimiter is missing.
pub fn kt_substring_before_char(s: &JStr, delimiter: u16) -> JStr {
	let i = s.index_of_char(delimiter);
	if i == -1 { s.clone() } else { s.substring(0, i) }
}

/// Kotlin `String.substringAfter(Char)`: whole string when the delimiter is missing.
pub fn kt_substring_after_char(s: &JStr, delimiter: u16) -> JStr {
	let i = s.index_of_char(delimiter);
	if i == -1 { s.clone() } else { s.substring(i + 1, s.len_utf16() as i32) }
}

/// Kotlin `String.substringBeforeLast(Char)`: whole string when the delimiter is missing.
pub fn kt_substring_before_last_char(s: &JStr, delimiter: u16) -> JStr {
	let i = s.last_index_of_char(delimiter);
	if i == -1 { s.clone() } else { s.substring(0, i) }
}

/// Kotlin `String.substringAfter(String)`: whole string when the delimiter is missing.
pub fn kt_substring_after_string(s: &JStr, delimiter: &JStr) -> JStr {
	let i = s.index_of(delimiter);
	if i == -1 { s.clone() } else { s.substring(i + delimiter.len_utf16() as i32, s.len_utf16() as i32) }
}

/// Kotlin `String.substringBefore(Char)` (alias of [`kt_substring_before_char`]).
pub fn kt_substring_before(s: &JStr, delimiter: u16) -> JStr {
	kt_substring_before_char(s, delimiter)
}

/// Kotlin `String.substringAfter(Char)` (alias of [`kt_substring_after_char`]).
pub fn kt_substring_after(s: &JStr, delimiter: u16) -> JStr {
	kt_substring_after_char(s, delimiter)
}

/// `String.hashCode()` over UTF-16 units: `s[0]*31^(n-1) + ... + s[n-1]` in wrapping `int`.
/// Four units per step (`h*31^4 + c0*31^3 + c1*31^2 + c2*31 + c3`): the same polynomial in
/// Z/2^32 (wrapping `*` and `+` are ring operations), with fewer dependent multiplies.
#[inline]
fn java_hash_units(units: &[u16]) -> i32 {
	const P2: i32 = 31 * 31;
	const P3: i32 = 31 * 31 * 31;
	const P4: i32 = 31 * 31 * 31 * 31;
	let mut h: i32 = 0;
	let mut chunks = units.chunks_exact(4);
	for c in &mut chunks {
		h = h
			.wrapping_mul(P4)
			.wrapping_add((c[0] as i32).wrapping_mul(P3))
			.wrapping_add((c[1] as i32).wrapping_mul(P2))
			.wrapping_add((c[2] as i32).wrapping_mul(31))
			.wrapping_add(c[3] as i32);
	}
	for &c in chunks.remainder() {
		h = h.wrapping_mul(31).wrapping_add(c as i32);
	}
	h
}

/// UTF-16 of `s` in one exact allocation (the `Arc` slice; no growing `Vec` and copy).
fn utf16_arc(s: &str) -> Arc<[u16]> {
	if s.is_ascii() {
		// `Bytes` + `Map` is `TrustedLen`: `Arc<[T]>::from_iter` allocates the exact length once.
		return s.bytes().map(u16::from).collect();
	}
	let n = s.encode_utf16().count();
	let mut a: Arc<[u16]> = std::iter::repeat_n(0u16, n).collect();
	let dst = Arc::get_mut(&mut a).expect("fresh Arc is unique");
	for (d, u) in dst.iter_mut().zip(s.encode_utf16()) {
		*d = u;
	}
	a
}

impl From<&str> for JStr {
	fn from(s: &str) -> JStr {
		JStr(utf16_arc(s))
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

	/// JDK 25: `"abcd".substring(2, 1)` / `substring(-1, 2)` / `substring(1, 9)` / `substring(5)`.
	#[test]
	fn substring_out_of_range_messages_like_jdk25() {
		fn msg(f: impl FnOnce()) -> String {
			let e = crate::java::exceptions::java_try(|| {
				f();
				Ok(())
			})
			.unwrap_err();
			assert!(e.is_instance_of(&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION));
			e.get_message().unwrap().to_string()
		}
		let s = JStr::from("abcd");
		assert_eq!(msg(|| { s.substring(2, 1); }), "Range [2, 1) out of bounds for length 4");
		assert_eq!(msg(|| { s.substring(-1, 2); }), "Range [-1, 2) out of bounds for length 4");
		assert_eq!(msg(|| { s.substring(1, 9); }), "Range [1, 9) out of bounds for length 4");
		assert_eq!(msg(|| { s.substring_from(5); }), "Range [5, 4) out of bounds for length 4");
		assert_eq!(msg(|| { s.substring_replace_char(3, 2, 0x61, 0x62); }), "Range [3, 2) out of bounds for length 4");
	}

	#[test]
	fn java_hash_unrolled_equals_sequential() {
		fn seq(u: &[u16]) -> i32 {
			let mut h: i32 = 0;
			for &c in u {
				h = h.wrapping_mul(31).wrapping_add(c as i32);
			}
			h
		}
		// xorshift: deterministic pseudo-random UTF-16 (incl. surrogates and 0xFFFF)
		let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
		let mut next = || {
			x ^= x << 13;
			x ^= x >> 7;
			x ^= x << 17;
			x
		};
		for len in 0..=200usize {
			for _ in 0..20 {
				let v: Vec<u16> = (0..len)
					.map(|_| {
						let r = next();
						if r & 3 == 0 { (r >> 8) as u16 } else { 0x20 + ((r >> 8) % 95) as u16 }
					})
					.collect();
				assert_eq!(java_hash_units(&v), seq(&v), "len {len}");
			}
		}
	}

	#[test]
	fn from_str_same_units_as_encode_utf16() {
		for s in ["", "a", "hello", "ascii only 0123", "\u{e9}t\u{e9}", "\u{1F600}x\u{FF61}", "mixed \u{4e2d}\u{6587} text"] {
			let expect: Vec<u16> = s.encode_utf16().collect();
			assert_eq!(&*JStr::from(s).0, &expect[..]);
			assert_eq!(&*JStr::from(s.to_string()).0, &expect[..]);
		}
	}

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
	fn trim_and_case() {
		assert_eq!(JStr::from(" \t a b \u{0} ").trim(), "a b");
		assert_eq!(JStr::from("\u{A0}x\u{A0}").trim(), "\u{A0}x\u{A0}"); // only <= U+0020
		assert_eq!(JStr::from("   ").trim(), "");
		assert_eq!(JStr::from("Straße").to_upper_case_root(), "STRASSE");
		assert_eq!(JStr::from("ǅ").to_upper_case(), "Ǆ");
		assert_eq!(JStr::from("ᾀ").to_upper_case(), "ἈΙ");
		assert_eq!(JStr::from("İ").to_lower_case_root(), "i\u{307}");
		assert_eq!(JStr::from("ABC").to_lower_case(), "abc");
		let lone = JStr::from_utf16(&[0x41, 0xD800, 0x42]);
		assert_eq!(lone.to_lower_case().as_utf16(), &[0x61, 0xD800, 0x62]);
		assert_eq!(JStr::from("\u{10400}").to_lower_case(), "\u{10428}");
	}

	#[test]
	fn final_sigma_matches_jdk25() {
		// Expected values observed on OpenJDK 25.0.4 String.toLowerCase(Locale.ROOT).
		let cases = [
			("AΣ", "aς"), ("A Σ", "a σ"), ("Σ", "σ"), ("A.Σ", "a.ς"), ("A..Σ", "a..σ"),
			("AΣ.", "aς."), ("AΣ.B", "aσ.b"), ("AΣ_B", "aσ_b"), ("A_Σ", "a_ς"), ("A\u{301}Σ", "a\u{301}ς"),
			("A\u{AD}Σ", "a\u{AD}ς"), ("A-Σ", "a-ς"), ("A:Σ", "a:σ"), ("1Σ", "1σ"), ("AΣΣ", "aσς"),
			("AΣ1B", "aσ1b"), ("A,Σ", "a,σ"), ("A\u{2019}Σ", "a\u{2019}σ"), ("ΣA", "σa"), ("AΣ A", "aς a"),
			("A1Σ", "a1ς"), ("AΣ1", "aς1"), ("A'Σ", "a'ς"), ("AΣ'", "aς'"), ("A1.Σ", "a1.σ"),
			("AあΣ", "aあσ"), ("AⅠΣ", "aⅰς"), ("ʰΣ", "ʰς"), ("AⒶΣ", "aⓐσ"), ("ͺΣ", "ͺς"), ("A\u{200D}Σ", "a\u{200D}ς"),
		];
		for (input, expected) in cases {
			assert_eq!(JStr::from(input).to_lower_case_root(), expected, "{}", input);
		}
	}

	#[test]
	fn equals_ignore_case_jdk() {
		assert!(JStr::from("HeLLo").equals_ignore_case(&"hello".into()));
		assert!(!JStr::from("ß").equals_ignore_case(&"SS".into()));
		assert!(JStr::from("\u{130}").equals_ignore_case(&"i".into()));
		assert!(JStr::from("\u{131}").equals_ignore_case(&"I".into()));
		assert!(JStr::from("K").equals_ignore_case(&"\u{212A}".into()));
		assert!(JStr::from("\u{10400}").equals_ignore_case(&"\u{10428}".into()));
		assert!(!JStr::from("a").equals_ignore_case(&"ab".into()));
		let u = |v: &[u16]| JStr::from_utf16(v);
		assert!(!u(&[0xDC00]).equals_ignore_case(&u(&[0xDC28])));
		assert!(u(&[0xD801, 0xD801, 0xDC00]).equals_ignore_case(&u(&[0xD801, 0xD801, 0xDC28])));
		assert!(!u(&[0xD801, 0xDC00, 0xDC00]).equals_ignore_case(&u(&[0xD801, 0xDC28, 0xDC28])));
	}

	#[test]
	fn split_java_semantics() {
		let sp = |s: &str, r: &str| JStr::from(s).split(&r.into()).iter().map(|x| x.to_string()).collect::<Vec<_>>();
		assert_eq!(sp("1.0..", "\\."), ["1", "0"]);
		assert_eq!(sp("", "\\."), [""]);
		assert_eq!(sp(".5", "\\."), ["", "5"]);
		assert_eq!(sp("a..b", "\\."), ["a", "", "b"]);
		assert_eq!(sp(",", ","), Vec::<String>::new());
		assert_eq!(sp("ab cd", " "), ["ab", "cd"]);
		assert_eq!(sp("a\r\nb\r\n", "\r\n"), ["a", "b"]);
		let spl = |s: &str, r: &str, l: i32| JStr::from(s).split_limit(&r.into(), l).iter().map(|x| x.to_string()).collect::<Vec<_>>();
		assert_eq!(spl("a/b/c", "/", 2), ["a", "b/c"]);
		assert_eq!(spl("a,,", ",", -1), ["a", "", ""]);
		assert_eq!(spl("a,b", ",", 1), ["a,b"]);
		assert_eq!(spl("x", ",", 2), ["x"]);
	}

	#[test]
	fn replace_and_index() {
		let s = JStr::from("a.b.c");
		assert_eq!(s.replace(&".".into(), &"/".into()), "a/b/c");
		assert_eq!(s.index_of(&"b".into()), 2);
		assert_eq!(s.last_index_of_char(b'.' as u16), 3);
		assert_eq!(JStr::from("ab").replace(&"".into(), &"-".into()), "-a-b-");
	}

	#[test]
	fn nullable_render_like_java() {
		// Java: "a" + (String) null + "b" -> "anullb"; String.valueOf((Object) null) -> "null".
		let mut sb = JStrBuilder::new();
		sb.append_str("a").append_nullable(None).append_nullable(Some(&JStr::from("b")));
		assert_eq!(sb.build(), "anullb");
		assert_eq!(value_of_nullable(None), "null");
		assert_eq!(value_of_nullable(Some(&JStr::from("x"))), "x");
	}
}

#[cfg(test)]
mod c5_tests {
	use super::*;

	/// PORTING.md 31 b) C5: `java_cmp` equals the naive `String.compareTo` (first differing UTF-16
	/// unit, else length) on random strings with long shared prefixes, surrogates and every length
	/// around the 8-unit step, and on shared storage.
	#[test]
	fn c5_java_cmp_matches_naive() {
		fn naive(a: &[u16], b: &[u16]) -> Ordering {
			let n = a.len().min(b.len());
			for i in 0..n {
				if a[i] != b[i] {
					return a[i].cmp(&b[i]);
				}
			}
			a.len().cmp(&b.len())
		}
		let mut rng: u64 = 0x1234_5678_9abc_def1;
		let mut next = || {
			rng ^= rng << 13;
			rng ^= rng >> 7;
			rng ^= rng << 17;
			rng
		};
		let alphabet: [u16; 8] = [0x2e, 0x61, 0x62, 0x7a, 0xd800, 0xdc00, 0xffff, 0x0];
		for _ in 0..20_000 {
			let prefix_len = (next() % 40) as usize;
			let prefix: Vec<u16> = (0..prefix_len).map(|_| alphabet[(next() % 8) as usize]).collect();
			let mut a = prefix.clone();
			let mut b = prefix;
			for _ in 0..(next() % 12) {
				a.push(alphabet[(next() % 8) as usize]);
			}
			for _ in 0..(next() % 12) {
				b.push(alphabet[(next() % 8) as usize]);
			}
			let (ja, jb) = (JStr::from_utf16(&a), JStr::from_utf16(&b));
			assert_eq!(ja.java_cmp(&jb), naive(&a, &b), "{a:?} {b:?}");
			assert_eq!(jb.java_cmp(&ja), naive(&b, &a), "{b:?} {a:?}");
			assert_eq!(ja.java_cmp(&ja.clone()), Ordering::Equal);
			assert_eq!(ja.java_cmp(&JStr::from_utf16(&a)), Ordering::Equal);
		}
	}
}
