//! `java.lang.String`: immutable UTF-16, lone surrogates allowed (DEX MUTF-8 strings contain
//! them). Ordering is UTF-16 code-unit order (`String.compareTo`), hashing is `String.hashCode`.
//!
//! PORTING.md §32 D5 (compact strings): like Java 9+ (`String.coder`), a string whose UTF-16 units
//! are all `<= 0xFF` is stored one byte per unit (LATIN1), any other string two bytes per unit
//! (UTF16). The representation is canonical (a string is LATIN1 exactly when it can be), so
//! equality and `Hash` stay plain comparisons of the stored bytes, and every operation still
//! works on UTF-16 code units: lengths, indexes, `charAt`, `compareTo`, `hashCode`, `Hash` (the
//! same `Hasher` calls as the former `Arc<[u16]>`) and all results are unchanged.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::exceptions::{throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION, STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION};
use super::lang;
use crate::jarc::JArc;

/// PORTING.md §32 D5: storage layout. The `Arc<[u8]>` holds the units followed by one coder byte:
/// LATIN1 `[b0 .. bn-1, LATIN1]` (`n + 1` bytes), UTF16 `[u0 .. un-1 (native endian), UTF16]`
/// (`2n + 1` bytes). The empty string is the empty slice (no coder byte, no allocation, as
/// `Arc::<[T]>::default()`). The units start at the `Arc` data, which is 8-aligned (the `Arc`
/// counters precede it), so UTF16 units are read in place as `&[u16]`.
const CODER_LATIN1: u8 = 0;
const CODER_UTF16: u8 = 1;

#[derive(Clone, PartialEq, Eq, Default)]
pub struct JStr(JArc<[u8]>);

/// PORTING.md §32 D5: a borrowed view of a string's UTF-16 code units in its stored form.
#[derive(Clone, Copy)]
pub enum JStrUnits<'a> {
	/// Every unit `<= 0xFF`, one byte each.
	Latin1(&'a [u8]),
	Utf16(&'a [u16]),
}

/// A code unit type of the two representations (`u8` LATIN1, `u16` UTF16).
trait Unit: Copy + Eq + Into<u16> + 'static {}
impl Unit for u8 {}
impl Unit for u16 {}

/// Calls `$body` with `$u` bound to the units slice of view `$v` (`&[u8]` or `&[u16]`).
macro_rules! with_units {
	($v:expr, $u:ident => $body:expr) => {
		match $v {
			JStrUnits::Latin1($u) => $body,
			JStrUnits::Utf16($u) => $body,
		}
	};
}

/// Unit-by-unit equality of two unit slices of any representation (same-type slices compare as
/// slices).
#[inline]
fn units_eq<A: Unit, B: Unit>(a: &[A], b: &[B]) -> bool {
	if a.len() != b.len() {
		return false;
	}
	if std::any::TypeId::of::<A>() == std::any::TypeId::of::<B>() {
		// SAFETY: `A` and `B` are the same type.
		let b: &[A] = unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<A>(), b.len()) };
		return a == b;
	}
	a.iter().zip(b).all(|(&x, &y)| x.into() == y.into())
}

/// `String.compareTo` on unit slices: first differing unit, else length.
#[inline]
fn units_cmp<A: Unit, B: Unit>(a: &[A], b: &[B]) -> Ordering {
	let n = a.len().min(b.len());
	let mut i = 0;
	while i + 8 <= n {
		if !units_eq(&a[i..i + 8], &b[i..i + 8]) {
			break;
		}
		i += 8;
	}
	while i < n {
		let (x, y): (u16, u16) = (a[i].into(), b[i].into());
		if x != y {
			return x.cmp(&y);
		}
		i += 1;
	}
	a.len().cmp(&b.len())
}

/// First index `>= start` where `n` occurs in `h` (`n` non-empty).
#[inline]
fn units_find<A: Unit, B: Unit>(h: &[A], n: &[B], start: usize) -> Option<usize> {
	if n.len() > h.len() {
		return None;
	}
	(start..=h.len() - n.len()).find(|&i| units_eq(&h[i..i + n.len()], n))
}

/// Last index where `n` occurs in `h`.
#[inline]
fn units_rfind<A: Unit, B: Unit>(h: &[A], n: &[B]) -> Option<usize> {
	if n.len() > h.len() {
		return None;
	}
	(0..=h.len() - n.len()).rev().find(|&i| units_eq(&h[i..i + n.len()], n))
}

impl<'a> JStrUnits<'a> {
	pub fn len(&self) -> usize {
		with_units!(*self, u => u.len())
	}

	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	pub fn is_latin1(&self) -> bool {
		matches!(self, JStrUnits::Latin1(_))
	}

	/// The unit at `i` (panics when out of range, like slice indexing).
	#[inline]
	pub fn at(&self, i: usize) -> u16 {
		match *self {
			JStrUnits::Latin1(b) => b[i] as u16,
			JStrUnits::Utf16(u) => u[i],
		}
	}

	/// The unit at `i`, `None` when out of range.
	#[inline]
	pub fn get(&self, i: usize) -> Option<u16> {
		match *self {
			JStrUnits::Latin1(b) => b.get(i).map(|&c| c as u16),
			JStrUnits::Utf16(u) => u.get(i).copied(),
		}
	}

	pub fn first(&self) -> Option<u16> {
		self.get(0)
	}

	pub fn last(&self) -> Option<u16> {
		self.len().checked_sub(1).map(|i| self.at(i))
	}

	pub fn iter(&self) -> JStrUnitsIter<'a> {
		match *self {
			JStrUnits::Latin1(b) => JStrUnitsIter::Latin1(b.iter()),
			JStrUnits::Utf16(u) => JStrUnitsIter::Utf16(u.iter()),
		}
	}

	/// The units `begin..end` (panics when out of range, like slice indexing).
	pub fn slice(&self, begin: usize, end: usize) -> JStrUnits<'a> {
		match *self {
			JStrUnits::Latin1(b) => JStrUnits::Latin1(&b[begin..end]),
			JStrUnits::Utf16(u) => JStrUnits::Utf16(&u[begin..end]),
		}
	}

	/// The units as one UTF-16 slice: borrowed for UTF16, widened copy for LATIN1.
	pub fn to_cow(&self) -> Cow<'a, [u16]> {
		match *self {
			JStrUnits::Latin1(b) => Cow::Owned(b.iter().map(|&c| c as u16).collect()),
			JStrUnits::Utf16(u) => Cow::Borrowed(u),
		}
	}

	pub fn to_vec(&self) -> Vec<u16> {
		self.iter().collect()
	}

	/// `new String(units)`: a string of these units (compressed to LATIN1 when it can be).
	pub fn to_jstr(&self) -> JStr {
		match *self {
			JStrUnits::Latin1(b) => JStr::new_latin1(b),
			JStrUnits::Utf16(u) => JStr::from_utf16(u),
		}
	}

	pub fn starts_with(&self, p: JStrUnits<'_>) -> bool {
		p.len() <= self.len() && p == self.slice(0, p.len())
	}

	pub fn ends_with(&self, p: JStrUnits<'_>) -> bool {
		p.len() <= self.len() && p == self.slice(self.len() - p.len(), self.len())
	}

	/// Whether unit `c` occurs.
	pub fn contains_unit(&self, c: u16) -> bool {
		self.position(c).is_some()
	}

	/// First index of unit `c`.
	pub fn position(&self, c: u16) -> Option<usize> {
		match *self {
			JStrUnits::Latin1(b) => {
				if c > 0xFF {
					None
				} else {
					b.iter().position(|&x| x == c as u8)
				}
			}
			JStrUnits::Utf16(u) => u.iter().position(|&x| x == c),
		}
	}

	/// Last index of unit `c`.
	pub fn rposition(&self, c: u16) -> Option<usize> {
		match *self {
			JStrUnits::Latin1(b) => {
				if c > 0xFF {
					None
				} else {
					b.iter().rposition(|&x| x == c as u8)
				}
			}
			JStrUnits::Utf16(u) => u.iter().rposition(|&x| x == c),
		}
	}
}

impl PartialEq for JStrUnits<'_> {
	fn eq(&self, other: &Self) -> bool {
		with_units!(*self, a => with_units!(*other, b => units_eq(a, b)))
	}
}

impl Eq for JStrUnits<'_> {}

impl PartialEq<[u16]> for JStrUnits<'_> {
	fn eq(&self, other: &[u16]) -> bool {
		with_units!(*self, a => units_eq(a, other))
	}
}

impl PartialEq<&[u16]> for JStrUnits<'_> {
	fn eq(&self, other: &&[u16]) -> bool {
		*self == **other
	}
}

impl<const N: usize> PartialEq<[u16; N]> for JStrUnits<'_> {
	fn eq(&self, other: &[u16; N]) -> bool {
		*self == other[..]
	}
}

impl fmt::Debug for JStrUnits<'_> {
	/// Same text as the `&[u16]` it stands for.
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_list().entries(self.iter()).finish()
	}
}

impl<'a> IntoIterator for JStrUnits<'a> {
	type Item = u16;
	type IntoIter = JStrUnitsIter<'a>;
	fn into_iter(self) -> JStrUnitsIter<'a> {
		self.iter()
	}
}

/// Iterator over the UTF-16 units of a [`JStrUnits`].
#[derive(Clone)]
pub enum JStrUnitsIter<'a> {
	Latin1(std::slice::Iter<'a, u8>),
	Utf16(std::slice::Iter<'a, u16>),
}

impl Iterator for JStrUnitsIter<'_> {
	type Item = u16;
	#[inline]
	fn next(&mut self) -> Option<u16> {
		match self {
			JStrUnitsIter::Latin1(it) => it.next().map(|&c| c as u16),
			JStrUnitsIter::Utf16(it) => it.next().copied(),
		}
	}
	#[inline]
	fn size_hint(&self) -> (usize, Option<usize>) {
		let n = self.len();
		(n, Some(n))
	}
}

impl DoubleEndedIterator for JStrUnitsIter<'_> {
	#[inline]
	fn next_back(&mut self) -> Option<u16> {
		match self {
			JStrUnitsIter::Latin1(it) => it.next_back().map(|&c| c as u16),
			JStrUnitsIter::Utf16(it) => it.next_back().copied(),
		}
	}
}

impl ExactSizeIterator for JStrUnitsIter<'_> {
	#[inline]
	fn len(&self) -> usize {
		match self {
			JStrUnitsIter::Latin1(it) => it.len(),
			JStrUnitsIter::Utf16(it) => it.len(),
		}
	}
}

impl JStr {
	pub fn new() -> JStr {
		JStr::default()
	}

	/// PORTING.md §32 D5: a LATIN1 string of the bytes `b` (each one unit `<= 0xFF`), one exact
	/// allocation.
	fn new_latin1(b: &[u8]) -> JStr {
		if b.is_empty() {
			return JStr::default();
		}
		// SAFETY: writes the `b.len()` bytes of `b` and the coder byte.
		JStr(unsafe {
			JArc::new_slice_with(b.len() + 1, |dst| {
				std::ptr::copy_nonoverlapping(b.as_ptr(), dst, b.len());
				dst.add(b.len()).write(CODER_LATIN1);
			})
		})
	}

	/// PORTING.md §32 D5: the string of the `n` units of `it` in one exact allocation; LATIN1 when
	/// every unit is `<= 0xFF` (one scan of a clone of `it`), else UTF16. Panics if `it` does not
	/// yield exactly `n` units.
	fn from_units_exact<I: Iterator<Item = u16> + Clone>(n: usize, it: I) -> JStr {
		if n == 0 {
			assert!(it.clone().next().is_none(), "JStr: more units than announced");
			return JStr::default();
		}
		if it.clone().all(|c| c <= 0xFF) {
			// SAFETY: writes units `0..n` (the asserts below; a panic leaks the unfinished block)
			// and the coder byte.
			JStr(unsafe {
				JArc::new_slice_with(n + 1, |dst| {
					let mut k = 0;
					for c in it {
						assert!(k < n, "JStr: more units than announced");
						dst.add(k).write(c as u8);
						k += 1;
					}
					assert_eq!(k, n, "JStr: fewer units than announced");
					dst.add(n).write(CODER_LATIN1);
				})
			})
		} else {
			// SAFETY: as above; unit `k < n` lies in bytes `2k..2k+2 <= 2n`, and `dst` is aligned
			// for `u16` (checked).
			JStr(unsafe {
				JArc::new_slice_with(2 * n + 1, |dst| {
					let p = dst.cast::<u16>();
					assert!(p.is_aligned(), "JStr: Arc data not 2-aligned");
					let mut k = 0;
					for c in it {
						assert!(k < n, "JStr: more units than announced");
						p.add(k).write(c);
						k += 1;
					}
					assert_eq!(k, n, "JStr: fewer units than announced");
					dst.add(2 * n).write(CODER_UTF16);
				})
			})
		}
	}

	pub fn from_utf16(units: &[u16]) -> JStr {
		JStr::from_units_exact(units.len(), units.iter().copied())
	}

	/// Builds the string of an already built UTF-16 buffer (not Java; PORTING.md 24g C7). Since
	/// PORTING.md §32 D5 the units are copied into the compact storage.
	pub fn from_arc(units: Arc<[u16]>) -> JStr {
		JStr::from_utf16(&units)
	}

	/// PORTING.md §32 D5: the UTF-16 units in their stored form (no copy).
	#[inline]
	pub fn units(&self) -> JStrUnits<'_> {
		let b: &[u8] = &self.0;
		match b.last() {
			None => JStrUnits::Latin1(&[]),
			Some(&CODER_LATIN1) => JStrUnits::Latin1(&b[..b.len() - 1]),
			Some(_) => {
				let n = (b.len() - 1) / 2;
				debug_assert!(b.as_ptr().cast::<u16>().is_aligned());
				// SAFETY: a UTF16 string stores `n` native-endian `u16` units in its first `2n`
				// bytes (written as `u16` by `from_units_exact`), starting at the 8-aligned `Arc`
				// data; the borrow lives as long as `self`.
				JStrUnits::Utf16(unsafe { std::slice::from_raw_parts(b.as_ptr().cast::<u16>(), n) })
			}
		}
	}

	/// Address of the shared storage, for tests that check whether two strings share one copy
	/// (PORTING.md §32 D1). Not an identity for program logic.
	#[doc(hidden)]
	pub fn storage_addr(&self) -> usize {
		self.0.as_ptr() as usize
	}

	/// PORTING.md §32 D5: whether the string is stored one byte per unit (every unit `<= 0xFF`).
	pub fn is_latin1(&self) -> bool {
		self.units().is_latin1()
	}

	/// The UTF-16 units: borrowed for a UTF16 string, a widened copy for a LATIN1 one (PORTING.md
	/// §32 D5; use [`JStr::units`] to read them without a copy).
	pub fn as_utf16(&self) -> Cow<'_, [u16]> {
		self.units().to_cow()
	}

	/// `String.length()`: number of UTF-16 code units.
	pub fn len_utf16(&self) -> usize {
		self.units().len()
	}

	pub fn is_empty(&self) -> bool {
		self.0.is_empty()
	}

	/// `String.charAt(i)`; throws StringIndexOutOfBoundsException like Java.
	pub fn char_at(&self, i: i32) -> u16 {
		let u = self.units();
		if i < 0 || i as usize >= u.len() {
			throw(JavaThrowable::new(
				&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Index {} out of bounds for length {}", i, u.len()),
			));
		}
		u.at(i as usize)
	}

	/// `String.codePointAt(i)`.
	pub fn code_point_at(&self, i: i32) -> i32 {
		let hi = self.char_at(i);
		let u = self.units();
		let next = i as usize + 1;
		if (0xD800..0xDC00).contains(&hi) && next < u.len() {
			let lo = u.at(next);
			if (0xDC00..0xE000).contains(&lo) {
				return (((hi as i32 - 0xD800) << 10) | (lo as i32 - 0xDC00)) + 0x10000;
			}
		}
		hi as i32
	}

	/// `String.compareTo`: lexicographic by UTF-16 code unit, then by length.
	pub fn java_cmp(&self, other: &JStr) -> Ordering {
		// PORTING.md 31 b) C5: same ordering as the element-by-element comparison (first
		// differing code unit, else length), with the common prefix skipped eight units at a time
		// and the same storage short-cut to Equal. PORTING.md §32 D5: LATIN1 with LATIN1 is the
		// byte-slice order (unsigned bytes = the units), mixed pairs compare unit by unit.
		if JArc::ptr_eq(&self.0, &other.0) {
			return Ordering::Equal;
		}
		match (self.units(), other.units()) {
			(JStrUnits::Latin1(a), JStrUnits::Latin1(b)) => a.cmp(b),
			(a, b) => with_units!(a, x => with_units!(b, y => units_cmp(x, y))),
		}
	}

	/// `String.hashCode()`.
	pub fn java_hash(&self) -> i32 {
		with_units!(self.units(), u => java_hash_units(u))
	}

	/// The string of units `begin..end` of `self` (bounds already checked).
	fn sub(&self, begin: usize, end: usize) -> JStr {
		self.units().slice(begin, end).to_jstr()
	}

	/// `String.substring(begin, end)`.
	pub fn substring(&self, begin: i32, end: i32) -> JStr {
		let len = self.len_utf16() as i32;
		if begin < 0 || end > len || begin > end {
			throw(JavaThrowable::new(
				&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				// JDK 25 `checkBoundsBeginEnd` → `Preconditions.checkFromToIndex` (SIOOBE formatter)
				format!("Range [{}, {}) out of bounds for length {}", begin, end, len),
			));
		}
		self.sub(begin as usize, end as usize)
	}

	/// `substring(begin, end).replace(old, new)` for one-unit `old`/`new` in one allocation (not a
	/// Java method; PORTING.md 24g C7). Same bounds check and result as the two calls.
	pub fn substring_replace_char(&self, begin: i32, end: i32, old: u16, new: u16) -> JStr {
		let len = self.len_utf16() as i32;
		if begin < 0 || end > len || begin > end {
			throw(JavaThrowable::new(
				&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				// JDK 25 `checkBoundsBeginEnd` → `Preconditions.checkFromToIndex` (SIOOBE formatter)
				format!("Range [{}, {}) out of bounds for length {}", begin, end, len),
			));
		}
		let it = self.units().slice(begin as usize, end as usize).iter();
		JStr::from_units_exact(it.len(), it.map(|c| if c == old { new } else { c }))
	}

	pub fn substring_from(&self, begin: i32) -> JStr {
		self.substring(begin, self.len_utf16() as i32)
	}

	/// `String.indexOf(String)`; -1 if absent.
	pub fn index_of(&self, s: &JStr) -> i32 {
		self.index_of_from(s, 0)
	}

	pub fn index_of_from(&self, s: &JStr, from: i32) -> i32 {
		let (h, n) = (self.units(), s.units());
		let start = from.max(0) as usize;
		if n.is_empty() {
			return start.min(h.len()) as i32;
		}
		with_units!(h, a => with_units!(n, b => units_find(a, b, start))).map_or(-1, |i| i as i32)
	}

	/// `String.indexOf(int ch)` for a BMP char.
	pub fn index_of_char(&self, c: u16) -> i32 {
		self.units().position(c).map_or(-1, |i| i as i32)
	}

	pub fn last_index_of_char(&self, c: u16) -> i32 {
		self.units().rposition(c).map_or(-1, |i| i as i32)
	}

	pub fn last_index_of(&self, s: &JStr) -> i32 {
		let (h, n) = (self.units(), s.units());
		with_units!(h, a => with_units!(n, b => units_rfind(a, b))).map_or(-1, |i| i as i32)
	}

	pub fn starts_with(&self, p: &JStr) -> bool {
		self.units().starts_with(p.units())
	}

	pub fn ends_with(&self, p: &JStr) -> bool {
		self.units().ends_with(p.units())
	}

	pub fn contains(&self, s: &JStr) -> bool {
		self.index_of(s) >= 0
	}

	pub fn concat(&self, other: &JStr) -> JStr {
		let (a, b) = (self.units(), other.units());
		if let (JStrUnits::Latin1(x), JStrUnits::Latin1(y)) = (a, b) {
			let mut v = Vec::with_capacity(x.len() + y.len());
			v.extend_from_slice(x);
			v.extend_from_slice(y);
			return JStr::new_latin1(&v);
		}
		JStr::from_units_exact(a.len() + b.len(), a.iter().chain(b.iter()))
	}

	/// `String.replace(CharSequence, CharSequence)`: all non-overlapping occurrences, left to right.
	pub fn replace(&self, target: &JStr, repl: &JStr) -> JStr {
		let (h, t, r) = (self.units(), target.units(), repl.units());
		if t.len() == 1 && r.len() == 1 {
			// One-unit target and replacement (`replace('/', '.')` and the like): one exact
			// allocation (PORTING.md 24g C7). Same result as the general loop below.
			let (tc, rc) = (t.at(0), r.at(0));
			let it = h.iter();
			return JStr::from_units_exact(it.len(), it.map(|c| if c == tc { rc } else { c }));
		}
		let mut out: Vec<u16> = Vec::new();
		if t.len() != 1 {
			out.reserve_exact(h.len());
		}
		if t.is_empty() {
			for c in h.iter() {
				out.extend(r.iter());
				out.push(c);
			}
			out.extend(r.iter());
			return JStr::from_utf16(&out);
		}
		if t.len() == 1 {
			let tc = t.at(0);
			for c in h.iter() {
				if c == tc {
					out.extend(r.iter());
				} else {
					out.push(c);
				}
			}
			return JStr::from_utf16(&out);
		}
		let mut i = 0;
		while i < h.len() {
			if h.len() - i >= t.len() && h.slice(i, i + t.len()) == t {
				out.extend(r.iter());
				i += t.len();
			} else {
				out.push(h.at(i));
				i += 1;
			}
		}
		JStr::from_utf16(&out)
	}

	/// For logs/debugging only: lone surrogates become U+FFFD. Never use for output or ordering.
	pub fn to_string_lossy(&self) -> String {
		match self.units() {
			JStrUnits::Latin1(b) => b.iter().map(|&c| c as char).collect(),
			JStrUnits::Utf16(u) => String::from_utf16_lossy(u),
		}
	}

	/// `String.trim()`: strips code units `<= U+0020` from both ends.
	pub fn trim(&self) -> JStr {
		let u = self.units();
		let mut st = 0;
		let mut len = u.len();
		while st < len && u.at(st) <= 0x20 {
			st += 1;
		}
		while st < len && u.at(len - 1) <= 0x20 {
			len -= 1;
		}
		if st == 0 && len == u.len() { self.clone() } else { self.sub(st, len) }
	}

	/// `String.toLowerCase()`. The port assumes a root-like default locale (no Turkish /
	/// Lithuanian / Azeri tailoring), so this is `toLowerCase(Locale.ROOT)`.
	pub fn to_lower_case(&self) -> JStr {
		self.to_lower_case_root()
	}

	/// `String.toLowerCase(Locale.ROOT)`: simple mapping per code point, except `İ` (U+0130) →
	/// `i̇` and the contextual final sigma (`Σ` → `ς`). Lone surrogates are kept.
	pub fn to_lower_case_root(&self) -> JStr {
		let u = &*self.as_utf16();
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
		JStr::from_utf16(&out)
	}

	/// `String.toUpperCase()`; root-like default locale assumed (see `to_lower_case`).
	pub fn to_upper_case(&self) -> JStr {
		self.to_upper_case_root()
	}

	/// `String.toUpperCase(Locale.ROOT)`: full case mapping (`ß` → `SS`). Lone surrogates are kept.
	pub fn to_upper_case_root(&self) -> JStr {
		let u = &*self.as_utf16();
		let mut out = Vec::with_capacity(u.len());
		let mut i = 0;
		while i < u.len() {
			let (cp, n) = lang::cp_at(u, i);
			lang::push_upper_full(cp, &mut out);
			i += n;
		}
		JStr::from_utf16(&out)
	}

	/// `String.equalsIgnoreCase(String)` (non-null argument): same length, and each pair of
	/// chars (code points for surrogate pairs in both) is equal, equal after
	/// `Character.toUpperCase`, or equal after `toLowerCase(toUpperCase(..))`.
	pub fn equals_ignore_case(&self, other: &JStr) -> bool {
		// PORTING.md §32 D5: read through the unit views; a surrogate pair can only be in a UTF16
		// string, where `cp_at` reads the slice.
		let (a, b) = (self.units(), other.units());
		if a.len() != b.len() {
			return false;
		}
		let cp = |v: JStrUnits<'_>, i: usize| -> i32 {
			match v {
				JStrUnits::Utf16(u) => lang::cp_at(u, i).0,
				JStrUnits::Latin1(l) => l[i] as i32,
			}
		};
		let mut i = 0;
		while i < a.len() {
			let (c1, c2) = (a.at(i) as i32, b.at(i) as i32);
			i += 1;
			if c1 == c2 {
				continue;
			}
			let (mut cp1, mut cp2) = (c1, c2);
			let is_hi = |c: i32| (0xD800..0xDC00).contains(&c);
			let is_lo = |c: u16| (0xDC00..0xE000).contains(&c);
			if is_hi(c1) && is_hi(c2) && i < a.len() && is_lo(a.at(i)) && is_lo(b.at(i)) {
				cp1 = cp(a, i - 1);
				cp2 = cp(b, i - 1);
				i += 1;
			} else if is_lo(c1 as u16) && is_lo(c2 as u16) && i >= 2 && is_hi(a.at(i - 2) as i32) && is_hi(b.at(i - 2) as i32) {
				// High surrogates matched as chars; compare the pairs as code points (JDK 16+).
				cp1 = cp(a, i - 2);
				cp2 = cp(b, i - 2);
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
		let r = regex.units();
		let is_meta = |c: u16| c < 0x80 && META.contains(&(c as u8));
		let needle: JStrUnits<'_> =
			if r.len() == 2 && r.at(0) == b'\\' as u16 && !(r.at(1) < 0x80 && (r.at(1) as u8).is_ascii_alphanumeric()) {
				r.slice(1, 2)
			} else if !r.is_empty() && !r.iter().any(is_meta) {
				r
			} else {
				panic!("JStr::split: unsupported regex {:?}", regex)
			};
		let u = self.units();
		let limited = limit > 0;
		let mut list: Vec<JStr> = Vec::new();
		let mut off = 0usize;
		let mut found_any = false;
		let mut pos = 0usize;
		while pos + needle.len() <= u.len() {
			if u.slice(pos, pos + needle.len()) != needle {
				pos += 1;
				continue;
			}
			found_any = true;
			if !limited || (list.len() as i32) < limit - 1 {
				list.push(self.sub(off, pos));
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
			list.push(self.sub(off, u.len()));
		}
		if limit == 0 {
			while list.last().is_some_and(|s| s.is_empty()) {
				list.pop();
			}
		}
		list
	}
}

/// `Hash` of the former `Arc<[u16]>` storage (`<[u16]>::hash`: length prefix, then the units'
/// bytes), so hashed collections behave exactly as before PORTING.md §32 D5. A LATIN1 string is
/// widened into a stack buffer (a heap one past 256 units) to make the same calls.
impl Hash for JStr {
	fn hash<H: Hasher>(&self, state: &mut H) {
		match self.units() {
			JStrUnits::Utf16(u) => u.hash(state),
			JStrUnits::Latin1(b) => {
				const N: usize = 256;
				if b.len() <= N {
					let mut buf = [0u16; N];
					for (d, &s) in buf.iter_mut().zip(b) {
						*d = s as u16;
					}
					buf[..b.len()].hash(state);
				} else {
					let v: Vec<u16> = b.iter().map(|&c| c as u16).collect();
					v[..].hash(state);
				}
			}
		}
	}
}

/// PORTING.md §32 D5: the builder's buffer, LATIN1 until a unit `> 0xFF` is appended, then UTF16
/// (Java's `AbstractStringBuilder` coder and `inflate`).
#[derive(Clone)]
enum BuilderBuf {
	Latin1(Vec<u8>),
	Utf16(Vec<u16>),
}

/// `StringBuilder`: UTF-16 units, so lone surrogates from DEX strings survive into output.
/// PORTING.md §32 D5: stored compact like [`JStr`].
#[derive(Clone)]
pub struct JStrBuilder(BuilderBuf);

impl Default for JStrBuilder {
	fn default() -> Self {
		JStrBuilder(BuilderBuf::Latin1(Vec::new()))
	}
}

/// Same text as the former `JStrBuilder(Vec<u16>)` derive.
impl fmt::Debug for JStrBuilder {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_tuple("JStrBuilder").field(&self.units()).finish()
	}
}

impl JStrBuilder {
	pub fn new() -> Self {
		Self::default()
	}

	/// Switches a LATIN1 buffer to UTF16 with room for `extra` more units (Java `inflate`).
	#[cold]
	fn inflate(&mut self, extra: usize) -> &mut Vec<u16> {
		if let BuilderBuf::Latin1(b) = &self.0 {
			let mut v: Vec<u16> = Vec::with_capacity(b.capacity().max(b.len() + extra));
			v.extend(b.iter().map(|&c| c as u16));
			self.0 = BuilderBuf::Utf16(v);
		}
		match &mut self.0 {
			BuilderBuf::Utf16(v) => v,
			BuilderBuf::Latin1(_) => unreachable!(),
		}
	}

	/// Appends the units of `u`.
	fn append_units(&mut self, u: JStrUnits<'_>) {
		if let (BuilderBuf::Latin1(_), JStrUnits::Utf16(w)) = (&self.0, u) {
			self.inflate(w.len()).extend_from_slice(w);
			return;
		}
		match (&mut self.0, u) {
			(BuilderBuf::Latin1(v), JStrUnits::Latin1(b)) => v.extend_from_slice(b),
			(BuilderBuf::Utf16(v), JStrUnits::Latin1(b)) => v.extend(b.iter().map(|&c| c as u16)),
			(BuilderBuf::Utf16(v), JStrUnits::Utf16(w)) => v.extend_from_slice(w),
			(BuilderBuf::Latin1(_), JStrUnits::Utf16(_)) => unreachable!(),
		}
	}

	#[inline]
	fn push_unit(&mut self, c: u16) {
		match &mut self.0 {
			BuilderBuf::Latin1(v) if c <= 0xFF => return v.push(c as u8),
			BuilderBuf::Utf16(v) => return v.push(c),
			BuilderBuf::Latin1(_) => {}
		}
		self.inflate(1).push(c);
	}

	pub fn append(&mut self, s: &JStr) -> &mut Self {
		self.append_units(s.units());
		self
	}

	/// Append ASCII/BMP literal text or Rust-formatted numbers.
	pub fn append_str(&mut self, s: &str) -> &mut Self {
		if s.is_ascii() {
			self.append_units(JStrUnits::Latin1(s.as_bytes()));
		} else {
			for c in s.encode_utf16() {
				self.push_unit(c);
			}
		}
		self
	}

	pub fn append_char(&mut self, c: u16) -> &mut Self {
		self.push_unit(c);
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
			self.push_unit(code_point as u16);
		} else if (code_point as u32) < 0x11_0000 {
			// Character.isValidCodePoint -> Character.toSurrogates
			let cp = code_point as u32;
			// highSurrogate: (cp >>> 10) + (MIN_HIGH_SURROGATE - (MIN_SUPPLEMENTARY_CODE_POINT >>> 10))
			self.push_unit(((cp >> 10) + (0xD800 - (0x10000 >> 10))) as u16);
			// lowSurrogate: (cp & 0x3ff) + MIN_LOW_SURROGATE
			self.push_unit(((cp & 0x3FF) + 0xDC00) as u16);
		} else {
			throw(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				format!("Not a valid Unicode code point: 0x{:X}", code_point),
			));
		}
		self
	}

	pub fn len_utf16(&self) -> usize {
		match &self.0 {
			BuilderBuf::Latin1(v) => v.len(),
			BuilderBuf::Utf16(v) => v.len(),
		}
	}

	pub fn set_length(&mut self, len: usize) {
		match &mut self.0 {
			BuilderBuf::Latin1(v) => v.resize(len, 0),
			BuilderBuf::Utf16(v) => v.resize(len, 0),
		}
	}

	pub fn build(&self) -> JStr {
		self.units().to_jstr()
	}

	/// PORTING.md §32 D5: the builder's units in their stored form, borrowed.
	pub fn units(&self) -> JStrUnits<'_> {
		match &self.0 {
			BuilderBuf::Latin1(v) => JStrUnits::Latin1(v),
			BuilderBuf::Utf16(v) => JStrUnits::Utf16(v),
		}
	}

	/// PORTING.md 31 a M2: the builder's UTF-16 units (Java code reads the builder through
	/// `toString()` / `substring`). PORTING.md §32 D5: a widened copy while the buffer is LATIN1;
	/// [`JStrBuilder::units`] borrows them without a copy.
	pub fn as_utf16(&self) -> Cow<'_, [u16]> {
		self.units().to_cow()
	}

	/// PORTING.md 31 a M2: `StringBuilder.append(CharSequence)` with another builder
	/// (Java `buf.append(code.buf)`): appends its units without building a `String` first.
	pub fn append_builder(&mut self, other: &JStrBuilder) -> &mut Self {
		self.append_units(other.units());
		self
	}
}

/// A `StringBuilder` for very large texts (not a Java type): the text is kept in pieces, so that it
/// never moves when it grows, one unit `> 0xFF` widens only its own piece, and
/// [`ChunkedBuilder::finish`] frees each piece once it is copied into the final string.
///
/// A surrogate pair is never split between two pieces, so pieces can be encoded one by one.
#[derive(Clone, Default)]
pub struct ChunkedBuilder {
	/// The pieces before `last`.
	full: Vec<JStrBuilder>,
	/// Units in `full`.
	full_len: usize,
	last: JStrBuilder,
}

impl ChunkedBuilder {
	/// Room of a piece. Small, because one wide unit doubles the size of its piece.
	const CHUNK_UNITS: usize = 1 << 14;
	/// A piece of at least this many units is not appended to any more: a usual append still fits
	/// in the room left, so pieces do not grow past `CHUNK_UNITS`.
	const FULL_UNITS: usize = Self::CHUNK_UNITS - 512;

	pub fn new() -> Self {
		Self::default()
	}

	#[inline]
	fn close_full_piece(&mut self) {
		if self.last.len_utf16() >= Self::FULL_UNITS && !self.ends_in_high_surrogate() {
			self.close_piece();
		}
	}

	fn ends_in_high_surrogate(&self) -> bool {
		self.last.units().last().is_some_and(|c| (0xD800..0xDC00).contains(&c))
	}

	#[cold]
	fn close_piece(&mut self) {
		if self.last.len_utf16() != 0 {
			self.full_len += self.last.len_utf16();
			let next = JStrBuilder(BuilderBuf::Latin1(Vec::with_capacity(Self::CHUNK_UNITS)));
			self.full.push(std::mem::replace(&mut self.last, next));
		}
	}

	pub fn append(&mut self, s: &JStr) -> &mut Self {
		self.last.append(s);
		self.close_full_piece();
		self
	}

	pub fn append_char(&mut self, c: u16) -> &mut Self {
		self.last.append_char(c);
		self.close_full_piece();
		self
	}

	/// Appends a copy of `other`'s text.
	pub fn append_builder(&mut self, other: &ChunkedBuilder) -> &mut Self {
		for piece in other.pieces() {
			self.last.append_builder(piece);
			self.close_full_piece();
		}
		self
	}

	/// Appends `other`'s text, taking over its pieces when it is large.
	pub fn append_owned(&mut self, mut other: ChunkedBuilder) -> &mut Self {
		if other.full.is_empty() || self.ends_in_high_surrogate() {
			return self.append_builder(&other);
		}
		self.full_len += self.last.len_utf16() + other.full_len;
		self.full.push(std::mem::replace(&mut self.last, other.last));
		self.full.append(&mut other.full);
		self
	}

	pub fn len_utf16(&self) -> usize {
		self.full_len + self.last.len_utf16()
	}

	fn pieces(&self) -> impl Iterator<Item = &JStrBuilder> + Clone {
		self.full.iter().chain(std::iter::once(&self.last))
	}

	/// The pieces of the text, in order.
	pub fn units(&self) -> Vec<JStrUnits<'_>> {
		self.pieces().map(JStrBuilder::units).collect()
	}

	/// Whether the text is in more than one piece.
	pub fn is_chunked(&self) -> bool {
		!self.full.is_empty()
	}

	/// Removes the first `n` units (Java `delete(0, n)`).
	pub fn delete_front(&mut self, mut n: usize) {
		assert!(n <= self.len_utf16(), "ChunkedBuilder: deleting more units than there are");
		for piece in self.full.iter_mut() {
			if n == 0 {
				return;
			}
			let k = n.min(piece.len_utf16());
			piece.delete_front(k);
			self.full_len -= k;
			n -= k;
		}
		self.last.delete_front(n);
	}

	pub fn starts_with(&self, p: &JStr) -> bool {
		let n = p.len_utf16();
		n <= self.len_utf16() && self.pieces().flat_map(|b| b.units().iter()).take(n).eq(p.units().iter())
	}

	/// The text, leaving the builder as it is.
	pub fn build(&self) -> JStr {
		if self.full.is_empty() {
			return self.last.build();
		}
		self.join(0, self.pieces())
	}

	/// The text from unit `skip` on.
	pub fn finish(mut self, skip: usize) -> JStr {
		if self.full.is_empty() {
			let u = self.last.units();
			return u.slice(skip, u.len()).to_jstr();
		}
		let full = std::mem::take(&mut self.full);
		let last = std::mem::take(&mut self.last);
		let latin1 = full.iter().chain([&last]).all(JStrBuilder::fits_latin1);
		let n = self.full_len + last.len_utf16();
		JStr::join_pieces(n, latin1, skip, full.into_iter().chain([last]))
	}

	fn join<'a>(&'a self, skip: usize, pieces: impl Iterator<Item = &'a JStrBuilder> + Clone) -> JStr {
		let latin1 = pieces.clone().all(JStrBuilder::fits_latin1);
		JStr::join_pieces(self.len_utf16(), latin1, skip, pieces)
	}
}

impl JStrBuilder {
	fn delete_front(&mut self, n: usize) {
		match &mut self.0 {
			BuilderBuf::Latin1(v) => drop(v.drain(..n)),
			BuilderBuf::Utf16(v) => drop(v.drain(..n)),
		}
	}

	fn fits_latin1(&self) -> bool {
		match &self.0 {
			BuilderBuf::Latin1(_) => true,
			BuilderBuf::Utf16(v) => v.iter().all(|&c| c <= 0xFF),
		}
	}
}

impl JStr {
	/// The string of the units of `pieces` (`n` in total, every one `<= 0xFF` iff `latin1`) without
	/// the first `skip`. Each piece is dropped before the next one is read.
	fn join_pieces<P: std::borrow::Borrow<JStrBuilder>>(
		n: usize,
		latin1: bool,
		mut skip: usize,
		pieces: impl Iterator<Item = P>,
	) -> JStr {
		assert!(skip <= n, "JStr: skipping more units than there are");
		let n = n - skip;
		if n == 0 {
			return JStr::default();
		}
		let width = if latin1 { 1 } else { 2 };
		// SAFETY: writes units `0..n` of `width` bytes (the asserts; a panic leaks the unfinished
		// block) and the coder byte; `dst` is aligned for `u16` (checked).
		JStr(unsafe {
			JArc::new_slice_with(width * n + 1, |dst| {
				assert!(dst.cast::<u16>().is_aligned(), "JStr: Arc data not 2-aligned");
				let mut k = 0;
				for piece in pieces {
					let u = piece.borrow().units();
					let s = skip.min(u.len());
					skip -= s;
					let u = u.slice(s, u.len());
					assert!(u.len() <= n - k, "JStr: more units than announced");
					let to = dst.add(width * k);
					match (u, latin1) {
						(JStrUnits::Latin1(b), true) => std::ptr::copy_nonoverlapping(b.as_ptr(), to, b.len()),
						(JStrUnits::Utf16(w), false) => {
							std::ptr::copy_nonoverlapping(w.as_ptr(), to.cast::<u16>(), w.len())
						}
						(JStrUnits::Latin1(b), false) => {
							for (i, &c) in b.iter().enumerate() {
								to.cast::<u16>().add(i).write(c as u16);
							}
						}
						(JStrUnits::Utf16(w), true) => {
							for (i, &c) in w.iter().enumerate() {
								to.add(i).write(c as u8);
							}
						}
					}
					k += u.len();
				}
				assert_eq!(k, n, "JStr: fewer units than announced");
				dst.add(width * n).write(if latin1 { CODER_LATIN1 } else { CODER_UTF16 });
			})
		})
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
	let u = s.units();
	let mut start = 0;
	let mut end = u.len();
	while start < end && kt_is_whitespace(u.at(start)) {
		start += 1;
	}
	while end > start && kt_is_whitespace(u.at(end - 1)) {
		end -= 1;
	}
	if start == 0 && end == u.len() { s.clone() } else { s.sub(start, end) }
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
/// PORTING.md §32 D5: generic over the unit type (a LATIN1 byte is the unit's value).
#[inline]
fn java_hash_units<T: Copy + Into<u16>>(units: &[T]) -> i32 {
	const P2: i32 = 31 * 31;
	const P3: i32 = 31 * 31 * 31;
	const P4: i32 = 31 * 31 * 31 * 31;
	let v = |c: T| -> i32 { Into::<u16>::into(c) as i32 };
	let mut h: i32 = 0;
	let mut chunks = units.chunks_exact(4);
	for c in &mut chunks {
		h = h
			.wrapping_mul(P4)
			.wrapping_add(v(c[0]).wrapping_mul(P3))
			.wrapping_add(v(c[1]).wrapping_mul(P2))
			.wrapping_add(v(c[2]).wrapping_mul(31))
			.wrapping_add(v(c[3]));
	}
	for &c in chunks.remainder() {
		h = h.wrapping_mul(31).wrapping_add(v(c));
	}
	h
}

impl From<&str> for JStr {
	fn from(s: &str) -> JStr {
		if s.is_ascii() {
			// PORTING.md §32 D5: ASCII text is its own LATIN1 bytes.
			return JStr::new_latin1(s.as_bytes());
		}
		let it = s.encode_utf16();
		JStr::from_units_exact(it.clone().count(), it)
	}
}

impl From<String> for JStr {
	fn from(s: String) -> JStr {
		JStr::from(s.as_str())
	}
}

impl PartialEq<str> for JStr {
	fn eq(&self, other: &str) -> bool {
		self.units().iter().eq(other.encode_utf16())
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
		match self.units() {
			JStrUnits::Latin1(b) => {
				if b.is_ascii() {
					return f.write_str(std::str::from_utf8(b).expect("ASCII is UTF-8"));
				}
				for &c in b {
					fmt::Write::write_char(f, c as char)?;
				}
			}
			JStrUnits::Utf16(u) => {
				for c in char::decode_utf16(u.iter().copied()) {
					fmt::Write::write_char(f, c.unwrap_or('\u{FFFD}'))?;
				}
			}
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

	/// `ChunkedBuilder` gives the strings a plain `JStrBuilder` gives, whatever piece a wide unit or
	/// the skipped prefix is in.
	#[test]
	fn chunked_builder_same_as_builder() {
		const N: usize = ChunkedBuilder::CHUNK_UNITS;
		let plain = |parts: &[&JStr]| {
			let mut b = JStrBuilder::new();
			for p in parts {
				b.append(p);
			}
			b.build()
		};
		let long = JStr::from("0123456789abcde\n".repeat(N / 16).as_str());
		let head = JStr::from("\npackage p;");
		let wide = JStr::from("\u{4e2d}\u{1F600}");
		let one = JStr::from("\n");
		for parts in [
			vec![],
			vec![&head],
			vec![&long],
			vec![&one, &long, &long, &head],
			vec![&long, &wide, &long, &head],
			vec![&head, &long, &long, &wide],
		] {
			let expect = plain(&parts);
			let mut b = ChunkedBuilder::new();
			for p in &parts {
				b.append(p);
			}
			assert_eq!(b.len_utf16(), expect.len_utf16());
			assert!(b.build() == expect);
			assert_eq!(b.build().units().is_latin1(), expect.units().is_latin1());
			assert_eq!(b.starts_with(&head), expect.starts_with(&head));
			assert_eq!(b.starts_with(&one), expect.starts_with(&one));

			let mut outer = ChunkedBuilder::new();
			outer.append_char(b'\n' as u16);
			let mut copied = outer.clone();
			copied.append_builder(&b);
			outer.append_owned(b);
			let expect = one.concat(&expect);
			assert!(copied.build() == expect);
			assert!(outer.build() == expect);
			for skip in [0, 1, 2] {
				if skip <= expect.len_utf16() {
					let mut cut = outer.clone();
					cut.delete_front(skip);
					assert_eq!(cut.len_utf16(), expect.len_utf16() - skip);
					assert!(cut.build() == expect.substring_from(skip as i32));
					let got = outer.clone().finish(skip);
					assert!(got == expect.substring_from(skip as i32));
					assert_eq!(got.units().is_latin1(), expect.units().is_latin1());
				}
			}
			outer.append(&head);
			assert!(outer.finish(0) == expect.concat(&head));
		}
	}

	#[test]
	fn chunked_builder_keeps_surrogate_pairs_together() {
		let pair = JStr::from("\u{1F600}");
		let (hi, lo) = (pair.char_at(0), pair.char_at(1));
		for before in 0..3 {
			let mut b = ChunkedBuilder::new();
			for _ in 0..ChunkedBuilder::FULL_UNITS - before {
				b.append_char(b'x' as u16);
			}
			b.append_char(hi);
			let mut tail = ChunkedBuilder::new();
			tail.append_char(lo);
			for _ in 0..2 * ChunkedBuilder::CHUNK_UNITS {
				tail.append_char(b'y' as u16);
			}
			assert!(tail.is_chunked());
			b.append_owned(tail);
			assert!(b.is_chunked());
			for u in b.units() {
				assert_ne!(u.last(), Some(hi));
				assert_ne!(u.first(), Some(lo));
			}
		}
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
			assert_eq!(&*JStr::from(s).as_utf16(), &expect[..]);
			assert_eq!(&*JStr::from(s.to_string()).as_utf16(), &expect[..]);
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
		assert_eq!(&*lone.to_lower_case().as_utf16(), &[0x61, 0xD800, 0x62]);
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

#[cfg(test)]
#[path = "jstr_ref_utf16.rs"]
mod jstr_ref_utf16;

/// PORTING.md §32 D5: the compact `JStr` / `JStrBuilder` against the former one-buffer UTF-16
/// implementation (`jstr_ref_utf16`, kept verbatim): every operation on random LATIN1 and
/// non-LATIN1 strings gives the same result, and `Hash` makes the same `Hasher` calls.
#[cfg(test)]
mod d5_tests {
	use super::jstr_ref_utf16 as old;
	use super::*;
	use crate::java::exceptions::java_try;
	use std::hash::BuildHasher;

	struct Rng(u64);
	impl Rng {
		fn next(&mut self) -> u64 {
			self.0 ^= self.0 << 13;
			self.0 ^= self.0 >> 7;
			self.0 ^= self.0 << 17;
			self.0
		}
		fn below(&mut self, n: usize) -> usize {
			(self.next() % n as u64) as usize
		}
	}

	/// Units drawn from a small alphabet (so searches hit), LATIN1-only or not.
	fn units(r: &mut Rng, max_len: usize, latin1: bool) -> Vec<u16> {
		const L1: [u16; 14] = [0x00, 0x09, 0x20, 0x2e, 0x2f, 0x41, 0x61, 0x62, 0x7f, 0x80, 0xb5, 0xdf, 0xe9, 0xff];
		const WIDE: [u16; 10] = [0x100, 0x130, 0x3a3, 0x3c3, 0x2028, 0xd800, 0xd801, 0xdc00, 0xdc28, 0xffff];
		let n = r.below(max_len + 1);
		(0..n)
			.map(|_| if !latin1 && r.below(4) == 0 { WIDE[r.below(WIDE.len())] } else { L1[r.below(L1.len())] })
			.collect()
	}

	fn hash_of<T: Hash + ?Sized, B: BuildHasher>(b: &B, x: &T) -> u64 {
		b.hash_one(x)
	}

	fn same(n: &JStr, o: &old::JStr) {
		assert_eq!(&*n.as_utf16(), o.as_utf16());
		assert_eq!(n.units(), o.as_utf16());
		assert_eq!(n.is_latin1(), o.as_utf16().iter().all(|&c| c <= 0xFF), "canonical coder");
		assert_eq!(n.is_empty(), o.is_empty());
		assert_eq!(n.len_utf16(), o.len_utf16());
	}

	/// The result of `f`, or the thrown exception's message.
	fn caught<T>(f: impl FnOnce() -> T) -> Result<T, String> {
		let mut out = None;
		java_try(|| {
			out = Some(f());
			Ok(())
		})
		.map_err(|e| e.get_message().map(|m| m.to_string()).unwrap_or_default())?;
		Ok(out.unwrap())
	}

	#[test]
	fn d5_layout() {
		assert_eq!(std::mem::size_of::<JStr>(), 16);
		assert_eq!(std::mem::size_of::<Option<JStr>>(), 16);
		assert_eq!(JStr::from("abc").0.len(), 4, "LATIN1: one byte per unit + coder");
		assert_eq!(JStr::from("\u{e9}t\u{e9}").0.len(), 4);
		assert_eq!(JStr::from("a\u{4e2d}").0.len(), 5, "UTF16: two bytes per unit + coder");
		assert_eq!(JStr::new().0.len(), 0);
		assert_eq!(JStr::from("").0.len(), 0);
		assert_eq!(JStr::from_utf16(&[]).0.len(), 0);
		for n in 0..300 {
			let v: Vec<u16> = (0..n).map(|i| 0x100 + i as u16).collect();
			let s = JStr::from_utf16(&v);
			assert_eq!(s.units(), &v[..]);
			assert!(s.0.as_ptr().cast::<u16>().is_aligned());
		}
	}

	#[test]
	fn d5_every_operation_matches_utf16_reference() {
		let mut r = Rng(0x5DEE_CE66_D1CE_4E5B);
		let fx = crate::java::util::FxBuildHasher::default();
		let sip = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default();
		for round in 0..6000 {
			let la = round % 3 != 0;
			let lb = round % 5 != 0;
			let ua = units(&mut r, if round % 7 == 0 { 300 } else { 24 }, la);
			let ub = if r.below(4) == 0 && !ua.is_empty() {
				let b = r.below(ua.len());
				let e = b + r.below(ua.len() - b + 1).min(3);
				ua[b..e].to_vec()
			} else {
				units(&mut r, 4, lb)
			};
			let (na, nb) = (JStr::from_utf16(&ua), JStr::from_utf16(&ub));
			let (oa, ob) = (old::JStr::from_utf16(&ua), old::JStr::from_utf16(&ub));
			same(&na, &oa);
			same(&nb, &ob);
			assert_eq!(JStr::from_arc(Arc::from(&ua[..])), na);
			// equality, ordering, hashes
			assert_eq!(na == nb, oa == ob);
			assert_eq!(na == na.clone(), true);
			assert_eq!(na.java_cmp(&nb), oa.java_cmp(&ob));
			assert_eq!(nb.java_cmp(&na), ob.java_cmp(&oa));
			assert_eq!(na.java_cmp(&JStr::from_utf16(&ua)), Ordering::Equal);
			assert_eq!(na.java_hash(), oa.java_hash());
			assert_eq!(hash_of(&fx, &na), hash_of(&fx, &oa));
			assert_eq!(hash_of(&sip, &na), hash_of(&sip, &oa));
			assert_eq!(hash_of(&fx, &[na.clone(), nb.clone()][..]), hash_of(&fx, &[oa.clone(), ob.clone()][..]));
			// chars
			let len = ua.len() as i32;
			for i in [-1, 0, 1, len / 2, len - 1, len] {
				assert_eq!(caught(|| na.char_at(i)), caught(|| oa.char_at(i)));
				assert_eq!(caught(|| na.code_point_at(i)), caught(|| oa.code_point_at(i)));
			}
			// substrings
			for _ in 0..4 {
				let b = r.below(ua.len() + 3) as i32 - 1;
				let e = r.below(ua.len() + 3) as i32 - 1;
				let (x, y) = (caught(|| na.substring(b, e)), caught(|| oa.substring(b, e)));
				assert_eq!(x.is_ok(), y.is_ok());
				match (x, y) {
					(Ok(x), Ok(y)) => same(&x, &y),
					(x, y) => assert_eq!(x.unwrap_err(), y.unwrap_err()),
				}
				let (oc, nc) = (ua.first().copied().unwrap_or(0x61), *ub.first().unwrap_or(&0x100));
				let (x, y) = (caught(|| na.substring_replace_char(b, e, oc, nc)), caught(|| oa.substring_replace_char(b, e, oc, nc)));
				match (x, y) {
					(Ok(x), Ok(y)) => same(&x, &y),
					(x, y) => assert_eq!(x.unwrap_err(), y.unwrap_err()),
				}
				let (x, y) = (caught(|| na.substring_from(b)), caught(|| oa.substring_from(b)));
				match (x, y) {
					(Ok(x), Ok(y)) => same(&x, &y),
					(x, y) => assert_eq!(x.unwrap_err(), y.unwrap_err()),
				}
				assert_eq!(na.index_of_from(&nb, b), oa.index_of_from(&ob, b));
			}
			// searches
			assert_eq!(na.index_of(&nb), oa.index_of(&ob));
			assert_eq!(na.last_index_of(&nb), oa.last_index_of(&ob));
			assert_eq!(na.starts_with(&nb), oa.starts_with(&ob));
			assert_eq!(na.ends_with(&nb), oa.ends_with(&ob));
			assert_eq!(na.contains(&nb), oa.contains(&ob));
			for c in [0x00, 0x2e, 0x61, 0xe9, 0xff, 0x100, 0xd800, 0xffff] {
				assert_eq!(na.index_of_char(c), oa.index_of_char(c));
				assert_eq!(na.last_index_of_char(c), oa.last_index_of_char(c));
				same(&kt_substring_before_char(&na, c), &old::kt_substring_before_char(&oa, c));
				same(&kt_substring_after_char(&na, c), &old::kt_substring_after_char(&oa, c));
				same(&kt_substring_before_last_char(&na, c), &old::kt_substring_before_last_char(&oa, c));
			}
			same(&kt_substring_after_string(&na, &nb), &old::kt_substring_after_string(&oa, &ob));
			// building
			same(&na.concat(&nb), &oa.concat(&ob));
			same(&nb.concat(&na), &ob.concat(&oa));
			let lc = r.below(2) == 0;
			let uc = units(&mut r, 3, lc);
			let (nc, oc) = (JStr::from_utf16(&uc), old::JStr::from_utf16(&uc));
			same(&na.replace(&nb, &nc), &oa.replace(&ob, &oc));
			let one = JStr::from_utf16(&ua[..ua.len().min(1)]);
			let one_old = old::JStr::from_utf16(&ua[..ua.len().min(1)]);
			same(&na.replace(&one, &nc), &oa.replace(&one_old, &oc));
			let rc = &uc[..uc.len().min(1)];
			same(&na.replace(&one, &JStr::from_utf16(rc)), &oa.replace(&one_old, &old::JStr::from_utf16(rc)));
			// text, case, trim, split
			assert_eq!(na.to_string_lossy(), oa.to_string_lossy());
			assert_eq!(na.to_string(), oa.to_string());
			assert_eq!(format!("{:?}|{:>9}", na, na), format!("{:?}|{:>9}", oa, oa));
			let st = String::from_utf16_lossy(&ua);
			assert_eq!(na == *st.as_str(), oa == *st.as_str());
			same(&JStr::from(st.as_str()), &old::JStr::from(st.as_str()));
			same(&na.trim(), &oa.trim());
			same(&kt_trim(&na), &old::kt_trim(&oa));
			same(&na.to_lower_case(), &oa.to_lower_case());
			same(&na.to_upper_case(), &oa.to_upper_case());
			assert_eq!(na.equals_ignore_case(&nb), oa.equals_ignore_case(&ob));
			let ia = na.to_upper_case();
			if ia.len_utf16() == na.len_utf16() {
				assert_eq!(na.equals_ignore_case(&ia), oa.equals_ignore_case(&oa.to_upper_case()));
			}
			for (re, limit) in [("ab", 0), ("\\.", 0), ("a", -1), ("/", 2), ("\u{e9}", 0), ("\u{100}", 1), (" \t", 0)] {
				let x = na.split_limit(&re.into(), limit);
				let y = oa.split_limit(&re.into(), limit);
				assert_eq!(x.len(), y.len());
				for (x, y) in x.iter().zip(&y) {
					same(x, y);
				}
			}
		}
	}

	#[test]
	fn d5_builder_matches_utf16_reference() {
		let mut r = Rng(0x0123_4567_89AB_CDEF);
		for round in 0..3000 {
			let mut nb = JStrBuilder::new();
			let mut ob = old::JStrBuilder::new();
			let latin1 = round % 2 == 0;
			for _ in 0..r.below(20) {
				match r.below(8) {
					0 | 1 => {
						let l = latin1 || r.below(3) != 0;
						let u = units(&mut r, 6, l);
						nb.append(&JStr::from_utf16(&u));
						ob.append(&old::JStr::from_utf16(&u));
					}
					2 => {
						let s = ["ab", "x\u{e9}", "\u{4e2d}", "", "null", "\u{1F600}"][r.below(6)];
						nb.append_str(s);
						ob.append_str(s);
					}
					3 => {
						let c = [0x41u16, 0xff, 0x100, 0xd800][r.below(if latin1 { 2 } else { 4 })];
						nb.append_char(c);
						ob.append_char(c);
					}
					4 => {
						let cp = [0x41, 0xe9, 0x4e2d, 0x1F600, 0x110000, -1][r.below(6)];
						assert_eq!(caught(|| { nb.append_code_point(cp); }), caught(|| { ob.append_code_point(cp); }));
					}
					5 => {
						let n = r.below(nb.len_utf16() + 3);
						nb.set_length(n);
						ob.set_length(n);
					}
					6 => {
						let s = if r.below(2) == 0 { Some(JStr::from("q\u{e9}")) } else { None };
						nb.append_nullable(s.as_ref());
						ob.append_nullable(s.as_ref().map(|_| old::JStr::from("q\u{e9}")).as_ref());
					}
					_ => {
						let mut other = JStrBuilder::new();
						let mut other_old = old::JStrBuilder::new();
						let u = units(&mut r, 5, latin1);
						other.append(&JStr::from_utf16(&u));
						other_old.append(&old::JStr::from_utf16(&u));
						nb.append_builder(&other);
						ob.append_builder(&other_old);
					}
				}
				assert_eq!(nb.len_utf16(), ob.len_utf16());
				assert_eq!(&*nb.as_utf16(), ob.as_utf16());
				assert_eq!(nb.units(), ob.as_utf16());
				assert_eq!(format!("{:?}", nb), format!("{:?}", ob));
				same(&nb.build(), &ob.build());
				same(&nb.clone().build(), &ob.build());
			}
		}
	}
}
