//! `Shared<T>`: a Java object reference for objects that are aliased and mutated through several
//! holders and are not arena nodes — attributes (`AttrRef`), `VarNode`, callbacks, and value types
//! that Java compares with `==`. Clone = copy the reference; `ptr_eq` = Java `==`.
//!
//! Static type changes keep identity (the same allocation, so `ptr_eq` still holds):
//! - upcast (`IJadxAttribute attr = commentsAttr;`): `s.upcast(|a| a as _)` — the closure body is an
//!   unsized coercion of the inner `Arc`.
//! - checked downcast (`(T) attr`, `attr instanceof T`): `s.downcast::<T>(|a| a)`. `None` if the
//!   object isn't a `T` (Java: ClassCastException at a cast → `expect`). The concrete type is
//!   recorded at `new`, so downcast never borrows the object: it is allowed while a guard on the
//!   same object is held. (The closure argument is unused; it stays for call-site compatibility.)
//!
//! Access (PORTING.md resolved question "Self references"):
//! - `get()` is exclusive (`&mut T`): write fields, call `&mut self` methods.
//! - `get_ref()` is shared (`&T`) and may nest: read, call `&self` methods.
//! - A conflicting access (re-entry through an alias while a guard is held, or a second thread)
//!   panics with `re-entrant Shared access …`; it never deadlocks. The borrow flag is atomic, so the
//!   type is sound across threads with the same bounds as `RwLock<T>` (`Send + Sync` iff
//!   `T: Send + Sync`); contention panics instead of blocking (single-threaded first, PORTING.md
//!   decision 1).
//! - Java `this` handed out as a reference: build with `Shared::new_cyclic(|this| X { this_ref:
//!   this.clone(), .. })` and use `self.this_ref.upgrade()`; never store a strong `Shared<Self>`.
//!
//! A Java getter returning a list that lives inside a shared object returns the handle (or `None`
//! for Java's `Collections.emptyList()`), never a snapshot; the caller reads through `get_ref()`.

use std::any::{Any, TypeId};
use std::cell::UnsafeCell;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Weak};

use crate::jarc::{single_threaded, JArc};

/// Allocation behind a `Shared`: concrete type, borrow state (0 free, >0 shared count, -1
/// exclusive), then the value. The unsized field is last so `Arc<SharedCell<C>>` coerces to
/// `Arc<SharedCell<dyn Trait>>`.
///
/// PORTING.md §32 D3: the concrete type is a reference to a promoted `'static` `TypeId` (8 B, not
/// the 16 B `TypeId` itself) and the borrow state is an `AtomicI32` (a guard count never nears
/// 2^31), so the header after the `Arc` counts is 12 B instead of 24 B (16 B with the padding of
/// an 8-aligned value: 8 B less per object). Both are still needed: `downcast`/`is` read the
/// concrete type of a `Shared<dyn Trait>` (Java casts and `instanceof` on attributes), and the
/// borrow flag is what turns re-entrant aliased access into a panic instead of undefined
/// behaviour.
pub struct SharedCell<T: ?Sized> {
	type_id: &'static TypeId,
	borrow: AtomicI32,
	value: UnsafeCell<T>,
}

/// The concrete type of a `SharedCell` (PORTING.md §32 D3).
const fn type_id_ref<T: Any>() -> &'static TypeId {
	const { &TypeId::of::<T>() }
}

// SAFETY: access to `value` is mediated by the atomic `borrow` flag exactly like `RwLock<T>`:
// exclusive guards hand out `&mut T` to one holder, shared guards hand out `&T` to many.
unsafe impl<T: ?Sized + Send> Send for SharedCell<T> {}
unsafe impl<T: ?Sized + Send + Sync> Sync for SharedCell<T> {}

impl<T: ?Sized> SharedCell<T> {
	/// Takes the exclusive borrow if the object is free.
	#[inline(always)]
	fn try_borrow_mut(&self) -> bool {
		if single_threaded() {
			let free = self.borrow.load(Ordering::Relaxed) == 0;
			if free {
				self.borrow.store(-1, Ordering::Relaxed);
			}
			return free;
		}
		self.borrow.compare_exchange(0, -1, Ordering::Acquire, Ordering::Relaxed).is_ok()
	}

	#[cold]
	#[inline(never)]
	fn conflict(&self, kind: &str) -> ! {
		panic!("re-entrant Shared access ({kind}) to {}", std::any::type_name::<T>())
	}
}

pub struct Shared<T: ?Sized>(JArc<SharedCell<T>>);

impl<T: ?Sized> Clone for Shared<T> {
	fn clone(&self) -> Self {
		Shared(self.0.clone())
	}
}

impl<T: Any> Shared<T> {
	pub fn new(v: T) -> Self {
		Shared(JArc::new(SharedCell { type_id: type_id_ref::<T>(), borrow: AtomicI32::new(0), value: UnsafeCell::new(v) }))
	}

	/// Build an object that keeps a weak reference to itself (Java `this` passed on). The weak
	/// handle may be stored inside `f` but not upgraded there (the object does not exist yet).
	pub fn new_cyclic(f: impl FnOnce(&WeakShared<T>) -> T) -> Self {
		Shared(JArc::new_cyclic(|w| SharedCell {
			type_id: type_id_ref::<T>(),
			borrow: AtomicI32::new(0),
			value: UnsafeCell::new(f(&WeakShared(w.clone()))),
		}))
	}
}

impl<T: Any + Default> Default for Shared<T> {
	fn default() -> Self {
		Shared::new(T::default())
	}
}

impl<T: ?Sized> Shared<T> {
	/// Exclusive access. Panics if any guard on this object is alive.
	pub fn get(&self) -> SharedMut<'_, T> {
		let cell = &*self.0;
		if !cell.try_borrow_mut() {
			cell.conflict("exclusive");
		}
		SharedMut { cell }
	}

	/// Exclusive access, or None if any guard on this object is alive.
	pub fn try_get(&self) -> Option<SharedMut<'_, T>> {
		let cell = &*self.0;
		if !cell.try_borrow_mut() {
			return None;
		}
		Some(SharedMut { cell })
	}

	/// Shared access; may nest with other `get_ref` guards. Panics if a `get` guard is alive.
	pub fn get_ref(&self) -> SharedRef<'_, T> {
		let cell = &*self.0;
		let mut cur = cell.borrow.load(Ordering::Relaxed);
		if single_threaded() {
			// Same check and count as below; only this thread touches the flag.
			if cur < 0 || cur == i32::MAX {
				cell.conflict("shared");
			}
			cell.borrow.store(cur + 1, Ordering::Relaxed);
			return SharedRef { cell };
		}
		loop {
			// PORTING.md §32 D3: the counter is an i32; a 2^31st nested guard is treated as a
			// conflict instead of overflowing into the negative "exclusive" range.
			if cur < 0 || cur == i32::MAX {
				cell.conflict("shared");
			}
			match cell.borrow.compare_exchange_weak(cur, cur + 1, Ordering::Acquire, Ordering::Relaxed) {
				Ok(_) => return SharedRef { cell },
				Err(now) => cur = now,
			}
		}
	}

	/// Java `a == b`.
	pub fn ptr_eq(&self, other: &Shared<T>) -> bool {
		JArc::ptr_eq(&self.0, &other.0)
	}

	/// Identity key for `IdentityHashMap` / identity sets.
	pub fn identity(&self) -> usize {
		JArc::as_ptr(&self.0) as *const () as usize
	}

	/// Same object under a wider static type (`coerce` is `|a| a as _`).
	pub fn upcast<U: ?Sized>(self, coerce: impl FnOnce(Arc<SharedCell<T>>) -> Arc<SharedCell<U>>) -> Shared<U> {
		Shared(JArc::from_arc(coerce(JArc::into_arc(self.0))))
	}

	/// Same object under its concrete type `C`, if it is one. Never borrows the object.
	pub fn downcast<C: Any>(&self, _as_any: impl FnOnce(&T) -> &dyn Any) -> Option<Shared<C>> {
		if *self.0.type_id != TypeId::of::<C>() {
			return None;
		}
		let raw = Arc::into_raw(JArc::into_arc(self.0.clone()));
		// SAFETY: the allocation was created by `Shared::new`/`new_cyclic` as `SharedCell<C>`
		// (recorded `type_id` matches) and only unsized-coerced since, so the data pointer is a
		// valid `*const SharedCell<C>`.
		Some(Shared(JArc::from_arc(unsafe { Arc::from_raw(raw.cast::<SharedCell<C>>()) })))
	}

	/// Java `x instanceof C` without creating a handle.
	pub fn is<C: Any>(&self) -> bool {
		*self.0.type_id == TypeId::of::<C>()
	}

	/// Weak reference to the same object.
	pub fn downgrade(&self) -> WeakShared<T> {
		WeakShared(JArc::downgrade(&self.0))
	}
}

impl<T: ?Sized> fmt::Debug for Shared<T>
where
	T: fmt::Debug,
{
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let cell = &*self.0;
		let cur = cell.borrow.load(Ordering::Relaxed);
		if cur < 0 {
			return write!(f, "Shared(<exclusively borrowed>)");
		}
		f.debug_tuple("Shared").field(&&*self.get_ref()).finish()
	}
}

/// Exclusive guard from `Shared::get`.
pub struct SharedMut<'a, T: ?Sized> {
	cell: &'a SharedCell<T>,
}

impl<T: ?Sized> Deref for SharedMut<'_, T> {
	type Target = T;
	fn deref(&self) -> &T {
		// SAFETY: this guard holds the exclusive borrow (flag == -1).
		unsafe { &*self.cell.value.get() }
	}
}

impl<T: ?Sized> DerefMut for SharedMut<'_, T> {
	fn deref_mut(&mut self) -> &mut T {
		// SAFETY: this guard holds the exclusive borrow (flag == -1).
		unsafe { &mut *self.cell.value.get() }
	}
}

impl<T: ?Sized> Drop for SharedMut<'_, T> {
	fn drop(&mut self) {
		self.cell.borrow.store(0, Ordering::Release);
	}
}

/// Shared guard from `Shared::get_ref`.
pub struct SharedRef<'a, T: ?Sized> {
	cell: &'a SharedCell<T>,
}

impl<T: ?Sized> Deref for SharedRef<'_, T> {
	type Target = T;
	fn deref(&self) -> &T {
		// SAFETY: this guard holds one shared borrow (flag > 0), so no `&mut T` exists.
		unsafe { &*self.cell.value.get() }
	}
}

impl<T: ?Sized> Drop for SharedRef<'_, T> {
	fn drop(&mut self) {
		if single_threaded() {
			let n = self.cell.borrow.load(Ordering::Relaxed);
			self.cell.borrow.store(n - 1, Ordering::Relaxed);
			return;
		}
		self.cell.borrow.fetch_sub(1, Ordering::Release);
	}
}

/// Weak reference (Java `this` stored by the object itself, or a back-reference to an owner).
pub struct WeakShared<T: ?Sized>(Weak<SharedCell<T>>);

impl<T: ?Sized> Clone for WeakShared<T> {
	fn clone(&self) -> Self {
		WeakShared(Weak::clone(&self.0))
	}
}

impl<T: ?Sized> WeakShared<T> {
	/// The object; panics if it is not constructed yet (inside `new_cyclic`) or already freed —
	/// where Java would read a not-yet-constructed object.
	pub fn upgrade(&self) -> Shared<T> {
		Shared(JArc::from_arc(self.0.upgrade().expect("NPE: object not constructed or freed")))
	}

	pub fn try_upgrade(&self) -> Option<Shared<T>> {
		self.0.upgrade().map(|a| Shared(JArc::from_arc(a)))
	}

	pub fn ptr_eq(&self, other: &WeakShared<T>) -> bool {
		Weak::ptr_eq(&self.0, &other.0)
	}

	/// Same object under a wider static type (`coerce` is `|a| a as _`).
	pub fn upcast<U: ?Sized>(self, coerce: impl FnOnce(Weak<SharedCell<T>>) -> Weak<SharedCell<U>>) -> WeakShared<U> {
		WeakShared(coerce(self.0))
	}
}

impl<T: ?Sized> fmt::Debug for WeakShared<T> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "WeakShared(..)")
	}
}

/// An attribute object stored in an `AttributeStorage` (shared on copy, as in Java).
pub type AttrRef<T> = Shared<T>;

#[cfg(test)]
mod tests {

	/// PORTING.md §32 D3: header sizes (the `Arc` counts add 16 B in front).
	#[test]
	fn d3_shared_cell_header_size() {
		assert_eq!(std::mem::size_of::<SharedCell<u64>>(), 24); // was 40
		assert_eq!(std::mem::size_of::<SharedCell<u32>>(), 16); // was 32
		assert_eq!(std::mem::size_of::<SharedCell<()>>(), 16); // was 32
		// distinct types of equal layout still tell apart
		let a: Shared<dyn Any> = Shared::new(1u64).upcast(|a| a as _);
		assert!(a.is::<u64>() && !a.is::<i64>() && !a.is::<f64>());
		assert!(a.downcast::<i64>(|x| x).is_none());
		assert_eq!(*a.downcast::<u64>(|x| x).unwrap().get_ref(), 1);
	}

	/// PORTING.md §32 D3: a shared guard count at i32::MAX is a conflict, never a wrap to the
	/// negative "exclusive" state.
	#[test]
	fn d3_shared_count_saturates_as_conflict() {
		let a = Shared::new(1u32);
		a.0.borrow.store(i32::MAX, Ordering::Relaxed);
		assert!(catch_unwind(AssertUnwindSafe(|| drop(a.get_ref()))).is_err());
		assert_eq!(a.0.borrow.load(Ordering::Relaxed), i32::MAX);
		a.0.borrow.store(0, Ordering::Relaxed);
		assert_eq!(*a.get_ref(), 1);
	}
	use super::*;
	use std::panic::{catch_unwind, AssertUnwindSafe};

	#[test]
	fn aliasing_like_java() {
		let a = Shared::new(vec![1]);
		let b = a.clone();
		b.get().push(2);
		assert_eq!(*a.get_ref(), vec![1, 2]);
		assert!(a.ptr_eq(&b));
		assert!(!a.ptr_eq(&Shared::new(vec![1, 2])));
	}

	trait Attr: Any {
		fn name(&self) -> &'static str;
	}
	trait SubAttr: Attr {}
	#[derive(Debug)]
	struct Comments(Vec<u8>);
	impl Attr for Comments {
		fn name(&self) -> &'static str {
			"comments"
		}
	}
	impl SubAttr for Comments {}
	#[derive(Debug)]
	struct Other;
	impl Attr for Other {
		fn name(&self) -> &'static str {
			"other"
		}
	}

	#[test]
	fn upcast_downcast_keep_identity() {
		let c = Shared::new(Comments(vec![]));
		let erased: Shared<dyn Attr> = c.clone().upcast(|a| a as _);
		assert_eq!(erased.get_ref().name(), "comments");
		let back = erased.downcast::<Comments>(|a| a).expect("is Comments");
		back.get().0.push(1);
		assert_eq!(c.get_ref().0, vec![1]);
		assert_eq!(erased.identity(), c.identity());
		assert!(back.ptr_eq(&c));
		assert!(erased.downcast::<Other>(|a| a).is_none());
		assert!(erased.is::<Comments>() && !erased.is::<Other>());
		// dyn -> supertrait dyn keeps identity and the recorded type
		let sub: Shared<dyn SubAttr> = c.clone().upcast(|a| a as _);
		let sup: Shared<dyn Attr> = sub.upcast(|a| a as _);
		assert!(sup.downcast::<Comments>(|a| a).unwrap().ptr_eq(&c));
	}

	#[test]
	fn downcast_while_guard_held() {
		let c = Shared::new(Comments(vec![]));
		let erased: Shared<dyn Attr> = c.clone().upcast(|a| a as _);
		let mut g = c.get();
		g.0.push(7);
		let back = erased.downcast::<Comments>(|a| a).unwrap(); // no lock: fine
		drop(g);
		assert_eq!(back.get_ref().0, vec![7]);
	}

	#[test]
	fn shared_nests_exclusive_conflicts_panic() {
		let a = Shared::new(5);
		{
			let r1 = a.get_ref();
			let r2 = a.get_ref();
			assert_eq!(*r1 + *r2, 10);
			let e = catch_unwind(AssertUnwindSafe(|| {
				let _ = a.get();
			}));
			assert!(e.is_err());
		}
		{
			let _g = a.get();
			assert!(catch_unwind(AssertUnwindSafe(|| {
				let _ = a.get_ref();
			}))
			.is_err());
			assert!(catch_unwind(AssertUnwindSafe(|| {
				let _ = a.get();
			}))
			.is_err());
		}
		*a.get() += 1; // flag fully released after the guards above
		assert_eq!(*a.get_ref(), 6);
	}

	#[test]
	fn guard_released_on_unwind() {
		let a = Shared::new(1);
		let r = catch_unwind(AssertUnwindSafe(|| {
			let _g = a.get();
			panic!("java exception");
		}));
		assert!(r.is_err());
		*a.get() = 2; // not poisoned, not stuck
		assert_eq!(*a.get_ref(), 2);
	}

	struct Node {
		this_ref: WeakShared<Node>,
		val: i32,
	}

	#[test]
	fn new_cyclic_self_reference() {
		let n = Shared::new_cyclic(|this| Node { this_ref: this.clone(), val: 3 });
		let me = n.get_ref().this_ref.upgrade();
		assert!(me.ptr_eq(&n));
		assert_eq!(me.get_ref().val, 3);
		let w = n.downgrade();
		drop(me);
		drop(n);
		assert!(w.try_upgrade().is_none()); // no Arc cycle
	}

	#[test]
	fn send_sync_like_rwlock() {
		fn assert_send_sync<X: Send + Sync>() {}
		assert_send_sync::<Shared<Vec<i32>>>();
		assert_send_sync::<WeakShared<String>>();
	}
}
