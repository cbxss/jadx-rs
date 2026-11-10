//! Append-only typed arena. Java objects are never freed while referenced; slots are reused only
//! by explicit `reset` (MethodNode.unload drops the whole MethodBody instead).

use std::marker::PhantomData;
use std::ptr::NonNull;
use std::ops::{Index, IndexMut};

pub trait ArenaId: Copy + Eq {
	fn from_index(i: usize) -> Self;
	fn index(self) -> usize;
}

/// Object storage of `Arena` / `GenArena`, indexed by slot (ID, or ID - base).
///
/// Not Java (PORTING.md 25 L1): dense while nothing was swept: slot `i` is item `i` of the
/// buffer. After a sweep freed unreachable objects (`sweep`), the store is sparse: a boxed
/// `Sparse` holds the live objects in ascending slot order plus `map[i]` = their index (`DEAD` for
/// a freed one). Slots are never renumbered. The read fast path is the dense bounds check alone
/// (`i < len`); a sparse store has `len == 0`, so it always fails it and takes the out-of-line
/// lookup.
///
/// Layout (PORTING.md 26 B5): 16 B instead of a `Vec` plus an `Option<Box<Sparse>>` (32 B), since
/// `MethodBody` holds seven of them. Dense: `ptr` is the buffer of a `Vec<T>` with `len` items of
/// `cap`. Sparse: `ptr` is a `Box<Sparse<T>>` with its low bit set (`T` is at least 2-aligned, so
/// a buffer pointer never has it), and `len == cap == 0`.
struct Store<T> {
	ptr: NonNull<u8>,
	len: u32,
	cap: u32,
	_own: PhantomData<T>,
}

// The store owns its items (as `Vec<T>` / `Box<Sparse<T>>` do).
unsafe impl<T: Send> Send for Store<T> {}
unsafe impl<T: Sync> Sync for Store<T> {}

#[derive(Clone, Debug)]
struct Sparse<T> {
	items: Vec<T>,
	map: Vec<u32>,
}

/// `Sparse.map` value of an object freed by a sweep.
const DEAD: u32 = u32::MAX;

/// Low bit of `Store.ptr` when it is a `Box<Sparse<T>>`.
const SPARSE_TAG: usize = 1;

/// A read of an object a sweep freed (PORTING.md 25 L1): some holder of it is not traced. Never
/// aliases another object.
#[cold]
#[inline(never)]
fn swept_object(i: usize) -> ! {
	panic!("swept object: arena slot {} was freed as unreachable (a holder of it is not traced)", i)
}

#[cold]
#[inline(never)]
fn out_of_bounds(i: usize, len: usize) -> ! {
	panic!("index out of bounds: the len is {} but the index is {}", len, i)
}

impl<T> Sparse<T> {
	#[inline]
	fn index(&self, i: usize) -> usize {
		match self.map.get(i) {
			Some(&j) if j != DEAD => j as usize,
			Some(_) => swept_object(i),
			None => out_of_bounds(i, self.map.len()),
		}
	}
}

impl<T> Default for Store<T> {
	fn default() -> Self {
		Self::empty()
	}
}

impl<T> Drop for Store<T> {
	fn drop(&mut self) {
		match self.take_sparse() {
			Some(s) => drop(s),
			None => drop(self.take_dense()),
		}
	}
}

impl<T: Clone> Clone for Store<T> {
	fn clone(&self) -> Self {
		let mut s = Self::empty();
		match self.sparse() {
			Some(sp) => s.put_sparse(Box::new(sp.clone())),
			None => s.put_dense(self.dense().to_vec()),
		}
		s
	}
}

impl<T: std::fmt::Debug> std::fmt::Debug for Store<T> {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self.sparse() {
			Some(s) => f.debug_struct("Store").field("sparse", s).finish(),
			None => f.debug_struct("Store").field("items", &self.dense()).finish(),
		}
	}
}

impl<T> Store<T> {
	/// An empty dense store (no buffer).
	#[inline]
	fn empty() -> Self {
		const {
			assert!(std::mem::size_of::<T>() != 0, "arena of a zero-sized type");
			assert!(std::mem::align_of::<T>() >= 2, "arena item alignment leaves no tag bit");
		}
		Store { ptr: NonNull::<T>::dangling().cast(), len: 0, cap: 0, _own: PhantomData }
	}

	#[inline(always)]
	fn is_sparse(&self) -> bool {
		self.ptr.as_ptr().addr() & SPARSE_TAG != 0
	}

	#[inline(always)]
	fn sparse(&self) -> Option<&Sparse<T>> {
		if self.is_sparse() {
			// SAFETY: a tagged `ptr` is a live `Box<Sparse<T>>` owned by this store.
			Some(unsafe { &*self.ptr.as_ptr().map_addr(|a| a & !SPARSE_TAG).cast::<Sparse<T>>() })
		} else {
			None
		}
	}

	#[inline(always)]
	fn sparse_mut(&mut self) -> Option<&mut Sparse<T>> {
		if self.is_sparse() {
			// SAFETY: as `sparse`; `&mut self` makes the borrow unique.
			Some(unsafe { &mut *self.ptr.as_ptr().map_addr(|a| a & !SPARSE_TAG).cast::<Sparse<T>>() })
		} else {
			None
		}
	}

	/// The items of a dense store (empty for a sparse one).
	#[inline(always)]
	fn dense(&self) -> &[T] {
		if self.is_sparse() {
			&[]
		} else {
			// SAFETY: dense `ptr` is a `Vec<T>` buffer with `len` initialized items.
			unsafe { std::slice::from_raw_parts(self.ptr.as_ptr().cast::<T>(), self.len as usize) }
		}
	}

	#[inline(always)]
	fn dense_mut(&mut self) -> &mut [T] {
		if self.is_sparse() {
			&mut []
		} else {
			// SAFETY: as `dense`; `&mut self` makes the borrow unique.
			unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr().cast::<T>(), self.len as usize) }
		}
	}

	/// Moves the buffer of a dense store out as a `Vec` (empty for a sparse one), leaving the store
	/// empty and dense. A sparse store keeps its box.
	fn take_dense(&mut self) -> Vec<T> {
		if self.is_sparse() {
			return Vec::new();
		}
		// SAFETY: dense `ptr`/`len`/`cap` are the raw parts of a `Vec<T>` this store owns; the
		// store is reset to empty before the `Vec` is handed out, so it is owned once.
		let v = unsafe { Vec::from_raw_parts(self.ptr.as_ptr().cast::<T>(), self.len as usize, self.cap as usize) };
		self.ptr = NonNull::<T>::dangling().cast();
		self.len = 0;
		self.cap = 0;
		v
	}

	/// Moves the box of a sparse store out, leaving the store empty and dense.
	fn take_sparse(&mut self) -> Option<Box<Sparse<T>>> {
		if !self.is_sparse() {
			return None;
		}
		// SAFETY: a tagged `ptr` is a `Box<Sparse<T>>` from `put_sparse`; the store is reset to
		// empty before the box is handed out, so it is owned once.
		let b = unsafe { Box::from_raw(self.ptr.as_ptr().map_addr(|a| a & !SPARSE_TAG).cast::<Sparse<T>>()) };
		self.ptr = NonNull::<T>::dangling().cast();
		self.len = 0;
		self.cap = 0;
		Some(b)
	}

	/// Makes `v` the items of an empty dense store.
	fn put_dense(&mut self, v: Vec<T>) {
		debug_assert!(!self.is_sparse() && self.cap == 0);
		let len = u32::try_from(v.len()).expect("arena overflow");
		let cap = u32::try_from(v.capacity()).expect("arena overflow");
		let mut v = std::mem::ManuallyDrop::new(v);
		self.ptr = NonNull::new(v.as_mut_ptr()).expect("Vec buffer is non-null").cast();
		self.len = len;
		self.cap = cap;
	}

	/// Makes `s` the contents of an empty dense store.
	fn put_sparse(&mut self, s: Box<Sparse<T>>) {
		debug_assert!(!self.is_sparse() && self.cap == 0);
		let p = Box::into_raw(s).cast::<u8>().map_addr(|a| a | SPARSE_TAG);
		self.ptr = NonNull::new(p).expect("Box is non-null");
		self.len = 0;
		self.cap = 0;
	}

	#[inline(always)]
	fn get(&self, i: usize) -> &T {
		if i < self.len as usize {
			// SAFETY: `i < len` only holds for a dense store, whose first `len` items are
			// initialized.
			unsafe { &*self.ptr.as_ptr().cast::<T>().add(i) }
		} else {
			self.get_slow(i)
		}
	}

	#[cold]
	#[inline(never)]
	fn get_slow(&self, i: usize) -> &T {
		match self.sparse() {
			Some(s) => &s.items[s.index(i)],
			None => out_of_bounds(i, self.len as usize),
		}
	}

	#[inline(always)]
	fn get_mut(&mut self, i: usize) -> &mut T {
		if i < self.len as usize {
			// SAFETY: as `get`; `&mut self` makes the borrow unique.
			unsafe { &mut *self.ptr.as_ptr().cast::<T>().add(i) }
		} else {
			self.get_mut_slow(i)
		}
	}

	#[cold]
	#[inline(never)]
	fn get_mut_slow(&mut self, i: usize) -> &mut T {
		let len = self.len as usize;
		match self.sparse_mut() {
			Some(s) => {
				let j = s.index(i);
				&mut s.items[j]
			}
			None => out_of_bounds(i, len),
		}
	}

	fn try_get(&self, i: usize) -> Option<&T> {
		match self.sparse() {
			None => self.dense().get(i),
			Some(s) => match s.map.get(i) {
				Some(&j) if j != DEAD => Some(&s.items[j as usize]),
				_ => None,
			},
		}
	}

	/// Every object not freed by a sweep (audit-dead ones included), in no particular order.
	fn items_mut(&mut self) -> &mut [T] {
		if self.is_sparse() {
			&mut self.sparse_mut().expect("sparse").items
		} else {
			self.dense_mut()
		}
	}

	fn get2_mut(&mut self, a: usize, b: usize) -> (&mut T, &mut T) {
		assert_ne!(a, b, "get2_mut on the same object");
		let (items, ai, bi): (&mut [T], usize, usize) = if self.is_sparse() {
			let s = self.sparse_mut().expect("sparse");
			let (ai, bi) = (s.index(a), s.index(b));
			(&mut s.items, ai, bi)
		} else {
			(self.dense_mut(), a, b)
		};
		if ai < bi {
			let (l, r) = items.split_at_mut(bi);
			(&mut l[ai], &mut r[0])
		} else {
			let (l, r) = items.split_at_mut(ai);
			(&mut r[0], &mut l[bi])
		}
	}

	/// Slots handed out (freed ones included).
	#[inline]
	fn len(&self) -> usize {
		match self.sparse() {
			None => self.len as usize,
			Some(s) => s.map.len(),
		}
	}

	/// Append; returns the new slot.
	#[inline]
	fn push(&mut self, v: T) -> usize {
		if self.len < self.cap {
			// Dense with room (a sparse store has `cap == 0`).
			let i = self.len as usize;
			// SAFETY: slot `len` is inside the buffer of `cap` items and uninitialized.
			unsafe { self.ptr.as_ptr().cast::<T>().add(i).write(v) };
			self.len += 1;
			i
		} else {
			self.push_slow(v)
		}
	}

	#[inline(never)]
	fn push_slow(&mut self, v: T) -> usize {
		match self.sparse_mut() {
			None => {
				let mut items = self.take_dense();
				items.push(v);
				let i = items.len() - 1;
				self.put_dense(items);
				i
			}
			Some(s) => {
				s.map.push(u32::try_from(s.items.len()).expect("arena overflow"));
				s.items.push(v);
				s.map.len() - 1
			}
		}
	}

	fn sweep(&mut self, live: &[u64], audit: bool) -> usize {
		let n = self.len();
		let is_live = |i: usize| live.get(i / 64).is_some_and(|w| w & (1u64 << (i % 64)) != 0);
		let dead = match self.sparse() {
			None => (0..n).filter(|&i| !is_live(i)).count(),
			Some(s) => (0..n).filter(|&i| s.map[i] != DEAD && !is_live(i)).count(),
		};
		if dead == 0 {
			return 0;
		}
		if !self.is_sparse() && !audit && dead.saturating_mul(std::mem::size_of::<T>()) < n.saturating_mul(4) {
			// The map would cost more than the freed slots.
			return 0;
		}
		if audit {
			// Mark dead without freeing: the objects stay at their slots (`map[i] == i`).
			if !self.is_sparse() {
				let items = self.take_dense();
				self.put_sparse(Box::new(Sparse { items, map: (0..n as u32).collect() }));
			}
			let s = self.sparse_mut().expect("sparse");
			for i in 0..n {
				if !is_live(i) {
					s.map[i] = DEAD;
				}
			}
			return dead;
		}
		let (old_items, old_map) = match self.take_sparse() {
			None => (self.take_dense(), None),
			Some(s) => {
				let s = *s;
				(s.items, Some(s.map))
			}
		};
		let mut items: Vec<T> = Vec::with_capacity(old_items.len() - dead);
		let mut map: Vec<u32> = Vec::with_capacity(n);
		let mut old = old_items.into_iter();
		for i in 0..n {
			if old_map.as_ref().is_some_and(|m| m[i] == DEAD) {
				map.push(DEAD);
				continue;
			}
			// Live objects are stored in ascending slot order: the next item is the one of `i`.
			let item = old.next().expect("arena items out of step with its map");
			if is_live(i) {
				map.push(items.len() as u32);
				items.push(item);
			} else {
				map.push(DEAD);
				drop(item);
			}
		}
		debug_assert!(old.next().is_none());
		self.put_sparse(Box::new(Sparse { items, map }));
		dead
	}

	fn shrink_exact(&mut self) {
		match self.sparse_mut() {
			Some(s) => {
				shrink_vec_exact(&mut s.items);
				shrink_vec_exact(&mut s.map);
			}
			None => {
				if self.cap > self.len {
					let mut items = self.take_dense();
					shrink_vec_exact(&mut items);
					self.put_dense(items);
				}
			}
		}
	}
}

const _: () = assert!(std::mem::size_of::<Store<u32>>() == 16);

/// Moves the items into a buffer of exactly `len`. `Vec::shrink_to_fit` is not enough: mimalloc
/// keeps a block in place when the new size is at least half the old one.
fn shrink_vec_exact<T>(v: &mut Vec<T>) {
	if v.capacity() > v.len() {
		let mut exact: Vec<T> = Vec::with_capacity(v.len());
		exact.append(v);
		*v = exact;
	}
}

#[derive(Clone, Debug)]
pub struct Arena<I: ArenaId, T> {
	store: Store<T>,
	_id: PhantomData<I>,
}

impl<I: ArenaId, T> Default for Arena<I, T> {
	fn default() -> Self {
		Arena { store: Store::default(), _id: PhantomData }
	}
}

impl<I: ArenaId, T> Arena<I, T> {
	pub fn new() -> Self {
		Self::default()
	}

	/// `new X(...)`: allocate and return the new object's identity.
	#[inline]
	pub fn alloc(&mut self, v: T) -> I {
		I::from_index(self.store.push(v))
	}

	/// Allocate an object whose constructor needs its own ID.
	pub fn alloc_with(&mut self, f: impl FnOnce(I) -> T) -> I {
		let id = I::from_index(self.store.len());
		let v = f(id);
		self.store.push(v);
		id
	}

	#[inline(always)]
	pub fn get(&self, id: I) -> &T {
		self.store.get(id.index())
	}

	#[inline(always)]
	pub fn get_mut(&mut self, id: I) -> &mut T {
		self.store.get_mut(id.index())
	}

	/// The object with `id`, or `None` when a sweep freed it or `id` was never allocated. Only for
	/// the sweep's own consistency checks (PORTING.md 25 L1); ported code reads with `get`.
	pub fn try_get(&self, id: I) -> Option<&T> {
		self.store.try_get(id.index())
	}

	/// Two distinct objects mutably at once (e.g. `a.copyFrom(b)` within one arena).
	pub fn get2_mut(&mut self, a: I, b: I) -> (&mut T, &mut T) {
		self.store.get2_mut(a.index(), b.index())
	}

	/// Not Java (PORTING.md §35 R2): every object a sweep has not freed, in no particular order
	/// (for whole-arena updates that do not depend on order).
	pub fn items_mut(&mut self) -> &mut [T] {
		self.store.items_mut()
	}

	/// Number of IDs handed out (swept ones included): the next `alloc` returns this ID.
	#[inline]
	pub fn len(&self) -> usize {
		self.store.len()
	}

	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	/// Every ID handed out, swept ones included (reading a swept one panics).
	pub fn ids(&self) -> impl Iterator<Item = I> {
		(0..self.len()).map(I::from_index)
	}

	/// Not Java (PORTING.md 25 L1): free every object whose ID is not in `live` (bit `id` of the
	/// words; IDs past the words are dead) and that a previous sweep did not already free. IDs
	/// are unchanged; a later read of a freed ID panics (`swept_object`). `audit`: mark the
	/// objects dead without freeing them (the read still panics). Returns the number of objects
	/// newly dead. A dense arena with few dead objects stays dense (the map would cost more than
	/// it frees) unless `audit`; it then returns 0.
	pub fn sweep(&mut self, live: &[u64], audit: bool) -> usize {
		self.store.sweep(live, audit)
	}

	/// Not Java (PORTING.md 23 M1): give back the doubling slack of an arena that stays alive
	/// (IDs unchanged).
	pub fn shrink_exact(&mut self) {
		self.store.shrink_exact();
	}
}

/// Not Java (PORTING.md 23 M3): an append-only arena whose items can be dropped in one step
/// without reusing their IDs. Slot `i` holds the object with ID `base + i`;
/// `reset_keep_ids` drops every item and moves `base` to the next ID. IDs stay globally unique,
/// so identity-hash order (`identity_hash_stand_in(id)`) is unchanged, and a stale ID panics
/// instead of naming a later object. Used for `Unit.code_vars` (dropped when no body of the
/// unit is left: every holder of a `CodeVarId` is in a body of that unit).
#[derive(Clone, Debug)]
pub struct GenArena<I: ArenaId, T> {
	store: Store<T>,
	base: usize,
	_id: PhantomData<I>,
}

impl<I: ArenaId, T> Default for GenArena<I, T> {
	fn default() -> Self {
		GenArena { store: Store::default(), base: 0, _id: PhantomData }
	}
}

impl<I: ArenaId, T> GenArena<I, T> {
	pub fn new() -> Self {
		Self::default()
	}

	/// `new X(...)`: allocate and return the new object's identity.
	pub fn alloc(&mut self, v: T) -> I {
		I::from_index(self.base + self.store.push(v))
	}

	#[inline]
	fn slot(&self, id: I) -> usize {
		match id.index().checked_sub(self.base) {
			Some(i) => i,
			None => panic!("GenArena: stale ID {} from a dropped generation (base {})", id.index(), self.base),
		}
	}

	pub fn get(&self, id: I) -> &T {
		self.store.get(self.slot(id))
	}

	pub fn get_mut(&mut self, id: I) -> &mut T {
		let i = self.slot(id);
		self.store.get_mut(i)
	}

	/// See `Arena::try_get`; also `None` for an ID of a dropped generation.
	pub fn try_get(&self, id: I) -> Option<&T> {
		self.store.try_get(id.index().checked_sub(self.base)?)
	}

	/// First ID of the current generation.
	pub fn base(&self) -> usize {
		self.base
	}

	/// IDs of the current generation (swept ones included).
	pub fn len(&self) -> usize {
		self.store.len()
	}

	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	/// Drop every item and the buffer; the next `alloc` continues after the last ID handed out.
	pub fn reset_keep_ids(&mut self) {
		self.base += self.len();
		self.store = Store::default();
	}

	/// `Arena::sweep` for the current generation; bit `id - base` of `live`.
	pub fn sweep(&mut self, live: &[u64], audit: bool) -> usize {
		self.store.sweep(live, audit)
	}

	/// See `Arena::shrink_exact`.
	pub fn shrink_exact(&mut self) {
		self.store.shrink_exact();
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

/// Not Java (PORTING.md 31 a M4): an append-only arena for the large root-scope arenas
/// (`ClassNode`, `MethodNode`, `FieldNode`, `MethodInfo`, `FieldInfo`). Items live in chunks of
/// `CHUNK` items that never move: the first chunk grows like a `Vec` up to `CHUNK` items (small
/// inputs and tests stay small), every later chunk is allocated at exactly `CHUNK` items. So the
/// unused tail is at most one chunk (instead of up to half of a doubling `Vec`, never trimmed,
/// e.g. 320 MB allocated for 215 MB of `MethodNode`s), and growing never copies the arena. IDs are
/// the same as `Arena`'s: dense from 0 in allocation order, item `id` is item `id % CHUNK` of
/// chunk `id / CHUNK`. Never swept.
pub struct ChunkArena<I: ArenaId, T> {
	chunks: Vec<Vec<T>>,
	len: usize,
	_id: PhantomData<I>,
}

impl<I: ArenaId, T> Default for ChunkArena<I, T> {
	fn default() -> Self {
		ChunkArena { chunks: Vec::new(), len: 0, _id: PhantomData }
	}
}

impl<I: ArenaId, T> ChunkArena<I, T> {
	/// log2 of the chunk size in items.
	pub const CHUNK_SHIFT: u32 = 12;
	/// Items per chunk.
	pub const CHUNK: usize = 1 << Self::CHUNK_SHIFT;
	const MASK: usize = Self::CHUNK - 1;

	pub fn new() -> Self {
		Self::default()
	}

	/// `new X(...)`: allocate and return the new object's identity.
	#[inline]
	pub fn alloc(&mut self, v: T) -> I {
		let i = self.len;
		match self.chunks.last_mut() {
			Some(c) if c.len() < Self::CHUNK => c.push(v),
			_ => self.push_chunk(v),
		}
		self.len += 1;
		I::from_index(i)
	}

	#[cold]
	#[inline(never)]
	fn push_chunk(&mut self, v: T) {
		// The first chunk starts empty and grows like a `Vec` (its capacity reaches exactly
		// `CHUNK` by doubling); every later one is allocated whole.
		let mut c = if self.chunks.is_empty() { Vec::new() } else { Vec::with_capacity(Self::CHUNK) };
		c.push(v);
		self.chunks.push(c);
	}

	/// Allocate an object whose constructor needs its own ID.
	pub fn alloc_with(&mut self, f: impl FnOnce(I) -> T) -> I {
		let id = I::from_index(self.len);
		let v = f(id);
		self.alloc(v)
	}

	#[inline(always)]
	pub fn get(&self, id: I) -> &T {
		let i = id.index();
		&self.chunks[i >> Self::CHUNK_SHIFT][i & Self::MASK]
	}

	#[inline(always)]
	pub fn get_mut(&mut self, id: I) -> &mut T {
		let i = id.index();
		&mut self.chunks[i >> Self::CHUNK_SHIFT][i & Self::MASK]
	}

	/// The object with `id`, or `None` when `id` was never allocated.
	pub fn try_get(&self, id: I) -> Option<&T> {
		let i = id.index();
		self.chunks.get(i >> Self::CHUNK_SHIFT)?.get(i & Self::MASK)
	}

	/// Two distinct objects mutably at once (e.g. `a.copyFrom(b)` within one arena).
	pub fn get2_mut(&mut self, a: I, b: I) -> (&mut T, &mut T) {
		let (a, b) = (a.index(), b.index());
		assert_ne!(a, b, "get2_mut on the same object");
		let (ca, cb) = (a >> Self::CHUNK_SHIFT, b >> Self::CHUNK_SHIFT);
		let (ia, ib) = (a & Self::MASK, b & Self::MASK);
		if ca == cb {
			let items = &mut self.chunks[ca];
			if ia < ib {
				let (l, r) = items.split_at_mut(ib);
				(&mut l[ia], &mut r[0])
			} else {
				let (l, r) = items.split_at_mut(ia);
				(&mut r[0], &mut l[ib])
			}
		} else if ca < cb {
			let (l, r) = self.chunks.split_at_mut(cb);
			(&mut l[ca][ia], &mut r[0][ib])
		} else {
			let (l, r) = self.chunks.split_at_mut(ca);
			(&mut r[0][ia], &mut l[cb][ib])
		}
	}

	/// Number of IDs handed out: the next `alloc` returns this ID.
	#[inline]
	pub fn len(&self) -> usize {
		self.len
	}

	pub fn is_empty(&self) -> bool {
		self.len == 0
	}

	/// Every ID handed out.
	pub fn ids(&self) -> impl Iterator<Item = I> {
		(0..self.len).map(I::from_index)
	}

	/// Item capacity of the allocated chunks (for tests and measurements).
	pub fn capacity(&self) -> usize {
		self.chunks.iter().map(|c| c.capacity()).sum()
	}
}

impl<I: ArenaId, T> Index<I> for ChunkArena<I, T> {
	type Output = T;
	#[inline(always)]
	fn index(&self, id: I) -> &T {
		self.get(id)
	}
}

impl<I: ArenaId, T> IndexMut<I> for ChunkArena<I, T> {
	#[inline(always)]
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
	fn arena_sweep_keeps_ids() {
		let mut a: Arena<Id, String> = Arena::new();
		for i in 0..100 {
			a.alloc(format!("v{i}"));
		}
		// Keep the even IDs.
		let mut live = vec![0u64; 2];
		for i in (0..100).step_by(2) {
			live[i / 64] |= 1 << (i % 64);
		}
		assert_eq!(a.sweep(&live, false), 50);
		assert_eq!(a.len(), 100);
		assert_eq!(a[Id(42)], "v42");
		assert!(a.try_get(Id(43)).is_none());
		let id = a.alloc("new".to_string());
		assert_eq!(id, Id(100));
		assert_eq!(a[Id(100)], "new");
		*a.get_mut(Id(98)) = "x".into();
		let (p, q) = a.get2_mut(Id(0), Id(100));
		std::mem::swap(p, q);
		assert_eq!(a[Id(0)], "new");
		// Second sweep: drop 0..50, keep 50.. live ones and the new one.
		let mut live = vec![0u64; 2];
		for i in 50..101 {
			live[i / 64] |= 1 << (i % 64);
		}
		assert_eq!(a.sweep(&live, false), 25);
		assert_eq!(a[Id(98)], "x");
		assert_eq!(a[Id(100)], "v0");
		assert!(a.try_get(Id(51)).is_none());
		assert!(a.try_get(Id(0)).is_none());
		assert!(std::panic::catch_unwind(|| a[Id(2)].len()).is_err());
	}

	#[test]
	fn arena_sweep_audit_and_gen() {
		let mut a: Arena<Id, u64> = Arena::new();
		for i in 0..10 {
			a.alloc(i);
		}
		assert_eq!(a.sweep(&[0b1], true), 9);
		assert_eq!(a[Id(0)], 0);
		assert!(a.try_get(Id(5)).is_none());
		let mut g: GenArena<Id, u64> = GenArena::new();
		for i in 0..5 {
			g.alloc(i);
		}
		g.reset_keep_ids();
		for i in 0..100 {
			g.alloc(i);
		}
		assert_eq!(g.sweep(&[1 << 3, 0], false), 99);
		assert_eq!(g[Id(8)], 3);
		assert_eq!(g.alloc(7), Id(105));
		assert_eq!(g[Id(105)], 7);
		assert!(g.try_get(Id(9)).is_none());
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

#[cfg(test)]
mod chunk_arena_tests {
	//! PORTING.md 31 a M4: `ChunkArena` hands out the same IDs as `Arena` and reads back the same
	//! objects; its slack is at most one chunk.
	use super::*;

	#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
	fn m4_chunk_arena_same_ids_as_arena() {
		let n = 3 * ChunkArena::<Id, u64>::CHUNK + 17;
		let mut a: Arena<Id, u64> = Arena::new();
		let mut c: ChunkArena<Id, u64> = ChunkArena::new();
		for i in 0..n as u64 {
			let (x, y) = if i % 5 == 0 {
				(a.alloc_with(|id| id.0 as u64 * 3), c.alloc_with(|id| id.0 as u64 * 3))
			} else {
				(a.alloc(i * 3), c.alloc(i * 3))
			};
			assert_eq!(x, y);
		}
		assert_eq!(a.len(), c.len());
		assert!(a.ids().eq(c.ids()));
		for id in c.ids() {
			assert_eq!(a[id], c[id]);
			assert_eq!(c.try_get(id), Some(&(id.0 as u64 * 3)));
		}
		assert_eq!(c.try_get(Id(n as u32)), None);
		// Mutation, also of two objects in different chunks and in the same chunk.
		c[Id(5)] += 1;
		assert_eq!(c[Id(5)], 16);
		for (p, q) in [(Id(1), Id(4100)), (Id(9000), Id(2)), (Id(10), Id(20)), (Id(30), Id(3))] {
			let (x, y) = c.get2_mut(p, q);
			std::mem::swap(x, y);
			let (x, y) = a.get2_mut(p, q);
			std::mem::swap(x, y);
			assert_eq!((a[p], a[q]), (c[p], c[q]));
		}
		// Slack: at most one chunk (the last one), never half the arena.
		assert!(c.capacity() - c.len() < ChunkArena::<Id, u64>::CHUNK);
	}

	#[test]
	fn m4_chunk_arena_small_stays_small() {
		let mut c: ChunkArena<Id, u64> = ChunkArena::new();
		assert!(c.is_empty());
		c.alloc(1);
		assert!(c.capacity() < 16);
	}
}
