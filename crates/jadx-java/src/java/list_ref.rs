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
use std::mem::ManuallyDrop;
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

/// Layout (not Java; PORTING.md 26 B6): the elements are the raw parts of a `Vec<T>` (buffer
/// pointer plus `u32` length and capacity), so a list is 24 B instead of 32 (a `Vec` plus the
/// modCount and kind). Every mutation goes through `with_vec`, which lends the buffer out as the
/// `Vec` it is and stores its parts back afterwards (also when the operation unwinds), so growth,
/// order and panic behavior are `Vec`'s.
pub struct JList<T> {
	ptr: NonNull<T>,
	len: u32,
	cap: u32,
	mod_count: u32,
	kind: Kind,
	_own: PhantomData<T>,
}

const _: () = assert!(std::mem::size_of::<JList<u32>>() == 24);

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
		let v = &mut *self.v;
		// Check both counts before writing anything: a half-written list would keep a freed
		// buffer (use after free / double free). There is no valid state to restore, so abort.
		let (Ok(len), Ok(cap)) = (u32::try_from(v.len()), u32::try_from(v.capacity())) else {
			std::process::abort()
		};
		self.list.ptr = NonNull::new(v.as_mut_ptr()).expect("Vec buffer is non-null");
		self.list.len = len;
		self.list.cap = cap;
	}
}

impl<T> JList<T> {
	#[inline]
	fn from_parts(items: Vec<T>, mod_count: u32, kind: Kind) -> Self {
		const { assert!(std::mem::size_of::<T>() != 0, "JList of a zero-sized type") };
		let len = u32::try_from(items.len()).expect("JList length overflow");
		let cap = u32::try_from(items.capacity()).expect("JList capacity overflow");
		let mut v = ManuallyDrop::new(items);
		JList {
			len,
			cap,
			ptr: NonNull::new(v.as_mut_ptr()).expect("Vec buffer is non-null"),
			mod_count,
			kind,
			_own: PhantomData,
		}
	}

	#[inline(always)]
	fn slice(&self) -> &[T] {
		// SAFETY: `ptr` / `len` are the buffer and length of a `Vec<T>` this list owns.
		unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len as usize) }
	}

	#[inline(always)]
	fn slice_mut(&mut self) -> &mut [T] {
		// SAFETY: as `slice`; `&mut self` makes the borrow unique.
		unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len as usize) }
	}

	/// Runs `f` on the elements as the `Vec` they are stored as.
	#[inline]
	fn with_vec<R>(&mut self, f: impl FnOnce(&mut Vec<T>) -> R) -> R {
		// SAFETY: `ptr` / `len` / `cap` are the raw parts of a `Vec<T>` this list owns. The
		// `ManuallyDrop` never frees it; `VecLoan` stores the (possibly reallocated) parts back.
		let v = unsafe { Vec::from_raw_parts(self.ptr.as_ptr(), self.len as usize, self.cap as usize) };
		let mut loan = VecLoan { list: self, v: ManuallyDrop::new(v) };
		f(&mut loan.v)
	}

	/// Moves the elements out as their `Vec`, leaving nothing to drop.
	#[inline]
	fn take_vec(self) -> Vec<T> {
		let this = ManuallyDrop::new(self);
		// SAFETY: as `with_vec`; `this` is never dropped, so the buffer is owned once.
		unsafe { Vec::from_raw_parts(this.ptr.as_ptr(), this.len as usize, this.cap as usize) }
	}
}

impl<T> Drop for JList<T> {
	fn drop(&mut self) {
		// SAFETY: as `with_vec`; the parts are dropped once, here.
		drop(unsafe { Vec::from_raw_parts(self.ptr.as_ptr(), self.len as usize, self.cap as usize) });
	}
}

impl<T: Clone> Clone for JList<T> {
	fn clone(&self) -> Self {
		JList::from_parts(self.slice().to_vec(), self.mod_count, self.kind)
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
		JList::from_parts(Vec::with_capacity(cap), 0, Kind::ArrayList)
	}

	/// `Collections.emptyList()`.
	pub fn empty_list() -> Self {
		JList::from_parts(Vec::new(), 0, Kind::Empty)
	}

	/// `Collections.singletonList(e)`.
	pub fn singleton_list(e: T) -> Self {
		JList::from_parts(vec![e], 0, Kind::Singleton)
	}

	/// `Collections.unmodifiableList(list)` / `List.of(..)` / `stream().toList()`: an unmodifiable
	/// copy. (Java's `unmodifiableList` is a view; if a caller relies on seeing later changes of the
	/// source, keep the source behind `Shared` and report it.)
	pub fn unmodifiable(items: impl Into<Vec<T>>) -> Self {
		JList::from_parts(items.into(), 0, Kind::Unmodifiable)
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
	pub fn add(&mut self, e: T) {
		self.check_mutable();
		self.mod_count = self.mod_count.wrapping_add(1);
		self.with_vec(|v| v.push(e));
	}

	/// `add(index, e)`. The index is checked before `modCount` changes, as in `ArrayList`.
	pub fn insert(&mut self, i: usize, e: T) {
		self.check_mutable();
		range_check_for_add(i, self.slice().len());
		self.mod_count = self.mod_count.wrapping_add(1);
		self.with_vec(|v| v.insert(i, e));
	}

	/// `remove(int index)`. The index is checked before `modCount` changes, as in `ArrayList`.
	pub fn remove_at(&mut self, i: usize) -> T {
		self.check_mutable();
		check_index(i, self.slice().len());
		self.mod_count = self.mod_count.wrapping_add(1);
		self.with_vec(|v| v.remove(i))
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
		self.with_vec(|v| v.retain(|e| !pred(e)));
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
		self.with_vec(|v| super::tim_sort::sort_by(v, cmp));
	}

	/// Move the elements out (consumes the list). For Java code that copies element references
	/// from a list it then drops, e.g. `target.addAll(source)` with an owned `source`, without a
	/// `T: Clone` bound.
	pub fn into_items(self) -> Vec<T> {
		self.take_vec()
	}
}

impl<T> IntoIterator for JList<T> {
	type Item = T;
	type IntoIter = std::vec::IntoIter<T>;
	fn into_iter(self) -> Self::IntoIter {
		self.take_vec().into_iter()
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
