//! `java.util.ArrayList` with Java's fail-fast iteration.
//!
//! Java for-each over a list that the loop body (or anything it calls) may modify is ported as:
//! ```ignore
//! let mut it = ArrayListItr::new(list!(cx));
//! while it.has_next(list!(cx)) {
//!     let e = it.next(list!(cx)); // throws ConcurrentModificationException like Java
//!     ... body, may mutate the list through cx ...
//! }
//! ```
//! where `list!(cx)` re-reads the list from its owner every time (never hold a `&JList` across
//! calls). Loops over a local list the body never touches may use plain `for e in list.iter()`.
//!
//! `Collections.emptyList()` / `Collections.singletonList(e)` / `Collections.unmodifiableList` →
//! `JList::empty_list()` / `JList::singleton_list(e)` / `JList::unmodifiable(..)`: mutators throw
//! `UnsupportedOperationException` exactly where the JDK's do (see each method).

use std::marker::PhantomData;
use std::mem::{ManuallyDrop, MaybeUninit};
use std::ops::Deref;
use std::ptr::NonNull;

use super::exceptions::{
	throw, JavaThrowable, CONCURRENT_MODIFICATION_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION, NO_SUCH_ELEMENT_EXCEPTION,
	UNSUPPORTED_OPERATION_EXCEPTION,
};

/// `ArrayList.rangeCheckForAdd` (`add(int, E)`, JDK 25): checked before `modCount++`, message
/// `Index: I, Size: L`. A negative Java index arrives as `i as usize` and prints signed.
fn range_check_for_add(i: usize, len: usize) {
	if i > len {
		throw(JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, format!("Index: {}, Size: {}", i as isize, len)));
	}
}

/// `Objects.checkIndex(index, size)` (`ArrayList.remove(int)` / `get` / `set`, JDK 25): message
/// `Index I out of bounds for length L`. A negative Java index arrives as `i as usize`.
fn check_index(i: usize, len: usize) {
	if i >= len {
		throw(JavaThrowable::new(
			&INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Index {} out of bounds for length {}", i as isize, len),
		));
	}
}

/// Which JDK list class this is; decides which mutators throw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
	ArrayList,
	/// `Collections.emptyList()` (`EmptyList`).
	Empty,
	/// `Collections.singletonList(e)` (`SingletonList`).
	Singleton,
	/// `Collections.unmodifiableList(..)` / `List.of` / `stream().toList()`: every mutator throws
	/// `UnsupportedOperationException`, as in all three JDK classes. Their `get` messages differ
	/// (see `java_get`).
	Unmodifiable,
}

/// Element storage: the buffer pointer of a heap `Vec<T>`, or (PORTING.md §35 R1) up to
/// `JList::<T>::INLINE` elements stored in these 8 bytes, so a short list of 4 B IDs allocates
/// nothing.
union Store<T> {
	heap: NonNull<T>,
	inline: MaybeUninit<u64>,
}

/// Layout (not Java; PORTING.md 26 B6, §35 R1): the elements are either the raw parts of a
/// `Vec<T>` (buffer pointer plus `u32` length and capacity) or, while they fit, stored inline in
/// the pointer slot, so a list is 24 B and short lists own no heap block. Capacity is not
/// observable in Java (`ArrayList` exposes none), so where the elements live changes nothing a
/// caller sees. Mutations of a heap list go through `with_vec`, which lends the buffer out as the
/// `Vec` it is and stores its parts back afterwards (also when the operation unwinds), so growth,
/// order and panic behavior are `Vec`'s; inline lists have direct paths with the same results.
/// A heap list never moves back inline while it is mutated (as `Vec` never shrinks); copies and
/// conversions (`clone`, `From<Vec>`, `rekind`) store short lists inline.
pub struct JList<T> {
	store: Store<T>,
	len: u32,
	/// Heap capacity; unused while `inline`.
	cap: u32,
	mod_count: u32,
	kind: Kind,
	inline: bool,
	_own: PhantomData<T>,
}

const _: () = assert!(std::mem::size_of::<JList<u32>>() == 24);
const _: () = assert!(std::mem::size_of::<JList<u64>>() == 24);

// The list owns its elements, as `Vec<T>` does.
unsafe impl<T: Send> Send for JList<T> {}
unsafe impl<T: Sync> Sync for JList<T> {}

/// Writes the `Vec` lent out by `JList::with_vec` back into the list, also on unwind.
struct VecLoan<'a, T> {
	list: &'a mut JList<T>,
	v: ManuallyDrop<Vec<T>>,
}

impl<T> Drop for VecLoan<'_, T> {
	fn drop(&mut self) {
		let list = &mut *self.list;
		let v = &mut *self.v;
		if list.inline && v.len() <= JList::<T>::INLINE {
			// Lent from an inline list and still fits: move the elements back, free the buffer.
			let n = v.len();
			// SAFETY: `n <= INLINE` elements fit the inline slot; the vec gives up ownership
			// (`set_len(0)`) before its buffer is freed, so every element is owned once.
			unsafe {
				std::ptr::copy_nonoverlapping(v.as_ptr(), list.inline_ptr_mut(), n);
				v.set_len(0);
				ManuallyDrop::drop(&mut self.v);
			}
			list.len = n as u32;
			return;
		}
		// Check both counts before writing anything: a half-written list would keep a freed
		// buffer (use after free / double free). There is no valid state to restore, so abort.
		let (Ok(len), Ok(cap)) = (u32::try_from(v.len()), u32::try_from(v.capacity())) else {
			std::process::abort()
		};
		list.store = Store { heap: NonNull::new(v.as_mut_ptr()).expect("Vec buffer is non-null") };
		list.len = len;
		list.cap = cap;
		list.inline = false;
	}
}

impl<T> JList<T> {
	/// How many elements fit the inline slot (0: always on the heap).
	const INLINE: usize = if std::mem::size_of::<T>() <= 8 && std::mem::align_of::<T>() <= 8 {
		8 / std::mem::size_of::<T>()
	} else {
		0
	};

	#[inline]
	fn inline_empty(mod_count: u32, kind: Kind) -> Self {
		const { assert!(std::mem::size_of::<T>() != 0, "JList of a zero-sized type") };
		JList {
			store: Store { inline: MaybeUninit::uninit() },
			len: 0,
			cap: 0,
			mod_count,
			kind,
			inline: true,
			_own: PhantomData,
		}
	}

	/// The elements of `items` as a heap list (its buffer is kept).
	#[inline]
	fn from_heap(items: Vec<T>, mod_count: u32, kind: Kind) -> Self {
		const { assert!(std::mem::size_of::<T>() != 0, "JList of a zero-sized type") };
		let len = u32::try_from(items.len()).expect("JList length overflow");
		let cap = u32::try_from(items.capacity()).expect("JList capacity overflow");
		let mut v = ManuallyDrop::new(items);
		JList {
			store: Store { heap: NonNull::new(v.as_mut_ptr()).expect("Vec buffer is non-null") },
			len,
			cap,
			mod_count,
			kind,
			inline: false,
			_own: PhantomData,
		}
	}

	/// The elements of `items`: inline when they fit (the buffer is freed), else on the heap.
	#[inline]
	fn from_parts(mut items: Vec<T>, mod_count: u32, kind: Kind) -> Self {
		let n = items.len();
		if Self::INLINE == 0 || n > Self::INLINE {
			return Self::from_heap(items, mod_count, kind);
		}
		let mut l = Self::inline_empty(mod_count, kind);
		// SAFETY: `n <= INLINE` elements fit; the vec gives up ownership before it is dropped.
		unsafe {
			std::ptr::copy_nonoverlapping(items.as_ptr(), l.inline_ptr_mut(), n);
			items.set_len(0);
		}
		l.len = n as u32;
		l
	}

	#[inline(always)]
	fn inline_ptr(&self) -> *const T {
		(&raw const self.store).cast::<T>()
	}

	#[inline(always)]
	fn inline_ptr_mut(&mut self) -> *mut T {
		(&raw mut self.store).cast::<T>()
	}

	#[inline(always)]
	fn data_ptr(&self) -> *const T {
		if self.inline {
			self.inline_ptr()
		} else {
			// SAFETY: a heap list stores its buffer pointer.
			unsafe { self.store.heap.as_ptr() }
		}
	}

	#[inline(always)]
	fn slice(&self) -> &[T] {
		// SAFETY: the first `len` elements at `data_ptr` are initialized and owned by this list
		// (inline slot, or the buffer of a `Vec<T>`).
		unsafe { std::slice::from_raw_parts(self.data_ptr(), self.len as usize) }
	}

	#[inline(always)]
	fn data_mut_ptr(&mut self) -> *mut T {
		if self.inline {
			self.inline_ptr_mut()
		} else {
			// SAFETY: a heap list stores its buffer pointer.
			unsafe { self.store.heap.as_ptr() }
		}
	}

	/// Slots available without growing: the inline slots, or the heap buffer's capacity.
	#[inline(always)]
	fn capacity(&self) -> usize {
		if self.inline {
			Self::INLINE
		} else {
			self.cap as usize
		}
	}

	#[inline(always)]
	fn slice_mut(&mut self) -> &mut [T] {
		let p = self.data_mut_ptr();
		// SAFETY: as `slice`; `&mut self` makes the borrow unique.
		unsafe { std::slice::from_raw_parts_mut(p, self.len as usize) }
	}

	/// Growth for `push` / `insert` on a full list: spill an inline list, then let `Vec` grow.
	#[cold]
	#[inline(never)]
	fn grow_one(&mut self) {
		if self.inline {
			self.spill(1);
		} else {
			self.with_vec(|v| v.reserve(1));
		}
	}

	/// Moves inline elements to a heap buffer with room for `additional` more.
	#[cold]
	fn spill(&mut self, additional: usize) {
		debug_assert!(self.inline);
		let n = self.len as usize;
		let mut v: Vec<T> = Vec::with_capacity((n * 2).max(n + additional).max(4));
		// SAFETY: the `n` inline elements move into the new buffer; the list then points there.
		unsafe {
			std::ptr::copy_nonoverlapping(self.inline_ptr(), v.as_mut_ptr(), n);
			v.set_len(n);
		}
		let mut v = ManuallyDrop::new(v);
		self.cap = u32::try_from(v.capacity()).expect("JList capacity overflow");
		self.store = Store { heap: NonNull::new(v.as_mut_ptr()).expect("Vec buffer is non-null") };
		self.inline = false;
	}

	/// Appends `e` (no checks, no `modCount`). Growth is `Vec::reserve(1)`, as `Vec::push`.
	#[inline]
	fn push(&mut self, e: T) {
		let n = self.len as usize;
		if n == self.capacity() {
			self.grow_one();
		}
		// SAFETY: `n < capacity`: slot `n` is allocated (inline or heap) and not initialized.
		unsafe { self.data_mut_ptr().add(n).write(e) };
		self.len += 1;
	}

	/// Runs `f` on the elements as a `Vec`: a heap list lends its own buffer; an inline list lends
	/// a temporary one and takes the elements back inline afterwards if they still fit.
	#[inline]
	fn with_vec<R>(&mut self, f: impl FnOnce(&mut Vec<T>) -> R) -> R {
		let v = if self.inline {
			let n = self.len as usize;
			let mut v = Vec::with_capacity(n);
			// SAFETY: the inline elements move to the vec; `len = 0` until `VecLoan` stores
			// them back, so they are owned once also on unwind.
			unsafe {
				std::ptr::copy_nonoverlapping(self.inline_ptr(), v.as_mut_ptr(), n);
				v.set_len(n);
			}
			self.len = 0;
			v
		} else {
			// SAFETY: `store.heap` / `len` / `cap` are the raw parts of a `Vec<T>` this list
			// owns. The `ManuallyDrop` never frees it; `VecLoan` stores the (possibly
			// reallocated) parts back.
			unsafe { Vec::from_raw_parts(self.store.heap.as_ptr(), self.len as usize, self.cap as usize) }
		};
		let mut loan = VecLoan { list: self, v: ManuallyDrop::new(v) };
		f(&mut loan.v)
	}

	/// Moves the elements out as a `Vec`, leaving nothing to drop.
	#[inline]
	fn take_vec(self) -> Vec<T> {
		let this = ManuallyDrop::new(self);
		if this.inline {
			let n = this.len as usize;
			let mut v = Vec::with_capacity(n);
			// SAFETY: the inline elements move to the vec; `this` is never dropped.
			unsafe {
				std::ptr::copy_nonoverlapping(this.inline_ptr(), v.as_mut_ptr(), n);
				v.set_len(n);
			}
			return v;
		}
		// SAFETY: as `with_vec`; `this` is never dropped, so the buffer is owned once.
		unsafe { Vec::from_raw_parts(this.store.heap.as_ptr(), this.len as usize, this.cap as usize) }
	}

	/// `Vec::retain` on inline elements: same calls of `keep` in the same order; if `keep`
	/// panics, the element it was called on and all later ones are kept (as `Vec::retain`).
	fn retain_inline(&mut self, mut keep: impl FnMut(&T) -> bool) {
		struct Guard<'a, T> {
			list: &'a mut JList<T>,
			n: usize,
			processed: usize,
			kept: usize,
		}
		impl<T> Drop for Guard<'_, T> {
			fn drop(&mut self) {
				let rest = self.n - self.processed;
				let p = self.list.inline_ptr_mut();
				if rest > 0 && self.kept != self.processed {
					// SAFETY: moves the unprocessed tail down over removed slots (overlap-safe).
					unsafe { std::ptr::copy(p.add(self.processed), p.add(self.kept), rest) };
				}
				self.list.len = (self.kept + rest) as u32;
			}
		}
		let n = self.len as usize;
		self.len = 0;
		let mut g = Guard { list: self, n, processed: 0, kept: 0 };
		while g.processed < g.n {
			let p = g.list.inline_ptr_mut();
			// SAFETY: slot `processed` holds an initialized element not yet moved or dropped.
			let cur = unsafe { p.add(g.processed) };
			if keep(unsafe { &*cur }) {
				if g.kept != g.processed {
					// SAFETY: `kept < processed`: slot `kept` was vacated (moved or dropped).
					unsafe { std::ptr::copy_nonoverlapping(cur, p.add(g.kept), 1) };
				}
				g.kept += 1;
				g.processed += 1;
			} else {
				g.processed += 1;
				// SAFETY: the element is dropped once; it no longer counts as processed-kept.
				unsafe { std::ptr::drop_in_place(cur) };
			}
		}
	}
}

impl<T> Drop for JList<T> {
	fn drop(&mut self) {
		if self.inline {
			// SAFETY: the first `len` inline slots are initialized and dropped once, here.
			unsafe { std::ptr::drop_in_place(self.slice_mut() as *mut [T]) };
		} else {
			// SAFETY: as `with_vec`; the parts are dropped once, here.
			drop(unsafe { Vec::from_raw_parts(self.store.heap.as_ptr(), self.len as usize, self.cap as usize) });
		}
	}
}

impl<T: Clone> JList<T> {
	/// Copies of `s` as a list of class `kind`: inline when they fit, so no buffer is allocated.
	fn copied(s: &[T], mod_count: u32, kind: Kind) -> Self {
		if Self::INLINE > 0 && s.len() <= Self::INLINE {
			let mut l = Self::inline_empty(mod_count, kind);
			for e in s {
				l.push(e.clone());
			}
			return l;
		}
		JList::from_heap(s.to_vec(), mod_count, kind)
	}

	/// `new ArrayList<>(c)` of a borrowed list (same as `JList::from(s.to_vec())`, without a
	/// temporary buffer for a short list; PORTING.md §35 R1).
	pub fn from_slice(s: &[T]) -> Self {
		Self::copied(s, 0, Kind::ArrayList)
	}
}

impl<T: Clone> Clone for JList<T> {
	fn clone(&self) -> Self {
		Self::copied(self.slice(), self.mod_count, self.kind)
	}
}

impl<T: std::fmt::Debug> std::fmt::Debug for JList<T> {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("JList")
			.field("items", &self.slice())
			.field("mod_count", &self.mod_count)
			.field("kind", &self.kind)
			.finish()
	}
}

/// `List.equals`: same elements in order; the list class and modCount don't matter.
impl<T: PartialEq> PartialEq for JList<T> {
	fn eq(&self, other: &Self) -> bool {
		self.slice() == other.slice()
	}
}

impl<T: Eq> Eq for JList<T> {}

impl<T> Default for JList<T> {
	fn default() -> Self {
		JList::from_parts(Vec::new(), 0, Kind::ArrayList)
	}
}

impl<T> From<Vec<T>> for JList<T> {
	fn from(items: Vec<T>) -> Self {
		JList::from_parts(items, 0, Kind::ArrayList)
	}
}

fn unsupported() -> ! {
	throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
}

/// Read access is plain slice access (`get`, `len`, `iter`, `contains` by `==`).
impl<T> Deref for JList<T> {
	type Target = [T];
	fn deref(&self) -> &[T] {
		self.slice()
	}
}

impl<T> JList<T> {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn with_capacity(cap: usize) -> Self {
		if cap <= Self::INLINE {
			return JList::from_parts(Vec::new(), 0, Kind::ArrayList);
		}
		JList::from_heap(Vec::with_capacity(cap), 0, Kind::ArrayList)
	}

	/// `Collections.emptyList()`.
	pub fn empty_list() -> Self {
		JList::from_parts(Vec::new(), 0, Kind::Empty)
	}

	/// `Collections.singletonList(e)`.
	pub fn singleton_list(e: T) -> Self {
		let mut l = JList::from_parts(Vec::new(), 0, Kind::Singleton);
		l.push(e);
		l
	}

	/// `Collections.unmodifiableList(list)` / `List.of(..)` / `stream().toList()`: an unmodifiable
	/// copy. (Java's `unmodifiableList` is a view; if a caller relies on seeing later changes of the
	/// source, keep the source behind `Shared` and report it.)
	pub fn unmodifiable(items: impl Into<Vec<T>>) -> Self {
		JList::from_parts(items.into(), 0, Kind::Unmodifiable)
	}

	/// Not Java (PORTING.md §35 R1): this list's elements as a new list of another class, as
	/// `Collections.singletonList(list.get(0))` (`singleton`, needs exactly one element) or an
	/// unmodifiable copy (`!singleton`) with a fresh `modCount`, without copying them through a
	/// `Vec`. Short heap lists move inline.
	pub fn rekind(self, singleton: bool) -> Self {
		if singleton {
			assert_eq!(self.len, 1, "singleton needs one element");
		}
		let kind = if singleton { Kind::Singleton } else { Kind::Unmodifiable };
		if self.inline || Self::INLINE == 0 || self.len as usize > Self::INLINE {
			let mut l = self;
			l.kind = kind;
			l.mod_count = 0;
			return l;
		}
		JList::from_parts(self.take_vec(), 0, kind)
	}

	/// True for lists whose `add` throws `UnsupportedOperationException`.
	pub fn is_immutable(&self) -> bool {
		self.kind != Kind::ArrayList
	}

	fn check_mutable(&self) {
		if self.kind != Kind::ArrayList {
			unsupported();
		}
	}

	pub fn mod_count(&self) -> u32 {
		self.mod_count
	}

	/// `add(e)`.
	#[inline]
	pub fn add(&mut self, e: T) {
		self.check_mutable();
		self.mod_count = self.mod_count.wrapping_add(1);
		self.push(e);
	}

	/// `add(index, e)`. The index is checked before `modCount` changes, as in `ArrayList`.
	#[inline]
	pub fn insert(&mut self, i: usize, e: T) {
		self.check_mutable();
		range_check_for_add(i, self.slice().len());
		self.mod_count = self.mod_count.wrapping_add(1);
		let n = self.len as usize;
		if n == self.capacity() {
			self.grow_one();
		}
		let p = self.data_mut_ptr();
		// SAFETY: `i <= n < capacity`: shift `[i, n)` up one slot, then fill slot `i`.
		unsafe {
			std::ptr::copy(p.add(i), p.add(i + 1), n - i);
			p.add(i).write(e);
		}
		self.len += 1;
	}

	/// `remove(int index)`. The index is checked before `modCount` changes, as in `ArrayList`.
	#[inline]
	pub fn remove_at(&mut self, i: usize) -> T {
		self.check_mutable();
		check_index(i, self.slice().len());
		self.mod_count = self.mod_count.wrapping_add(1);
		let n = self.len as usize;
		let p = self.data_mut_ptr();
		// SAFETY: `i < n`: move element `i` out, shift `(i, n)` down one slot (as `Vec::remove`,
		// which never reallocates).
		let e = unsafe {
			let e = p.add(i).read();
			std::ptr::copy(p.add(i + 1), p.add(i), n - i - 1);
			e
		};
		self.len -= 1;
		e
	}

	/// `get(int index)` with the JDK's check and message for this list class (JDK 25):
	/// `ArrayList` and `Collections.unmodifiableList(arrayList)` `IndexOutOfBoundsException: Index
	/// I out of bounds for length L` (`Objects.checkIndex`), `Collections.emptyList()` `Index: I`,
	/// `Collections.singletonList` `Index: I, Size: 1`. Plain `list[i]` indexing gives only the
	/// first form, and a negative index only through the panic mapping.
	/// Not distinguished: `Kind::Unmodifiable` also stands for `List.of` / `stream().toList()`,
	/// whose `get` differs (checked on JDK 25: `List.of` with 1 or 2 elements `Index: I Size: N`,
	/// other `List.of` sizes and every `toList()` `ArrayIndexOutOfBoundsException: Index I out of
	/// bounds for length L`); this gives the `unmodifiableList` form for all of them.
	#[inline]
	pub fn java_get(&self, i: i32) -> &T {
		let s = self.slice();
		if i >= 0 && (i as usize) < s.len() {
			return &s[i as usize];
		}
		let msg = match self.kind {
			Kind::Empty => format!("Index: {}", i),
			Kind::Singleton => format!("Index: {}, Size: 1", i),
			Kind::ArrayList | Kind::Unmodifiable => format!("Index {} out of bounds for length {}", i, s.len()),
		};
		throw(JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, msg))
	}

	/// `remove(Object)` with Java `equals` given as `eq`: removes the first match. `emptyList` /
	/// `singletonList` throw only when a match is found (`AbstractCollection.remove`); unmodifiable
	/// lists always throw.
	pub fn remove_first(&mut self, mut eq: impl FnMut(&T) -> bool) -> bool {
		if self.kind == Kind::Unmodifiable {
			unsupported();
		}
		match self.slice().iter().position(&mut eq) {
			Some(i) => {
				self.remove_at(i);
				true
			}
			None => false,
		}
	}

	/// `removeIf`: bumps modCount only if something was removed (ArrayList.removeIf).
	/// `emptyList` returns false; other immutable lists throw (`SingletonList.removeIf` always,
	/// unmodifiable lists always).
	pub fn remove_if(&mut self, mut pred: impl FnMut(&T) -> bool) -> bool {
		match self.kind {
			Kind::ArrayList => {}
			Kind::Empty => return false,
			Kind::Singleton | Kind::Unmodifiable => unsupported(),
		}
		let before = self.len;
		if self.inline {
			self.retain_inline(|e| !pred(e));
		} else {
			self.with_vec(|v| v.retain(|e| !pred(e)));
		}
		let removed = self.len != before;
		if removed {
			self.mod_count = self.mod_count.wrapping_add(1);
		}
		removed
	}

	/// `set(i, e)`: not a structural modification.
	pub fn set(&mut self, i: usize, e: T) -> T {
		self.check_mutable();
		std::mem::replace(&mut self.slice_mut()[i], e)
	}

	/// Not Java (PORTING.md §32 D1): the elements in place, with no immutability check and no
	/// `modCount` change. Only for replacing parts of an element with equal values (string dedup),
	/// which no Java list operation can observe.
	pub fn elements_in_place(&mut self) -> &mut [T] {
		self.slice_mut()
	}

	/// Mutable element access (stands for `set(i, ..)`), so immutable lists throw.
	pub fn get_mut(&mut self, i: usize) -> &mut T {
		self.check_mutable();
		&mut self.slice_mut()[i]
	}

	/// `clear()`: `emptyList` ignores it (`AbstractList.removeRange(0, 0)`); other immutable lists throw.
	pub fn clear(&mut self) {
		match self.kind {
			Kind::ArrayList => {}
			Kind::Empty => return,
			Kind::Singleton | Kind::Unmodifiable => unsupported(),
		}
		self.mod_count = self.mod_count.wrapping_add(1);
		if self.inline {
			let n = self.len as usize;
			self.len = 0;
			let p = self.inline_ptr_mut();
			// SAFETY: the `n` elements are no longer counted (`len = 0`) and are dropped once.
			unsafe { std::ptr::drop_in_place(std::ptr::slice_from_raw_parts_mut(p, n)) };
			return;
		}
		self.with_vec(|v| v.clear());
	}

	/// `addAll(c)`: immutable lists throw only if `c` is non-empty (`AbstractCollection.addAll`) —
	/// except unmodifiable lists, which always throw.
	pub fn add_all(&mut self, it: impl IntoIterator<Item = T>) {
		let mut it = it.into_iter().peekable();
		match self.kind {
			Kind::ArrayList => {}
			Kind::Empty | Kind::Singleton => {
				if it.peek().is_some() {
					unsupported();
				}
				return;
			}
			Kind::Unmodifiable => unsupported(),
		}
		self.mod_count = self.mod_count.wrapping_add(1);
		if self.inline {
			let (lower, _) = it.size_hint();
			if self.len as usize + lower <= Self::INLINE {
				for e in it {
					self.push(e);
				}
				return;
			}
			self.spill(lower);
		}
		self.with_vec(|v| v.extend(it));
	}

	/// `List.sort`: Java's TimSort step for step (`super::tim_sort`), so comparators that are not a
	/// total order give Java's order. `emptyList`/`singletonList` ignore it; unmodifiable lists throw.
	pub fn sort_by(&mut self, cmp: impl FnMut(&T, &T) -> std::cmp::Ordering) {
		match self.kind {
			Kind::ArrayList => {}
			Kind::Empty | Kind::Singleton => return,
			Kind::Unmodifiable => unsupported(),
		}
		self.mod_count = self.mod_count.wrapping_add(1);
		if self.len < 2 {
			// `tim_sort::sort_by` returns before comparing anything.
			return;
		}
		self.with_vec(|v| super::tim_sort::sort_by(v, cmp));
	}

	/// Move the elements out (consumes the list). For Java code that copies element references
	/// from a list it then drops, e.g. `target.addAll(source)` with an owned `source`, without a
	/// `T: Clone` bound.
	pub fn into_items(self) -> Vec<T> {
		self.take_vec()
	}
}

/// `JList` consumed element by element: a heap list iterates its `Vec`; an inline list moves its
/// elements out of the list itself, with no buffer (PORTING.md §35 R1).
pub struct IntoIter<T> {
	inner: IntoIterInner<T>,
}

enum IntoIterInner<T> {
	Heap(std::vec::IntoIter<T>),
	/// The list, with `len = 0` so it drops nothing; `[pos, end)` are the elements not yet taken.
	Inline { list: JList<T>, pos: u32, end: u32 },
}

impl<T> Iterator for IntoIter<T> {
	type Item = T;
	#[inline]
	fn next(&mut self) -> Option<T> {
		match &mut self.inner {
			IntoIterInner::Heap(it) => it.next(),
			IntoIterInner::Inline { list, pos, end } => {
				if *pos == *end {
					return None;
				}
				// SAFETY: slot `pos` holds an element not yet taken; it is read once.
				let e = unsafe { list.inline_ptr().add(*pos as usize).read() };
				*pos += 1;
				Some(e)
			}
		}
	}

	#[inline]
	fn size_hint(&self) -> (usize, Option<usize>) {
		match &self.inner {
			IntoIterInner::Heap(it) => it.size_hint(),
			IntoIterInner::Inline { pos, end, .. } => {
				let n = (*end - *pos) as usize;
				(n, Some(n))
			}
		}
	}
}

impl<T> DoubleEndedIterator for IntoIter<T> {
	#[inline]
	fn next_back(&mut self) -> Option<T> {
		match &mut self.inner {
			IntoIterInner::Heap(it) => it.next_back(),
			IntoIterInner::Inline { list, pos, end } => {
				if *pos == *end {
					return None;
				}
				*end -= 1;
				// SAFETY: slot `end` holds an element not yet taken; it is read once.
				Some(unsafe { list.inline_ptr().add(*end as usize).read() })
			}
		}
	}
}

impl<T> ExactSizeIterator for IntoIter<T> {}

impl<T> Drop for IntoIter<T> {
	fn drop(&mut self) {
		if let IntoIterInner::Inline { list, pos, end } = &mut self.inner {
			let p = list.inline_ptr_mut();
			let (from, n) = (*pos as usize, (*end - *pos) as usize);
			*pos = *end;
			// SAFETY: the elements not taken are dropped once; the list itself holds `len = 0`.
			unsafe { std::ptr::drop_in_place(std::ptr::slice_from_raw_parts_mut(p.add(from), n)) };
		}
	}
}

impl<T> IntoIterator for JList<T> {
	type Item = T;
	type IntoIter = IntoIter<T>;
	fn into_iter(mut self) -> Self::IntoIter {
		if self.inline {
			let end = self.len;
			self.len = 0;
			return IntoIter { inner: IntoIterInner::Inline { list: self, pos: 0, end } };
		}
		IntoIter { inner: IntoIterInner::Heap(self.take_vec().into_iter()) }
	}
}

impl<'a, T> IntoIterator for &'a JList<T> {
	type Item = &'a T;
	type IntoIter = std::slice::Iter<'a, T>;
	fn into_iter(self) -> Self::IntoIter {
		self.slice().iter()
	}
}

/// The `_mut` twin of a getter that returns either the live field or a fresh list depending on the
/// subclass (`IRegion.getSubBlocks`; PORTING.md resolved question 12). Hold it for one Java
/// statement only. Reads go through `Deref<Target = [T]>`.
#[derive(Debug)]
pub enum ListMut<'a, T> {
	/// Java returns the field itself: mutations land in the owner.
	Live(&'a mut Vec<T>),
	/// Java returns `new ArrayList<>(..)`: mutations land in the temporary and are dropped.
	Fresh(Vec<T>),
	/// Java returns `Collections.unmodifiableList(..)`: every mutator throws
	/// `UnsupportedOperationException` unconditionally, even when it would change nothing
	/// (JDK `UnmodifiableCollection` / `UnmodifiableList`).
	Unmodifiable(Vec<T>),
}

impl<T> Deref for ListMut<'_, T> {
	type Target = [T];
	fn deref(&self) -> &[T] {
		match self {
			ListMut::Live(v) => v,
			ListMut::Fresh(v) | ListMut::Unmodifiable(v) => v,
		}
	}
}

impl<T> ListMut<'_, T> {
	/// The backing vec for a mutator; `Unmodifiable` throws.
	fn vec_mut(&mut self) -> &mut Vec<T> {
		match self {
			ListMut::Live(v) => v,
			ListMut::Fresh(v) => v,
			ListMut::Unmodifiable(_) => unsupported(),
		}
	}

	/// `add(e)`.
	pub fn add(&mut self, e: T) {
		self.vec_mut().push(e);
	}

	/// `add(index, e)`: `ArrayList.rangeCheckForAdd` message.
	pub fn insert(&mut self, i: usize, e: T) {
		let v = self.vec_mut();
		range_check_for_add(i, v.len());
		v.insert(i, e);
	}

	/// `set(i, e)`: returns the previous element.
	pub fn set(&mut self, i: usize, e: T) -> T {
		std::mem::replace(&mut self.vec_mut()[i], e)
	}

	/// `remove(int index)`: `Objects.checkIndex` message.
	pub fn remove_at(&mut self, i: usize) -> T {
		let v = self.vec_mut();
		check_index(i, v.len());
		v.remove(i)
	}

	/// `remove(Object)` with Java `equals` given as `eq`: removes the first match.
	pub fn remove_first(&mut self, eq: impl FnMut(&T) -> bool) -> bool {
		let v = self.vec_mut();
		match v.iter().position(eq) {
			Some(i) => {
				v.remove(i);
				true
			}
			None => false,
		}
	}

	/// `removeIf(pred)`: true if anything was removed.
	pub fn remove_if(&mut self, mut pred: impl FnMut(&T) -> bool) -> bool {
		let v = self.vec_mut();
		let before = v.len();
		v.retain(|e| !pred(e));
		v.len() != before
	}

	/// `addAll(c)`.
	pub fn add_all(&mut self, it: impl IntoIterator<Item = T>) {
		self.vec_mut().extend(it);
	}

	/// `clear()`.
	pub fn clear(&mut self) {
		self.vec_mut().clear();
	}
}

/// `ArrayList.Itr`: `hasNext` is `cursor != size`; `next` checks modCount first.
#[derive(Clone, Copy, Debug)]
pub struct ArrayListItr {
	cursor: usize,
	expected_mod_count: u32,
}

impl ArrayListItr {
	pub fn new<T>(list: &JList<T>) -> Self {
		ArrayListItr { cursor: 0, expected_mod_count: list.mod_count }
	}

	pub fn has_next<T>(&self, list: &JList<T>) -> bool {
		self.cursor != list.len as usize
	}

	pub fn next<T: Clone>(&mut self, list: &JList<T>) -> T {
		if list.mod_count != self.expected_mod_count {
			throw(JavaThrowable::without_message(&CONCURRENT_MODIFICATION_EXCEPTION));
		}
		if self.cursor >= list.len as usize {
			throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION));
		}
		let e = list.slice()[self.cursor].clone();
		self.cursor += 1;
		e
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::exceptions::java_try;

	fn ioobe(f: impl FnOnce()) -> String {
		let e = java_try(|| {
			f();
			Ok(())
		})
		.unwrap_err();
		assert!(e.is_instance_of(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		e.get_message().unwrap().to_string()
	}

	/// Messages printed by JDK 25 (`new ArrayList<>(List.of(1)).get(-1)`, `emptyList().get(-1)`,
	/// `singletonList(1).get(1)`, `new ArrayList<>().add(3, 1)`, `remove(3)`).
	#[test]
	fn index_messages_like_jdk() {
		crate::java::exceptions::install_panic_hook();
		let l: JList<i32> = vec![1].into();
		assert_eq!(*l.java_get(0), 1);
		assert_eq!(ioobe(|| { l.java_get(-1); }), "Index -1 out of bounds for length 1");
		assert_eq!(ioobe(|| { l.java_get(1); }), "Index 1 out of bounds for length 1");
		let e: JList<i32> = JList::empty_list();
		assert_eq!(ioobe(|| { e.java_get(0); }), "Index: 0");
		assert_eq!(ioobe(|| { e.java_get(-1); }), "Index: -1");
		let s: JList<i32> = JList::singleton_list(1);
		assert_eq!(ioobe(|| { s.java_get(1); }), "Index: 1, Size: 1");

		// A failed add(int, E) / remove(int) leaves modCount unchanged (checked first).
		let mut a: JList<i32> = JList::new();
		let mc = a.mod_count();
		assert_eq!(ioobe(|| a.insert(3, 1)), "Index: 3, Size: 0");
		assert_eq!(ioobe(|| a.insert(-1i32 as usize, 1)), "Index: -1, Size: 0");
		assert_eq!(ioobe(|| { a.remove_at(3); }), "Index 3 out of bounds for length 0");
		assert_eq!(a.mod_count(), mc);
	}

	#[test]
	fn fail_fast_like_java() {
		crate::java::exceptions::install_panic_hook();
		// Java: list [a, b]; for-each removes the first element on the first step ->
		// cursor 1 == size 1, the loop ends silently (second element skipped).
		let mut l: JList<char> = vec!['a', 'b'].into();
		let mut seen = vec![];
		let mut it = ArrayListItr::new(&l);
		while it.has_next(&l) {
			let e = it.next(&l);
			seen.push(e);
			l.remove_first(|x| *x == e);
		}
		assert_eq!(seen, vec!['a']);

		// Java: [a, b, c] with the same body -> ConcurrentModificationException on the 2nd next().
		let mut l: JList<char> = vec!['a', 'b', 'c'].into();
		let r = java_try(|| {
			let mut it = ArrayListItr::new(&l);
			while it.has_next(&l) {
				let e = it.next(&l);
				l.remove_first(|x| *x == e);
			}
			Ok(())
		});
		assert_eq!(r.unwrap_err().class.simple_name(), "ConcurrentModificationException");
	}

	/// Expected results verified on JDK 25.
	#[test]
	fn immutable_lists_like_jdk() {
		crate::java::exceptions::install_panic_hook();
		let uoe = |f: &mut dyn FnMut()| {
			let r = java_try(|| {
				f();
				Ok(())
			});
			r.err().map(|e| e.class.simple_name())
		};
		let mut e: JList<i32> = JList::empty_list();
		assert_eq!(uoe(&mut || e.add(1)), Some("UnsupportedOperationException"));
		assert!(!e.remove_if(|_| true));
		e.clear();
		e.add_all(Vec::new());
		assert!(!e.remove_first(|_| true));
		let mut s = JList::singleton_list(7);
		assert_eq!(uoe(&mut || s.clear()), Some("UnsupportedOperationException"));
		assert_eq!(uoe(&mut || { s.remove_if(|_| false); }), Some("UnsupportedOperationException"));
		assert!(!s.remove_first(|x| *x == 8));
		assert_eq!(uoe(&mut || { s.remove_first(|x| *x == 7); }), Some("UnsupportedOperationException"));
		s.sort_by(|a, b| a.cmp(b));
		s.add_all(Vec::new());
		// verified on JDK 25 (Collections.unmodifiableList): these all throw
		let mut u = JList::unmodifiable(vec![1]);
		assert_eq!(uoe(&mut || { u.remove_first(|x| *x == 9); }), Some("UnsupportedOperationException"));
		assert_eq!(uoe(&mut || u.add_all(Vec::new())), Some("UnsupportedOperationException"));
		assert_eq!(uoe(&mut || u.sort_by(|a, b| a.cmp(b))), Some("UnsupportedOperationException"));
		let mut u0: JList<i32> = JList::unmodifiable(vec![]);
		assert_eq!(uoe(&mut || u0.clear()), Some("UnsupportedOperationException"));
		// List.equals ignores the list class and modCount
		let mut a: JList<i32> = JList::new();
		a.add(7);
		a.add(8);
		a.remove_at(1);
		assert_eq!(a, JList::singleton_list(7));
	}

	#[test]
	fn list_mut_kinds() {
		crate::java::exceptions::install_panic_hook();
		// Live: Java returns the field, the owner sees the change.
		let mut owner = vec![1, 2, 3];
		{
			let mut l = ListMut::Live(&mut owner);
			l.add(4);
			assert!(l.remove_first(|&e| e == 1));
			assert_eq!(l.set(0, 9), 2);
			l.insert(0, 0);
			assert_eq!(l.remove_at(0), 0);
			assert!(l.remove_if(|&e| e == 3));
			l.add_all([5, 6]);
			assert_eq!(l.len(), 4);
		}
		assert_eq!(owner, vec![9, 4, 5, 6]);
		{
			ListMut::Live(&mut owner).clear();
		}
		assert!(owner.is_empty());
		// Fresh: Java's `new ArrayList<>(..)`, mutations are dropped with the temporary.
		let src = vec![1, 2];
		let mut f = ListMut::Fresh(src.clone());
		f.add(3);
		assert_eq!(&*f, &[1, 2, 3]);
		assert_eq!(src, vec![1, 2]);
		// Unmodifiable: every mutator throws, even a no-op (JDK UnmodifiableCollection).
		let uoe = |r: crate::java::exceptions::JResult<()>| {
			assert!(r.unwrap_err().is_instance_of(&UNSUPPORTED_OPERATION_EXCEPTION));
		};
		uoe(java_try(|| {
			ListMut::Unmodifiable(vec![1]).add(2);
			Ok(())
		}));
		uoe(java_try(|| {
			ListMut::<i32>::Unmodifiable(vec![]).clear();
			Ok(())
		}));
		uoe(java_try(|| {
			ListMut::Unmodifiable(vec![1]).remove_if(|_| false);
			Ok(())
		}));
		uoe(java_try(|| {
			ListMut::Unmodifiable(vec![1]).remove_first(|&e| e == 7);
			Ok(())
		}));
		uoe(java_try(|| {
			ListMut::<i32>::Unmodifiable(vec![]).add_all([]);
			Ok(())
		}));
		let u = ListMut::Unmodifiable(vec![1, 2]);
		assert_eq!(u.len(), 2);
	}
}

/// PORTING.md §35 R1: `JList` with inline short lists against the former heap-only
/// implementation (`list_ref`, kept verbatim): random operation sequences on lists that cross
/// the inline boundary give the same elements, `modCount`, list class, exceptions and drops after
/// every step, for element types with 8, 2, 1 and 0 inline slots.
#[cfg(test)]
mod r1_tests {
	use super::super::list_ref::JList as Old;
	use super::JList;
	use crate::java::exceptions::{java_try, throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION};
	use std::cell::Cell;
	use std::fmt::Debug;

	thread_local! {
		static LIVE: Cell<i64> = const { Cell::new(0) };
	}

	/// 4 B element that counts live instances (catches leaks and double drops).
	#[derive(Debug, PartialEq)]
	struct D(u32);
	impl D {
		fn new(v: u32) -> D {
			LIVE.with(|c| c.set(c.get() + 1));
			D(v)
		}
	}
	impl Clone for D {
		fn clone(&self) -> D {
			D::new(self.0)
		}
	}
	impl Drop for D {
		fn drop(&mut self) {
			LIVE.with(|c| c.set(c.get() - 1));
		}
	}

	trait Elem: Clone + Debug + PartialEq {
		fn mk(v: u64) -> Self;
		fn key(&self) -> u64;
	}
	impl Elem for u8 {
		fn mk(v: u64) -> Self {
			v as u8
		}
		fn key(&self) -> u64 {
			*self as u64
		}
	}
	impl Elem for u32 {
		fn mk(v: u64) -> Self {
			v as u32
		}
		fn key(&self) -> u64 {
			*self as u64
		}
	}
	impl Elem for u64 {
		fn mk(v: u64) -> Self {
			v
		}
		fn key(&self) -> u64 {
			*self
		}
	}
	impl Elem for [u32; 3] {
		fn mk(v: u64) -> Self {
			[v as u32, 1, 2]
		}
		fn key(&self) -> u64 {
			self[0] as u64
		}
	}
	impl Elem for D {
		fn mk(v: u64) -> Self {
			D::new(v as u32)
		}
		fn key(&self) -> u64 {
			self.0 as u64
		}
	}
	impl Elem for std::rc::Rc<u32> {
		fn mk(v: u64) -> Self {
			std::rc::Rc::new(v as u32)
		}
		fn key(&self) -> u64 {
			**self as u64
		}
	}

	fn caught<R>(f: impl FnOnce() -> R) -> Result<R, String> {
		let mut out = None;
		java_try(|| {
			out = Some(f());
			Ok(())
		})
		.map_err(|e| format!("{}: {}", e.class.name, e.get_message().map(|m| m.to_string()).unwrap_or_default()))?;
		Ok(out.unwrap())
	}

	fn same<T: Elem>(n: &JList<T>, o: &Old<T>, ctx: &str) {
		assert_eq!(&n[..], &o[..], "{ctx}");
		assert_eq!(n.mod_count(), o.mod_count(), "{ctx}");
		assert_eq!(n.is_immutable(), o.is_immutable(), "{ctx}");
		assert_eq!(format!("{n:?}"), format!("{o:?}"), "{ctx}");
		if JList::<T>::INLINE > 0 && n.len() <= JList::<T>::INLINE && n.inline {
			assert!(n.cap == 0, "{ctx}");
		}
	}

	fn run<T: Elem>(seed: u64) {
		crate::java::exceptions::install_panic_hook();
		let mut x: u64 = seed;
		let mut rnd = move |m: u64| {
			x ^= x << 13;
			x ^= x >> 7;
			x ^= x << 17;
			x % m
		};
		for round in 0..2000 {
			{
				let start: Vec<u64> = (0..rnd(6)).map(|_| rnd(10)).collect();
				let mk = |v: &Vec<u64>| v.iter().map(|&k| T::mk(k)).collect::<Vec<T>>();
				let (mut n, mut o): (JList<T>, Old<T>) = match rnd(7) {
					0 => (JList::new(), Old::new()),
					1 => {
						let c = rnd(12) as usize;
						(JList::with_capacity(c), Old::with_capacity(c))
					}
					2 => (JList::empty_list(), Old::empty_list()),
					3 => (JList::singleton_list(T::mk(rnd(10))), Old::singleton_list(T::mk(0))),
					4 => (JList::unmodifiable(mk(&start)), Old::unmodifiable(mk(&start))),
					_ => (JList::from(mk(&start)), Old::from(mk(&start))),
				};
				if let Some(e) = n.first() {
					// singleton: make both hold the same element
					if o.len() == 1 && n.len() == 1 && o[0] != *e {
						o = Old::singleton_list(e.clone());
					}
				}
				same(&n, &o, &format!("round {round} start"));
				for step in 0..rnd(40) {
					let ctx = format!("round {round} step {step}");
					let len = n.len();
					let k = rnd(10);
					match rnd(16) {
						0 | 1 | 2 => {
							let rn = caught(|| n.add(T::mk(k)));
							let ro = caught(|| o.add(T::mk(k)));
							assert_eq!(rn, ro, "{ctx} add");
						}
						3 => {
							let i = rnd(len as u64 + 2) as usize;
							let rn = caught(|| n.insert(i, T::mk(k)));
							let ro = caught(|| o.insert(i, T::mk(k)));
							assert_eq!(rn, ro, "{ctx} insert");
						}
						4 => {
							let i = rnd(len as u64 + 2) as usize;
							let rn = caught(|| n.remove_at(i));
							let ro = caught(|| o.remove_at(i));
							assert_eq!(rn, ro, "{ctx} remove_at");
						}
						5 => {
							let rn = caught(|| n.remove_first(|e| e.key() == k));
							let ro = caught(|| o.remove_first(|e| e.key() == k));
							assert_eq!(rn, ro, "{ctx} remove_first");
						}
						6 => {
							// predicate that may throw part way through
							let boom = rnd(4) == 0;
							let mk_pred = |calls: &mut u32| {
								*calls += 1;
								if boom && *calls == 2 {
									throw(JavaThrowable::without_message(&ILLEGAL_STATE_EXCEPTION));
								}
							};
							let (mut cn, mut co) = (0, 0);
							let rn = caught(|| {
								n.remove_if(|e| {
									mk_pred(&mut cn);
									e.key() % 3 == k % 3
								})
							});
							let ro = caught(|| {
								o.remove_if(|e| {
									mk_pred(&mut co);
									e.key() % 3 == k % 3
								})
							});
							assert_eq!(rn, ro, "{ctx} remove_if");
							assert_eq!(cn, co, "{ctx} remove_if calls");
						}
						7 => {
							let i = rnd(len as u64 + 1) as usize;
							let rn = caught(|| n.set(i, T::mk(k)));
							let ro = caught(|| o.set(i, T::mk(k)));
							assert_eq!(rn, ro, "{ctx} set");
						}
						8 => {
							let rn = caught(|| n.clear());
							let ro = caught(|| o.clear());
							assert_eq!(rn, ro, "{ctx} clear");
						}
						9 | 10 => {
							let items: Vec<u64> = (0..rnd(5)).map(|_| rnd(10)).collect();
							let boom = rnd(5) == 0;
							let it = |items: &Vec<u64>| {
								let mut c = 0;
								let v: Vec<u64> = items.clone();
								v.into_iter().map(move |k| {
									c += 1;
									if boom && c == 2 {
										throw(JavaThrowable::without_message(&ILLEGAL_STATE_EXCEPTION));
									}
									T::mk(k)
								})
							};
							let rn = caught(|| n.add_all(it(&items)));
							let ro = caught(|| o.add_all(it(&items)));
							assert_eq!(rn, ro, "{ctx} add_all");
						}
						11 => {
							let boom = rnd(4) == 0;
							let cmp = |a: &T, b: &T, c: &mut u32| {
								*c += 1;
								if boom && *c == 2 {
									throw(JavaThrowable::without_message(&ILLEGAL_STATE_EXCEPTION));
								}
								(a.key() % 4).cmp(&(b.key() % 4))
							};
							let (mut cn, mut co) = (0, 0);
							let rn = caught(|| n.sort_by(|a, b| cmp(a, b, &mut cn)));
							let ro = caught(|| o.sort_by(|a, b| cmp(a, b, &mut co)));
							assert_eq!(rn, ro, "{ctx} sort_by");
							assert_eq!(cn, co, "{ctx} sort_by calls");
						}
						12 => {
							let i = rnd(len as u64 + 2) as i32 - 1;
							let rn = caught(|| n.java_get(i).clone());
							let ro = caught(|| o.java_get(i).clone());
							assert_eq!(rn, ro, "{ctx} java_get");
						}
						13 => {
							let (cn, co) = (n.clone(), o.clone());
							same(&cn, &co, &format!("{ctx} clone"));
							n = cn;
							o = co;
						}
						14 => {
							// Utils.lockList
							if !n.is_empty() {
								let single = n.len() == 1;
								n = std::mem::take(&mut n).rekind(single);
								let items = std::mem::take(&mut o).into_items();
								o = if single {
									Old::singleton_list(items.into_iter().next().unwrap())
								} else {
									Old::unmodifiable(items)
								};
							}
						}
						_ => {
							if rnd(4) == 0 {
								// consume part of the list from both ends, drop the rest
								let take = rnd(4) as usize;
								let back = rnd(2) == 0;
								let (mut itn, mut ito) = (std::mem::take(&mut n).into_iter(), std::mem::take(&mut o).into_iter());
								assert_eq!(itn.len(), ito.len(), "{ctx} into_iter len");
								for _ in 0..take {
									let (a, b) = if back { (itn.next_back(), ito.next_back()) } else { (itn.next(), ito.next()) };
									assert_eq!(a, b, "{ctx} into_iter");
								}
								assert_eq!(itn.size_hint(), ito.size_hint(), "{ctx} into_iter hint");
							} else if rnd(3) == 0 {
								if rnd(2) == 0 {
									let (fnew, fold) = (JList::from_slice(&n), Old::from(o.to_vec()));
									same(&fnew, &fold, &format!("{ctx} from_slice"));
								}
								let vn = std::mem::take(&mut n).into_items();
								let vo = std::mem::take(&mut o).into_items();
								assert_eq!(vn, vo, "{ctx} into_items");
								n = JList::from(vn);
								o = Old::from(vo);
							} else {
								let i = rnd(len as u64 + 1) as usize;
								let rn = caught(|| {
									*n.get_mut(i) = T::mk(k);
								});
								let ro = caught(|| {
									*o.get_mut(i) = T::mk(k);
								});
								assert_eq!(rn, ro, "{ctx} get_mut");
							}
						}
					}
					same(&n, &o, &ctx);
				}
			}
			assert_eq!(LIVE.with(|c| c.get()), 0, "round {round}: live D instances after drop");
		}
	}

	#[test]
	fn r1_layout() {
		assert_eq!(std::mem::size_of::<JList<u32>>(), 24);
		assert_eq!(std::mem::size_of::<JList<String>>(), 24);
		assert_eq!(JList::<u8>::INLINE, 8);
		assert_eq!(JList::<u32>::INLINE, 2);
		assert_eq!(JList::<u64>::INLINE, 1);
		assert_eq!(JList::<[u32; 3]>::INLINE, 0);
		assert_eq!(JList::<u128>::INLINE, 0);
	}

	#[test]
	fn r1_matches_heap_reference() {
		run::<u8>(0x9E37_79B9_7F4A_7C15);
		run::<u32>(0x1234_5678_9ABC_DEF1);
		run::<u64>(0x0F0F_1234_5555_AAAA);
		run::<[u32; 3]>(0x7777_1111_2222_3333);
		run::<D>(0x2468_ACE0_1357_9BDF);
		run::<std::rc::Rc<u32>>(0x5151_6262_7373_8484);
	}
}
