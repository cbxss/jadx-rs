//! Test-only reference (PORTING.md §32 D6): `BitSet` as it was before the inline one-word
//! storage, kept verbatim from `util.rs` to compare every operation against.
#![allow(dead_code)]

use std::ptr::NonNull;

use crate::java::hash::JavaHash;

/// `java.util.BitSet`, ported from the JDK implementation (`long[] words`, `wordsInUse`,
/// `sizeIsSticky`), so `size()`, `length()`, `hashCode()`, `equals()` and `toString()` match Java.
///
/// Also carries the `jadx.core.utils.EmptyBitSet` subclass as a kind flag (PORTING.md resolved
/// question 5): `new_empty_kind()` builds it, `clone()` keeps it, the overridden mutators
/// (`set*`, `and`, `or`, `xor`, `and_not`) throw `UnsupportedOperationException`, the overridden
/// queries return their constant values, and `equals`/`hashCode`/`toString` ignore the flag (as
/// Java's `BitSet` versions do). Non-overridden methods (`clear*`, `flip*`) behave as in `BitSet`.
///
/// Layout (not Java, PORTING.md 23 M2, 26 B7): `words` is an exact-length boxed slice (Java's
/// `long[]`: `words().len()` is `words.length`), kept as its raw parts (`ptr`, `len`); `meta`
/// packs `wordsInUse` (low 30 bits) with the `sizeIsSticky` and EmptyBitSet-kind flags, so the
/// struct is 16 B.
pub struct BitSet {
	ptr: NonNull<u64>,
	len: u32,
	meta: u32,
}

const _: () = assert!(std::mem::size_of::<BitSet>() == 16);

const META_WIU: u32 = (1 << 30) - 1;
const META_STICKY: u32 = 1 << 30;
const META_EMPTY_KIND: u32 = 1 << 31;

// The set owns its words, as `Box<[u64]>` does.
unsafe impl Send for BitSet {}
unsafe impl Sync for BitSet {}

impl Drop for BitSet {
	fn drop(&mut self) {
		drop(self.take_words());
	}
}

impl std::fmt::Debug for BitSet {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("BitSet")
			.field("words", &self.words())
			.field("words_in_use", &(self.wiu() as u32))
			.field("size_is_sticky", &self.size_is_sticky())
			.field("empty_kind", &self.empty_kind())
			.finish()
	}
}

const ADDRESS_BITS_PER_WORD: u32 = 6;
const BITS_PER_WORD: i32 = 1 << ADDRESS_BITS_PER_WORD;
const WORD_MASK: u64 = u64::MAX;

fn word_index(bit_index: i32) -> usize {
	(bit_index >> ADDRESS_BITS_PER_WORD) as usize
}

fn bitset_ioobe(msg: String) -> ! {
	crate::java::exceptions::throw(crate::java::JavaThrowable::new(&crate::java::exceptions::INDEX_OUT_OF_BOUNDS_EXCEPTION, msg))
}

fn check_range(from_index: i32, to_index: i32) {
	if from_index < 0 {
		bitset_ioobe(format!("fromIndex < 0: {from_index}"));
	}
	if to_index < 0 {
		bitset_ioobe(format!("toIndex < 0: {to_index}"));
	}
	if from_index > to_index {
		bitset_ioobe(format!("fromIndex: {from_index} > toIndex: {to_index}"));
	}
}

impl BitSet {
	#[inline]
	fn from_parts(words: Box<[u64]>, words_in_use: usize, size_is_sticky: bool, empty_kind: bool) -> BitSet {
		let len = u32::try_from(words.len()).expect("BitSet too large");
		assert!(words_in_use <= META_WIU as usize, "BitSet too large");
		let ptr = NonNull::new(Box::into_raw(words).cast::<u64>()).expect("Box is non-null");
		let mut meta = words_in_use as u32;
		if size_is_sticky {
			meta |= META_STICKY;
		}
		if empty_kind {
			meta |= META_EMPTY_KIND;
		}
		BitSet { ptr, len, meta }
	}

	/// Java `words`.
	#[inline(always)]
	fn words(&self) -> &[u64] {
		// SAFETY: `ptr` / `len` are the raw parts of a `Box<[u64]>` this set owns.
		unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len as usize) }
	}

	#[inline(always)]
	fn words_mut(&mut self) -> &mut [u64] {
		// SAFETY: as `words`; `&mut self` makes the borrow unique.
		unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len as usize) }
	}

	/// Moves the words out, leaving an empty (zero-length) array.
	fn take_words(&mut self) -> Box<[u64]> {
		// SAFETY: as `words`; the parts are replaced by an empty array before the box is handed
		// out, so it is owned once.
		let b = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(self.ptr.as_ptr(), self.len as usize)) };
		self.ptr = NonNull::dangling();
		self.len = 0;
		b
	}

	/// Java `words = w`.
	fn set_words(&mut self, w: Box<[u64]>) {
		drop(self.take_words());
		self.len = u32::try_from(w.len()).expect("BitSet too large");
		self.ptr = NonNull::new(Box::into_raw(w).cast::<u64>()).expect("Box is non-null");
	}

	#[inline(always)]
	fn size_is_sticky(&self) -> bool {
		self.meta & META_STICKY != 0
	}

	#[inline(always)]
	fn empty_kind(&self) -> bool {
		self.meta & META_EMPTY_KIND != 0
	}
}

impl Default for BitSet {
	fn default() -> Self {
		BitSet::new()
	}
}

impl BitSet {
	/// `new BitSet()`.
	pub fn new() -> BitSet {
		BitSet::from_parts(vec![0; word_index(BITS_PER_WORD - 1) + 1].into_boxed_slice(), 0, false, false)
	}

	/// `new BitSet(int nbits)`.
	pub fn with_capacity(nbits: i32) -> BitSet {
		if nbits < 0 {
			crate::java::exceptions::throw(crate::java::JavaThrowable::new(
				&crate::java::exceptions::NEGATIVE_ARRAY_SIZE_EXCEPTION,
				format!("nbits < 0: {nbits}"),
			));
		}
		let len = if nbits == 0 { 0 } else { word_index(nbits - 1) + 1 };
		BitSet::from_parts(vec![0; len].into_boxed_slice(), 0, true, false)
	}

	/// `new BitSet(int nbits)` (overload-suffixed alias of `with_capacity`).
	pub fn new_int(nbits: i32) -> BitSet {
		BitSet::with_capacity(nbits)
	}

	/// `new EmptyBitSet()` (`super(0)`): the immutable-empty kind.
	pub fn new_empty_kind() -> BitSet {
		let mut s = BitSet::with_capacity(0);
		s.meta |= META_EMPTY_KIND;
		s
	}

	/// `instanceof EmptyBitSet`.
	pub fn is_empty_kind(&self) -> bool {
		self.empty_kind()
	}

	fn unsupported_if_empty_kind(&self) {
		if self.empty_kind() {
			crate::java::exceptions::throw(crate::java::JavaThrowable::without_message(
				&crate::java::exceptions::UNSUPPORTED_OPERATION_EXCEPTION,
			));
		}
	}

	/// `BitSet.valueOf(long[])`.
	pub fn value_of(longs: &[i64]) -> BitSet {
		let mut n = longs.len();
		while n > 0 && longs[n - 1] == 0 {
			n -= 1;
		}
		let words: Box<[u64]> = longs[..n].iter().map(|&l| l as u64).collect();
		let n = words.len();
		BitSet::from_parts(words, n, false, false)
	}

	/// `toLongArray()`.
	pub fn to_long_array(&self) -> Vec<i64> {
		self.words()[..self.wiu()].iter().map(|&w| w as i64).collect()
	}

	/// `wordsInUse`.
	#[inline]
	fn wiu(&self) -> usize {
		(self.meta & META_WIU) as usize
	}

	#[inline]
	fn set_wiu(&mut self, n: usize) {
		debug_assert!(n <= META_WIU as usize);
		self.meta = (self.meta & !META_WIU) | n as u32;
	}

	fn recalculate_words_in_use(&mut self) {
		let mut i = self.wiu();
		while i > 0 && self.words()[i - 1] == 0 {
			i -= 1;
		}
		self.set_wiu(i);
	}

	fn ensure_capacity(&mut self, words_required: usize) {
		if self.words().len() < words_required {
			let request = (2 * self.words().len()).max(words_required);
			// JAVA: words = Arrays.copyOf(words, request)
			let mut grown = vec![0u64; request].into_boxed_slice();
			grown[..self.words().len()].copy_from_slice(&self.words());
			self.set_words(grown);
			self.meta &= !META_STICKY;
		}
	}

	fn expand_to(&mut self, word_index: usize) {
		let words_required = word_index + 1;
		if self.wiu() < words_required {
			self.ensure_capacity(words_required);
			self.set_wiu(words_required);
		}
	}

	/// `flip(int bitIndex)`.
	pub fn flip_int(&mut self, bit_index: i32) {
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		self.expand_to(wi);
		self.words_mut()[wi] ^= 1u64 << (bit_index & 63);
		self.recalculate_words_in_use();
	}

	/// `flip(int fromIndex, int toIndex)`.
	pub fn flip_int_int(&mut self, from_index: i32, to_index: i32) {
		check_range(from_index, to_index);
		if from_index == to_index {
			return;
		}
		let start = word_index(from_index);
		let end = word_index(to_index - 1);
		self.expand_to(end);
		let first_mask = WORD_MASK << (from_index & 63);
		let last_mask = WORD_MASK >> ((-to_index) & 63);
		if start == end {
			self.words_mut()[start] ^= first_mask & last_mask;
		} else {
			self.words_mut()[start] ^= first_mask;
			for i in start + 1..end {
				self.words_mut()[i] ^= WORD_MASK;
			}
			self.words_mut()[end] ^= last_mask;
		}
		self.recalculate_words_in_use();
	}

	/// `set(int bitIndex)`.
	pub fn set_int(&mut self, bit_index: i32) {
		// JAVA: EmptyBitSet.set(int) throws UnsupportedOperationException
		self.unsupported_if_empty_kind();
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		self.expand_to(wi);
		self.words_mut()[wi] |= 1u64 << (bit_index & 63);
	}

	/// `set(int bitIndex, boolean value)`.
	pub fn set_int_boolean(&mut self, bit_index: i32, value: bool) {
		self.unsupported_if_empty_kind();
		if value { self.set_int(bit_index) } else { self.clear_int(bit_index) }
	}

	/// `set(int fromIndex, int toIndex)`.
	pub fn set_int_int(&mut self, from_index: i32, to_index: i32) {
		self.unsupported_if_empty_kind();
		check_range(from_index, to_index);
		if from_index == to_index {
			return;
		}
		let start = word_index(from_index);
		let end = word_index(to_index - 1);
		self.expand_to(end);
		let first_mask = WORD_MASK << (from_index & 63);
		let last_mask = WORD_MASK >> ((-to_index) & 63);
		if start == end {
			self.words_mut()[start] |= first_mask & last_mask;
		} else {
			self.words_mut()[start] |= first_mask;
			for i in start + 1..end {
				self.words_mut()[i] = WORD_MASK;
			}
			self.words_mut()[end] |= last_mask;
		}
	}

	/// `set(int fromIndex, int toIndex, boolean value)`.
	pub fn set_int_int_boolean(&mut self, from_index: i32, to_index: i32, value: bool) {
		self.unsupported_if_empty_kind();
		if value { self.set_int_int(from_index, to_index) } else { self.clear_int_int(from_index, to_index) }
	}

	/// `clear(int bitIndex)`.
	pub fn clear_int(&mut self, bit_index: i32) {
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		if wi >= self.wiu() {
			return;
		}
		self.words_mut()[wi] &= !(1u64 << (bit_index & 63));
		self.recalculate_words_in_use();
	}

	/// `clear(int fromIndex, int toIndex)`.
	pub fn clear_int_int(&mut self, from_index: i32, mut to_index: i32) {
		check_range(from_index, to_index);
		if from_index == to_index {
			return;
		}
		let start = word_index(from_index);
		if start >= self.wiu() {
			return;
		}
		let mut end = word_index(to_index - 1);
		if end >= self.wiu() {
			to_index = self.length();
			end = self.wiu() - 1;
		}
		let first_mask = WORD_MASK << (from_index & 63);
		let last_mask = WORD_MASK >> ((-to_index) & 63);
		if start == end {
			self.words_mut()[start] &= !(first_mask & last_mask);
		} else {
			self.words_mut()[start] &= !first_mask;
			for i in start + 1..end {
				self.words_mut()[i] = 0;
			}
			self.words_mut()[end] &= !last_mask;
		}
		self.recalculate_words_in_use();
	}

	/// `clear()`.
	pub fn clear(&mut self) {
		while self.wiu() > 0 {
			self.set_wiu(self.wiu() - 1);
			let w = self.wiu();
			self.words_mut()[w] = 0;
		}
	}

	/// `get(int bitIndex)`.
	pub fn get_int(&self, bit_index: i32) -> bool {
		// JAVA: EmptyBitSet.get(int) returns false (no index check)
		if self.empty_kind() {
			return false;
		}
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		wi < self.wiu() && (self.words()[wi] & (1u64 << (bit_index & 63))) != 0
	}

	/// `get(int fromIndex, int toIndex)`.
	pub fn get_int_int(&self, from_index: i32, mut to_index: i32) -> BitSet {
		// JAVA: EmptyBitSet.get(int, int) returns EMPTY
		if self.empty_kind() {
			return BitSet::new_empty_kind();
		}
		check_range(from_index, to_index);
		let len = self.length();
		if len <= from_index || from_index == to_index {
			return BitSet::with_capacity(0);
		}
		if to_index > len {
			to_index = len;
		}
		let mut result = BitSet::with_capacity(to_index - from_index);
		let target_words = word_index(to_index - from_index - 1) + 1;
		let mut source_index = word_index(from_index);
		let word_aligned = (from_index & 63) == 0;
		let shift = (from_index & 63) as u32;
		for i in 0..target_words - 1 {
			result.words_mut()[i] = if word_aligned {
				self.words()[source_index]
			} else {
				(self.words()[source_index] >> shift) | (self.words()[source_index + 1] << ((64 - shift) & 63))
			};
			source_index += 1;
		}
		let last_word_mask = WORD_MASK >> ((-to_index) & 63);
		result.words_mut()[target_words - 1] = if ((to_index - 1) & 63) < (from_index & 63) {
			(self.words()[source_index] >> shift) | ((self.words()[source_index + 1] & last_word_mask) << ((64 - shift) & 63))
		} else {
			(self.words()[source_index] & last_word_mask) >> shift
		};
		result.set_wiu(target_words);
		result.recalculate_words_in_use();
		result
	}

	/// `nextSetBit(int fromIndex)`.
	pub fn next_set_bit(&self, from_index: i32) -> i32 {
		// JAVA: EmptyBitSet.nextSetBit returns -1
		if self.empty_kind() {
			return -1;
		}
		if from_index < 0 {
			bitset_ioobe(format!("fromIndex < 0: {from_index}"));
		}
		let mut u = word_index(from_index);
		if u >= self.wiu() {
			return -1;
		}
		let mut word = self.words()[u] & (WORD_MASK << (from_index & 63));
		loop {
			if word != 0 {
				return (u as i32) * BITS_PER_WORD + word.trailing_zeros() as i32;
			}
			u += 1;
			if u == self.wiu() {
				return -1;
			}
			word = self.words()[u];
		}
	}

	/// `nextClearBit(int fromIndex)`.
	pub fn next_clear_bit(&self, from_index: i32) -> i32 {
		if from_index < 0 {
			bitset_ioobe(format!("fromIndex < 0: {from_index}"));
		}
		let mut u = word_index(from_index);
		if u >= self.wiu() {
			return from_index;
		}
		let mut word = !self.words()[u] & (WORD_MASK << (from_index & 63));
		loop {
			if word != 0 {
				return (u as i32) * BITS_PER_WORD + word.trailing_zeros() as i32;
			}
			u += 1;
			if u == self.wiu() {
				return self.wiu() as i32 * BITS_PER_WORD;
			}
			word = !self.words()[u];
		}
	}

	/// `previousSetBit(int fromIndex)`.
	pub fn previous_set_bit(&self, from_index: i32) -> i32 {
		if from_index < 0 {
			if from_index == -1 {
				return -1;
			}
			bitset_ioobe(format!("fromIndex < -1: {from_index}"));
		}
		let mut u = word_index(from_index) as isize;
		if u as usize >= self.wiu() {
			return self.length() - 1;
		}
		let mut word = self.words()[u as usize] & (WORD_MASK >> (-(from_index + 1) & 63));
		loop {
			if word != 0 {
				return (u as i32 + 1) * BITS_PER_WORD - 1 - word.leading_zeros() as i32;
			}
			if u == 0 {
				return -1;
			}
			u -= 1;
			word = self.words()[u as usize];
		}
	}

	/// `length()`.
	pub fn length(&self) -> i32 {
		// JAVA: EmptyBitSet.length returns 0
		if self.empty_kind() || self.wiu() == 0 {
			return 0;
		}
		BITS_PER_WORD * (self.wiu() as i32 - 1)
			+ (BITS_PER_WORD - self.words()[self.wiu() - 1].leading_zeros() as i32)
	}

	/// `isEmpty()`.
	pub fn is_empty(&self) -> bool {
		// JAVA: EmptyBitSet.isEmpty returns true
		self.empty_kind() || self.wiu() == 0
	}

	/// `intersects(BitSet)`.
	pub fn intersects(&self, set: &BitSet) -> bool {
		let n = self.wiu().min(set.wiu());
		(0..n).any(|i| self.words()[i] & set.words()[i] != 0)
	}

	/// `cardinality()`.
	pub fn cardinality(&self) -> i32 {
		// JAVA: EmptyBitSet.cardinality returns 0
		if self.empty_kind() {
			return 0;
		}
		self.words()[..self.wiu()].iter().map(|w| w.count_ones() as i32).sum()
	}

	/// `and(BitSet)`. (Java's `this == set` early return can't occur: `&mut self` and `&set` never alias.)
	pub fn and(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		while self.wiu() > set.wiu() {
			self.set_wiu(self.wiu() - 1);
			let w = self.wiu();
			self.words_mut()[w] = 0;
		}
		for i in 0..self.wiu() {
			self.words_mut()[i] &= set.words()[i];
		}
		self.recalculate_words_in_use();
	}

	/// `or(BitSet)`.
	pub fn or(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let words_in_common = self.wiu().min(set.wiu());
		if self.wiu() < set.wiu() {
			self.ensure_capacity(set.wiu());
			self.set_wiu(set.wiu());
		}
		for i in 0..words_in_common {
			self.words_mut()[i] |= set.words()[i];
		}
		if words_in_common < set.wiu() {
			self.words_mut()[words_in_common..set.wiu()].copy_from_slice(&set.words()[words_in_common..set.wiu()]);
		}
	}

	/// `xor(BitSet)`.
	pub fn xor(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let words_in_common = self.wiu().min(set.wiu());
		if self.wiu() < set.wiu() {
			self.ensure_capacity(set.wiu());
			self.set_wiu(set.wiu());
		}
		for i in 0..words_in_common {
			self.words_mut()[i] ^= set.words()[i];
		}
		if words_in_common < set.wiu() {
			self.words_mut()[words_in_common..set.wiu()].copy_from_slice(&set.words()[words_in_common..set.wiu()]);
		}
		self.recalculate_words_in_use();
	}

	/// `andNot(BitSet)`.
	pub fn and_not(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let n = self.wiu().min(set.wiu());
		for i in (0..n).rev() {
			self.words_mut()[i] &= !set.words()[i];
		}
		self.recalculate_words_in_use();
	}

	/// `size()`.
	pub fn size(&self) -> i32 {
		// JAVA: EmptyBitSet.size returns 0
		if self.empty_kind() {
			return 0;
		}
		self.words().len() as i32 * BITS_PER_WORD
	}

	/// `stream()`: indices of set bits in ascending order.
	pub fn stream(&self) -> impl Iterator<Item = i32> + '_ {
		self.iter()
	}

	/// Iterate set bit indices ascending (Java `for (i = nextSetBit(0); i >= 0; i = nextSetBit(i + 1))`).
	pub fn iter(&self) -> impl Iterator<Item = i32> + '_ {
		let mut next = self.next_set_bit(0);
		std::iter::from_fn(move || {
			if next < 0 {
				return None;
			}
			let cur = next;
			next = if cur == i32::MAX { -1 } else { self.next_set_bit(cur + 1) };
			Some(cur)
		})
	}

	/// `toString()`: `{0, 2, 4}`.
	pub fn to_jstring(&self) -> crate::java::JStr {
		crate::java::JStr::from(self.to_string())
	}
}

/// `clone()`: trims to size unless the size is sticky; keeps the EmptyBitSet kind.
impl Clone for BitSet {
	fn clone(&self) -> Self {
		// JAVA: words.clone() then trimToSize() unless sticky; the trimmed copy is made directly.
		let words: Box<[u64]> =
			if self.size_is_sticky() { Box::from(self.words()) } else { Box::from(&self.words()[..self.wiu()]) };
		BitSet::from_parts(words, self.wiu(), self.size_is_sticky(), self.empty_kind())
	}
}

/// `equals(Object)`: compares set bits only (kind and capacity ignored, as in Java).
impl PartialEq for BitSet {
	fn eq(&self, other: &Self) -> bool {
		let n = self.wiu();
		if n != other.wiu() {
			return false;
		}
		// Word loop instead of the slice `==` (a `memcmp` call): most sets are 1-2 words, where
		// the call costs more than the compare (PORTING.md 24g C7). Same result.
		let (a, b) = (&self.words()[..n], &other.words()[..n]);
		let mut i = 0;
		while i < n {
			if a[i] != b[i] {
				return false;
			}
			i += 1;
		}
		true
	}
}

impl Eq for BitSet {}

impl std::hash::Hash for BitSet {
	fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
		self.words()[..self.wiu()].hash(state);
	}
}

/// `hashCode()`.
impl JavaHash for BitSet {
	fn java_hash(&self) -> i32 {
		let mut h: i64 = 1234;
		let mut i = self.wiu();
		while i > 0 {
			i -= 1;
			h ^= (self.words()[i] as i64).wrapping_mul(i as i64 + 1);
		}
		((h >> 32) ^ h) as i32
	}
}

/// `toString()`.
impl std::fmt::Display for BitSet {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("{")?;
		let mut first = true;
		for i in self.iter() {
			if !first {
				f.write_str(", ")?;
			}
			first = false;
			write!(f, "{i}")?;
		}
		f.write_str("}")
	}
}

