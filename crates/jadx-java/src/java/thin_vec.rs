//! Not a Java type (PORTING.md 25 L2): a vector stored as one pointer, null when empty (no
//! allocation), with its length and capacity in a header at the start of the heap block. For
//! values embedded in millions of IR objects that are almost always empty (`AttributeStorage`'s
//! attribute list): 8 B inline instead of `Vec`'s 24 B. Order and element semantics are `Vec`'s;
//! the slice API comes through `Deref`.

use std::alloc::{self, Layout};
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::ptr::{self, NonNull};

#[repr(C)]
struct Header {
	len: u32,
	cap: u32,
}

pub struct ThinVec<T> {
	ptr: Option<NonNull<Header>>,
	_t: PhantomData<T>,
}

// Same rules as `Vec<T>`: the block is uniquely owned.
unsafe impl<T: Send> Send for ThinVec<T> {}
unsafe impl<T: Sync> Sync for ThinVec<T> {}

const _: () = assert!(std::mem::size_of::<ThinVec<u64>>() == 8);

/// Not Java (PORTING.md §35 R2): the shared header of every released `ThinVec` (`released()`).
/// A live block always has `cap > 0`, so `cap == 0` marks this one; it is never written or freed.
#[repr(C, align(16))]
struct ReleasedHeader(Header);
static RELEASED: ReleasedHeader = ReleasedHeader(Header { len: 0, cap: 0 });

impl<T> Default for ThinVec<T> {
	fn default() -> Self {
		ThinVec::new()
	}
}

impl<T> ThinVec<T> {
	/// Empty, no allocation.
	pub const fn new() -> Self {
		ThinVec { ptr: None, _t: PhantomData }
	}

	/// Not Java (PORTING.md §35 R2): an empty vector marked as released (its data was freed on
	/// purpose and must not be read again). No allocation; reads see an empty slice, so owners
	/// check `is_released` first; growing it panics.
	pub fn released() -> Self {
		const { assert!(std::mem::align_of::<T>() <= 16) };
		ThinVec { ptr: Some(NonNull::from(&RELEASED.0)), _t: PhantomData }
	}

	/// Whether this is a `released()` vector.
	#[inline]
	pub fn is_released(&self) -> bool {
		match self.ptr {
			Some(p) => std::ptr::eq(p.as_ptr(), &RELEASED.0),
			None => false,
		}
	}

	/// `Vec::reserve_exact`: room for `additional` more elements, exactly.
	pub fn reserve_exact(&mut self, additional: usize) {
		let need = self.len().checked_add(additional).expect("ThinVec capacity overflow");
		if need > self.capacity() {
			self.reserve_exact_total(need);
		}
	}

	/// Moves the elements into a block of exactly `len` (none when empty). A plain `realloc` is not
	/// enough: mimalloc keeps a block in place when the new size is at least half the old one.
	pub fn shrink_exact(&mut self) {
		let len = self.len();
		if self.is_released() || self.ptr.is_none() || len == self.capacity() {
			return;
		}
		let mut exact: ThinVec<T> = ThinVec::with_capacity(len);
		unsafe {
			ptr::copy_nonoverlapping(self.data(), exact.data(), len);
			exact.set_len(len);
			self.set_len(0);
		}
		*self = exact;
	}

	/// `Vec::clear`: drops the elements, keeps the block.
	pub fn clear(&mut self) {
		let len = self.len();
		if len == 0 {
			return;
		}
		unsafe {
			self.set_len(0);
			ptr::drop_in_place(std::slice::from_raw_parts_mut(self.data(), len));
		}
	}

	/// `cap == 0`: no allocation.
	pub fn with_capacity(cap: usize) -> Self {
		let mut v = ThinVec::new();
		if cap > 0 {
			v.reserve_exact_total(cap);
		}
		v
	}

	fn layout(cap: usize) -> (Layout, usize) {
		let (l, off) = Layout::new::<Header>()
			.extend(Layout::array::<T>(cap).expect("ThinVec capacity overflow"))
			.expect("ThinVec capacity overflow");
		(l.pad_to_align(), off)
	}

	#[inline]
	fn data_offset() -> usize {
		let a = std::mem::align_of::<T>();
		(std::mem::size_of::<Header>() + a - 1) & !(a - 1)
	}

	#[inline]
	fn data(&self) -> *mut T {
		match self.ptr {
			// SAFETY: the block holds a header followed by `cap` elements at `data_offset()`.
			Some(p) => unsafe { (p.as_ptr() as *mut u8).add(Self::data_offset()) as *mut T },
			None => NonNull::dangling().as_ptr(),
		}
	}

	#[inline]
	pub fn len(&self) -> usize {
		match self.ptr {
			Some(p) => unsafe { (*p.as_ptr()).len as usize },
			None => 0,
		}
	}

	#[inline]
	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	#[inline]
	pub fn capacity(&self) -> usize {
		match self.ptr {
			Some(p) => unsafe { (*p.as_ptr()).cap as usize },
			None => 0,
		}
	}

	/// Only called with a live block.
	#[inline]
	unsafe fn set_len(&mut self, len: usize) {
		if let Some(p) = self.ptr {
			unsafe { (*p.as_ptr()).len = len as u32 };
		}
	}

	/// Grows the block to exactly `new_cap` elements (`new_cap` > current capacity).
	fn reserve_exact_total(&mut self, new_cap: usize) {
		assert!(!self.is_released(), "released ThinVec grown");
		assert!(new_cap <= u32::MAX as usize, "ThinVec capacity overflow");
		let (new_layout, _) = Self::layout(new_cap);
		let len = self.len() as u32;
		let raw = match self.ptr {
			None => unsafe { alloc::alloc(new_layout) },
			Some(p) => {
				let (old_layout, _) = Self::layout(self.capacity());
				unsafe { alloc::realloc(p.as_ptr() as *mut u8, old_layout, new_layout.size()) }
			}
		};
		let Some(p) = NonNull::new(raw as *mut Header) else {
			alloc::handle_alloc_error(new_layout)
		};
		unsafe { p.as_ptr().write(Header { len, cap: new_cap as u32 }) };
		self.ptr = Some(p);
	}

	/// `Vec::push` (amortized doubling, minimum capacity 4 as `Vec` for small elements).
	pub fn push(&mut self, value: T) {
		let len = self.len();
		if len == self.capacity() {
			self.reserve_exact_total((len * 2).max(4));
		}
		unsafe {
			self.data().add(len).write(value);
			self.set_len(len + 1);
		}
	}

	/// `Vec::remove`: shifts the rest down, keeping their order.
	pub fn remove(&mut self, index: usize) -> T {
		let len = self.len();
		assert!(index < len, "ThinVec::remove index {index} out of bounds (len {len})");
		unsafe {
			let p = self.data().add(index);
			let v = p.read();
			ptr::copy(p.add(1), p, len - index - 1);
			self.set_len(len - 1);
			v
		}
	}

	/// `Vec::retain`: keeps the order of the kept elements. A panic in `f` leaks the elements
	/// instead of double-dropping them.
	pub fn retain(&mut self, mut f: impl FnMut(&T) -> bool) {
		let len = self.len();
		if len == 0 {
			return;
		}
		unsafe {
			self.set_len(0);
			let base = self.data();
			let mut kept = 0;
			for i in 0..len {
				let p = base.add(i);
				if f(&*p) {
					if kept != i {
						ptr::copy_nonoverlapping(p, base.add(kept), 1);
					}
					kept += 1;
				} else {
					ptr::drop_in_place(p);
				}
			}
			self.set_len(kept);
		}
	}
}

/// Exact capacity (`v.len()`); an empty `v` allocates nothing (PORTING.md 25 L4: lists that
/// are set once and only read).
impl<T> From<Vec<T>> for ThinVec<T> {
	fn from(v: Vec<T>) -> Self {
		let mut t = ThinVec::with_capacity(v.len());
		for x in v {
			t.push(x);
		}
		t
	}
}

/// `Vec::clone`: capacity is the length (an empty vector, or a released one, clones to an
/// unallocated empty vector).
impl<T: Clone> Clone for ThinVec<T> {
	fn clone(&self) -> Self {
		let mut t = ThinVec::with_capacity(self.len());
		for x in self.iter() {
			t.push(x.clone());
		}
		t
	}
}

impl<T> Deref for ThinVec<T> {
	type Target = [T];
	#[inline]
	fn deref(&self) -> &[T] {
		unsafe { std::slice::from_raw_parts(self.data(), self.len()) }
	}
}

impl<T> DerefMut for ThinVec<T> {
	#[inline]
	fn deref_mut(&mut self) -> &mut [T] {
		unsafe { std::slice::from_raw_parts_mut(self.data(), self.len()) }
	}
}

impl<'a, T> IntoIterator for &'a ThinVec<T> {
	type Item = &'a T;
	type IntoIter = std::slice::Iter<'a, T>;
	fn into_iter(self) -> Self::IntoIter {
		self.iter()
	}
}

impl<T> Drop for ThinVec<T> {
	fn drop(&mut self) {
		if self.is_released() {
			return;
		}
		if let Some(p) = self.ptr {
			unsafe {
				ptr::drop_in_place(std::slice::from_raw_parts_mut(self.data(), self.len()));
				let (layout, _) = Self::layout(self.capacity());
				alloc::dealloc(p.as_ptr() as *mut u8, layout);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::ThinVec;
	use std::rc::Rc;

	#[test]
	fn push_remove_retain_drop() {
		let marker = Rc::new(());
		let mut v: ThinVec<(i32, Rc<()>)> = ThinVec::with_capacity(2);
		for i in 0..10 {
			v.push((i, marker.clone()));
		}
		assert_eq!(v.len(), 10);
		assert_eq!(Rc::strong_count(&marker), 11);
		assert_eq!(v.remove(3).0, 3);
		v.retain(|(i, _)| i % 2 == 0);
		assert_eq!(v.iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0, 2, 4, 6, 8]);
		assert_eq!(Rc::strong_count(&marker), 6);
		drop(v);
		assert_eq!(Rc::strong_count(&marker), 1);
		let e: ThinVec<u8> = ThinVec::new();
		assert!(e.is_empty() && e.iter().next().is_none());
	}

	#[test]
	fn released_reserve_clear_clone() {
		let marker = Rc::new(());
		let mut v: ThinVec<Rc<()>> = ThinVec::new();
		v.reserve_exact(1);
		assert_eq!(v.capacity(), 1);
		v.push(marker.clone());
		v.reserve_exact(1);
		assert_eq!(v.capacity(), 2);
		let c = v.clone();
		assert_eq!((c.len(), c.capacity()), (1, 1));
		v.clear();
		assert!(v.is_empty() && v.capacity() == 2);
		assert_eq!(Rc::strong_count(&marker), 2);
		drop(c);
		assert_eq!(Rc::strong_count(&marker), 1);
		let r: ThinVec<Rc<()>> = ThinVec::released();
		assert!(r.is_released() && r.is_empty() && !v.is_released());
		assert!(!r.clone().is_released());
		drop(r);
		let mut s: ThinVec<Rc<()>> = ThinVec::new();
		for _ in 0..5 {
			s.push(marker.clone());
		}
		s.shrink_exact();
		assert_eq!((s.len(), s.capacity()), (5, 5));
		s.clear();
		s.shrink_exact();
		assert_eq!(s.capacity(), 0);
		assert_eq!(Rc::strong_count(&marker), 1);
		let mut r2: ThinVec<u64> = ThinVec::released();
		assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r2.push(1))).is_err());
	}
}
