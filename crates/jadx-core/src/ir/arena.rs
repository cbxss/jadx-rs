//! Append-only typed arena. Java objects are never freed while referenced; slots are reused only
//! by explicit `reset` (MethodNode.unload drops the whole MethodBody instead).

use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

pub trait ArenaId: Copy + Eq {
	fn from_index(i: usize) -> Self;
	fn index(self) -> usize;
}

#[derive(Clone, Debug)]
pub struct Arena<I: ArenaId, T> {
	items: Vec<T>,
	_id: PhantomData<I>,
}

impl<I: ArenaId, T> Default for Arena<I, T> {
	fn default() -> Self {
		Arena { items: Vec::new(), _id: PhantomData }
	}
}

impl<I: ArenaId, T> Arena<I, T> {
	pub fn new() -> Self {
		Self::default()
	}

	/// `new X(...)`: allocate and return the new object's identity.
	pub fn alloc(&mut self, v: T) -> I {
		self.items.push(v);
		I::from_index(self.items.len() - 1)
	}

	/// Allocate an object whose constructor needs its own ID.
	pub fn alloc_with(&mut self, f: impl FnOnce(I) -> T) -> I {
		let id = I::from_index(self.items.len());
		self.items.push(f(id));
		id
	}

	pub fn get(&self, id: I) -> &T {
		&self.items[id.index()]
	}

	pub fn get_mut(&mut self, id: I) -> &mut T {
		&mut self.items[id.index()]
	}

	/// Two distinct objects mutably at once (e.g. `a.copyFrom(b)` within one arena).
	pub fn get2_mut(&mut self, a: I, b: I) -> (&mut T, &mut T) {
		let (ai, bi) = (a.index(), b.index());
		assert_ne!(ai, bi, "get2_mut on the same object");
		if ai < bi {
			let (l, r) = self.items.split_at_mut(bi);
			(&mut l[ai], &mut r[0])
		} else {
			let (l, r) = self.items.split_at_mut(ai);
			(&mut r[0], &mut l[bi])
		}
	}

	pub fn len(&self) -> usize {
		self.items.len()
	}

	pub fn is_empty(&self) -> bool {
		self.items.is_empty()
	}

	pub fn ids(&self) -> impl Iterator<Item = I> {
		(0..self.items.len()).map(I::from_index)
	}

	/// Not Java (PORTING.md 23 M1): give back the doubling slack of an arena that stays alive.
	/// Moves the items into a buffer of exactly `len` (IDs unchanged). `Vec::shrink_to_fit` is not
	/// enough: mimalloc keeps a block in place when the new size is at least half the old one.
	pub fn shrink_exact(&mut self) {
		if self.items.capacity() > self.items.len() {
			let mut exact: Vec<T> = Vec::with_capacity(self.items.len());
			exact.append(&mut self.items);
			self.items = exact;
		}
	}
}

/// Not Java (PORTING.md 23 M3): an append-only arena whose items can be dropped in one step
/// without reusing their IDs. `items[i]` holds the object with ID `base + i`;
/// `reset_keep_ids` drops every item and moves `base` to the next ID. IDs stay globally unique,
/// so identity-hash order (`identity_hash_stand_in(id)`) is unchanged, and a stale ID panics
/// instead of naming a later object. Used for `Unit.code_vars` (dropped when no body of the
/// unit is left: every holder of a `CodeVarId` is in a body of that unit).
#[derive(Clone, Debug)]
pub struct GenArena<I: ArenaId, T> {
	items: Vec<T>,
	base: usize,
	_id: PhantomData<I>,
}

impl<I: ArenaId, T> Default for GenArena<I, T> {
	fn default() -> Self {
		GenArena { items: Vec::new(), base: 0, _id: PhantomData }
	}
}

impl<I: ArenaId, T> GenArena<I, T> {
	pub fn new() -> Self {
		Self::default()
	}

	/// `new X(...)`: allocate and return the new object's identity.
	pub fn alloc(&mut self, v: T) -> I {
		self.items.push(v);
		I::from_index(self.base + self.items.len() - 1)
	}

	#[inline]
	fn slot(&self, id: I) -> usize {
		match id.index().checked_sub(self.base) {
			Some(i) => i,
			None => panic!("GenArena: stale ID {} from a dropped generation (base {})", id.index(), self.base),
		}
	}

	pub fn get(&self, id: I) -> &T {
		&self.items[self.slot(id)]
	}

	pub fn get_mut(&mut self, id: I) -> &mut T {
		let i = self.slot(id);
		&mut self.items[i]
	}

	/// Items of the current generation.
	pub fn len(&self) -> usize {
		self.items.len()
	}

	pub fn is_empty(&self) -> bool {
		self.items.is_empty()
	}

	/// Drop every item and the buffer; the next `alloc` continues after the last ID handed out.
	pub fn reset_keep_ids(&mut self) {
		self.base += self.items.len();
		self.items = Vec::new();
	}

	/// See `Arena::shrink_exact`.
	pub fn shrink_exact(&mut self) {
		if self.items.capacity() > self.items.len() {
			let mut exact: Vec<T> = Vec::with_capacity(self.items.len());
			exact.append(&mut self.items);
			self.items = exact;
		}
	}
}

impl<I: ArenaId, T> Index<I> for GenArena<I, T> {
	type Output = T;
	fn index(&self, id: I) -> &T {
		self.get(id)
	}
}

impl<I: ArenaId, T> IndexMut<I> for GenArena<I, T> {
	fn index_mut(&mut self, id: I) -> &mut T {
		self.get_mut(id)
	}
}

impl<I: ArenaId, T> Index<I> for Arena<I, T> {
	type Output = T;
	fn index(&self, id: I) -> &T {
		self.get(id)
	}
}

impl<I: ArenaId, T> IndexMut<I> for Arena<I, T> {
	fn index_mut(&mut self, id: I) -> &mut T {
		self.get_mut(id)
	}
}

/// A side table indexed by an arena ID (PORTING.md 21a): the dense replacement for a map keyed by
/// that ID. IDs are dense from 0 and never reused, so a `Vec` indexed by the ID is the map. A
/// slot that was never written, or a read past the end, is "absent". `T::default()` is the empty
/// value a growing `insert` writes into the skipped slots; for "absent" distinct from every value
/// use `IdVec<I, Option<T>>` (see `get`/`insert`/`remove`, which treat `None` as absent).
/// Size: Java `map.size()`/`map.isEmpty()` are `count`/`is_map_empty` (present entries only);
/// `slot_len`/`has_no_slots` count slots, holes included, and must not stand in for them.
#[derive(Clone, Debug)]
pub struct IdVec<I: ArenaId, T> {
	items: Vec<T>,
	_id: PhantomData<I>,
}

impl<I: ArenaId, T> Default for IdVec<I, T> {
	fn default() -> Self {
		IdVec { items: Vec::new(), _id: PhantomData }
	}
}

impl<I: ArenaId, T> IdVec<I, T> {
	pub fn new() -> Self {
		Self::default()
	}

	/// Pre-size for `n` IDs (e.g. `body.insns.len()` when a visit starts); length stays 0.
	pub fn with_capacity(n: usize) -> Self {
		IdVec { items: Vec::with_capacity(n), _id: PhantomData }
	}

	/// Number of slots (one past the highest slot ever grown to). NOT Java `map.size()`: holes
	/// (never-written or `remove`d slots) count. Deliberately not named `len` so a port of
	/// `size()` cannot pick it by accident; for `IdVec<I, Option<T>>` use `count`.
	pub fn slot_len(&self) -> usize {
		self.items.len()
	}

	/// No slots at all. NOT Java `map.isEmpty()`: a table whose every slot is a hole is not
	/// slot-empty. For `IdVec<I, Option<T>>` use `is_map_empty`.
	pub fn has_no_slots(&self) -> bool {
		self.items.is_empty()
	}

	pub fn capacity(&self) -> usize {
		self.items.capacity()
	}

	pub fn reserve(&mut self, additional: usize) {
		self.items.reserve(additional);
	}

	/// Drop every slot (all IDs become absent); the allocation is kept.
	pub fn clear(&mut self) {
		self.items.clear();
	}

	/// The raw slot for `id`, or `None` past the end. For `IdVec<I, Option<T>>` see `get`.
	pub fn slot(&self, id: I) -> Option<&T> {
		self.items.get(id.index())
	}

	pub fn slot_mut(&mut self, id: I) -> Option<&mut T> {
		self.items.get_mut(id.index())
	}

	/// The slot for `id`, growing the table to `id + 1` with `T::default()` when it is past the end.
	pub fn slot_or_default(&mut self, id: I) -> &mut T
	where
		T: Default,
	{
		let i = id.index();
		if i >= self.items.len() {
			self.items.resize_with(i + 1, T::default);
		}
		&mut self.items[i]
	}

	/// Grow (never shrink) to `n` slots, filling with `T::default()`.
	pub fn grow_to(&mut self, n: usize)
	where
		T: Default,
	{
		if n > self.items.len() {
			self.items.resize_with(n, T::default);
		}
	}

	/// `(id, &slot)` for every slot in ascending ID order (holes included).
	pub fn iter_slots(&self) -> impl Iterator<Item = (I, &T)> {
		self.items.iter().enumerate().map(|(i, v)| (I::from_index(i), v))
	}
}

impl<I: ArenaId, T> IdVec<I, Option<T>> {
	/// `map.get(id)`: `None` when the slot is a hole or past the end.
	pub fn get(&self, id: I) -> Option<&T> {
		self.items.get(id.index()).and_then(Option::as_ref)
	}

	pub fn get_mut(&mut self, id: I) -> Option<&mut T> {
		self.items.get_mut(id.index()).and_then(Option::as_mut)
	}

	/// `map.size()`: the number of present entries (holes excluded). O(slots).
	pub fn count(&self) -> usize {
		self.items.iter().filter(|v| v.is_some()).count()
	}

	/// `map.isEmpty()`: no present entry (a table of only holes is map-empty).
	pub fn is_map_empty(&self) -> bool {
		self.items.iter().all(Option::is_none)
	}

	/// `map.containsKey(id)`.
	pub fn contains(&self, id: I) -> bool {
		self.get(id).is_some()
	}

	/// `map.put(id, v)`: returns the previous value. Grows to `id + 1` with holes.
	pub fn insert(&mut self, id: I, v: T) -> Option<T> {
		let i = id.index();
		if i >= self.items.len() {
			self.items.resize_with(i + 1, || None);
		}
		self.items[i].replace(v)
	}

	/// `map.remove(id)`: writes the hole; slots are never compacted.
	pub fn remove(&mut self, id: I) -> Option<T> {
		self.items.get_mut(id.index()).and_then(Option::take)
	}

	/// `map.computeIfAbsent(id, f)`.
	pub fn get_or_insert_with(&mut self, id: I, f: impl FnOnce() -> T) -> &mut T {
		let i = id.index();
		if i >= self.items.len() {
			self.items.resize_with(i + 1, || None);
		}
		self.items[i].get_or_insert_with(f)
	}

	/// Present `(id, &v)` in ascending ID order (NOT Java map order: see PORTING.md 21a "Order").
	pub fn iter(&self) -> impl Iterator<Item = (I, &T)> {
		self.items.iter().enumerate().filter_map(|(i, v)| v.as_ref().map(|v| (I::from_index(i), v)))
	}
}

impl<I: ArenaId, T> Index<I> for IdVec<I, T> {
	type Output = T;
	/// The raw slot; panics past the end (use `slot`/`get` for an absent-tolerant read).
	fn index(&self, id: I) -> &T {
		&self.items[id.index()]
	}
}

impl<I: ArenaId, T> IndexMut<I> for IdVec<I, T> {
	fn index_mut(&mut self, id: I) -> &mut T {
		&mut self.items[id.index()]
	}
}

/// A set of arena IDs (PORTING.md 21a), one bit per ID. Iterates in ascending ID order, which is
/// NOT Java `HashSet` bucket order: use it for membership-only sets or where Java order is
/// ascending.
#[derive(Clone, Debug)]
pub struct IdBitSet<I: ArenaId> {
	words: Vec<u64>,
	_id: PhantomData<I>,
}

impl<I: ArenaId> Default for IdBitSet<I> {
	fn default() -> Self {
		IdBitSet { words: Vec::new(), _id: PhantomData }
	}
}

impl<I: ArenaId> PartialEq for IdBitSet<I> {
	/// Set equality (trailing zero words are ignored).
	fn eq(&self, other: &Self) -> bool {
		let (a, b) = (&self.words, &other.words);
		let n = a.len().min(b.len());
		a[..n] == b[..n] && a[n..].iter().all(|&w| w == 0) && b[n..].iter().all(|&w| w == 0)
	}
}

impl<I: ArenaId> Eq for IdBitSet<I> {}

impl<I: ArenaId> IdBitSet<I> {
	pub fn new() -> Self {
		Self::default()
	}

	/// Pre-size for IDs `0..n` (e.g. `body.blocks.len()`), so inserts below `n` never allocate.
	pub fn with_capacity(n: usize) -> Self {
		IdBitSet { words: vec![0; n.div_ceil(64)], _id: PhantomData }
	}

	/// `set.add(id)`: true when `id` was not present.
	pub fn insert(&mut self, id: I) -> bool {
		let i = id.index();
		let w = i / 64;
		if w >= self.words.len() {
			self.words.resize(w + 1, 0);
		}
		let bit = 1u64 << (i % 64);
		let was = self.words[w] & bit != 0;
		self.words[w] |= bit;
		!was
	}

	pub fn contains(&self, id: I) -> bool {
		let i = id.index();
		self.words.get(i / 64).is_some_and(|w| w & (1u64 << (i % 64)) != 0)
	}

	/// `set.remove(id)`: true when `id` was present.
	pub fn remove(&mut self, id: I) -> bool {
		let i = id.index();
		match self.words.get_mut(i / 64) {
			Some(w) => {
				let bit = 1u64 << (i % 64);
				let was = *w & bit != 0;
				*w &= !bit;
				was
			}
			None => false,
		}
	}

	/// Remove every ID; the allocation is kept.
	pub fn clear(&mut self) {
		self.words.iter_mut().for_each(|w| *w = 0);
	}

	pub fn is_empty(&self) -> bool {
		self.words.iter().all(|&w| w == 0)
	}

	/// `set.size()`.
	pub fn len(&self) -> usize {
		self.words.iter().map(|w| w.count_ones() as usize).sum()
	}

	/// Members in ascending ID order.
	pub fn iter(&self) -> IdBitSetIter<'_, I> {
		IdBitSetIter { words: &self.words, word_idx: 0, cur: self.words.first().copied().unwrap_or(0), _id: PhantomData }
	}
}

pub struct IdBitSetIter<'a, I: ArenaId> {
	words: &'a [u64],
	word_idx: usize,
	cur: u64,
	_id: PhantomData<I>,
}

impl<I: ArenaId> Iterator for IdBitSetIter<'_, I> {
	type Item = I;
	fn next(&mut self) -> Option<I> {
		loop {
			if self.cur != 0 {
				let bit = self.cur.trailing_zeros() as usize;
				self.cur &= self.cur - 1;
				return Some(I::from_index(self.word_idx * 64 + bit));
			}
			self.word_idx += 1;
			if self.word_idx >= self.words.len() {
				return None;
			}
			self.cur = self.words[self.word_idx];
		}
	}
}

impl<'a, I: ArenaId> IntoIterator for &'a IdBitSet<I> {
	type Item = I;
	type IntoIter = IdBitSetIter<'a, I>;
	fn into_iter(self) -> Self::IntoIter {
		self.iter()
	}
}

impl<I: ArenaId> FromIterator<I> for IdBitSet<I> {
	fn from_iter<It: IntoIterator<Item = I>>(iter: It) -> Self {
		let mut s = IdBitSet::new();
		for id in iter {
			s.insert(id);
		}
		s
	}
}

impl<I: ArenaId> Extend<I> for IdBitSet<I> {
	fn extend<It: IntoIterator<Item = I>>(&mut self, iter: It) {
		for id in iter {
			self.insert(id);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[derive(Clone, Copy, Debug, PartialEq, Eq)]
	struct Id(u32);
	impl ArenaId for Id {
		fn from_index(i: usize) -> Self {
			Id(i as u32)
		}
		fn index(self) -> usize {
			self.0 as usize
		}
	}

	#[test]
	fn id_vec_map_semantics() {
		let mut v: IdVec<Id, Option<&str>> = IdVec::new();
		assert_eq!(v.get(Id(5)), None);
		assert_eq!(v.remove(Id(5)), None);
		assert!(v.is_map_empty());
		assert_eq!(v.insert(Id(3), "a"), None);
		assert_eq!(v.slot_len(), 4);
		assert_eq!(v.count(), 1);
		assert_eq!(v.get(Id(0)), None);
		assert_eq!(v.get(Id(3)), Some(&"a"));
		assert_eq!(v.get(Id(4)), None);
		assert_eq!(v.insert(Id(3), "b"), Some("a"));
		assert_eq!(v.insert(Id(1), "c"), None);
		assert_eq!(v.slot_len(), 4);
		assert_eq!(v.count(), 2);
		assert!(v.contains(Id(1)));
		*v.get_mut(Id(1)).unwrap() = "d";
		assert_eq!(v.iter().collect::<Vec<_>>(), vec![(Id(1), &"d"), (Id(3), &"b")]);
		assert_eq!(v.remove(Id(3)), Some("b"));
		assert_eq!(v.remove(Id(3)), None);
		assert_eq!(v.slot_len(), 4, "remove writes a hole, never compacts");
		assert_eq!(v.count(), 1);
		assert_eq!(v.remove(Id(1)), Some("d"));
		assert_eq!(v.count(), 0, "size() after removing every entry");
		assert!(v.is_map_empty(), "isEmpty() after removing every entry");
		assert!(!v.has_no_slots());
		assert_eq!(*v.get_or_insert_with(Id(7), || "e"), "e");
		assert_eq!(*v.get_or_insert_with(Id(7), || "f"), "e");
		v.clear();
		assert_eq!(v.get(Id(1)), None);
	}

	#[test]
	fn id_vec_column() {
		let mut v: IdVec<Id, u32> = IdVec::with_capacity(8);
		assert!(v.capacity() >= 8);
		assert!(v.has_no_slots());
		assert_eq!(v.slot(Id(2)), None);
		*v.slot_or_default(Id(2)) += 5;
		assert_eq!(v.slot(Id(0)), Some(&0));
		assert_eq!(v[Id(2)], 5);
		v.grow_to(6);
		assert_eq!(v.slot_len(), 6);
		v[Id(5)] = 9;
		assert_eq!(v.iter_slots().map(|(i, x)| (i.0, *x)).collect::<Vec<_>>(), vec![(0, 0), (1, 0), (2, 5), (3, 0), (4, 0), (5, 9)]);
	}

	#[test]
	fn id_bit_set() {
		let mut s: IdBitSet<Id> = IdBitSet::with_capacity(10);
		assert!(s.is_empty());
		assert!(!s.contains(Id(1000)));
		assert!(!s.remove(Id(1000)));
		assert!(s.insert(Id(130)));
		assert!(!s.insert(Id(130)));
		assert!(s.insert(Id(0)));
		assert!(s.insert(Id(63)));
		assert!(s.insert(Id(64)));
		assert!(s.contains(Id(63)) && s.contains(Id(64)) && !s.contains(Id(65)));
		assert_eq!(s.len(), 4);
		assert_eq!(s.iter().map(|i| i.0).collect::<Vec<_>>(), vec![0, 63, 64, 130]);
		assert!(s.remove(Id(63)));
		assert!(!s.remove(Id(63)));
		assert_eq!((&s).into_iter().map(|i| i.0).collect::<Vec<_>>(), vec![0, 64, 130]);
		let t: IdBitSet<Id> = [Id(130), Id(64), Id(0)].into_iter().collect();
		assert_eq!(s, t);
		s.clear();
		assert!(s.is_empty());
		assert_eq!(s.iter().next(), None);
		assert_ne!(s, t);
		assert_eq!(s, IdBitSet::new());
	}
}
