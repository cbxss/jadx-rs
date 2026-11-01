//! `Shared<T>`: a Java object reference for objects that are aliased and mutated through several
//! holders and are not arena nodes — attributes (`AttrRef`), `VarNode`, and value types that Java
//! compares with `==`. Clone = copy the reference; `ptr_eq` = Java `==`.
//!
//! Static type changes keep identity (the same allocation, so `ptr_eq` still holds):
//! - upcast (`IJadxAttribute attr = commentsAttr;`): `s.upcast(|a| a as _)` — the closure body is an
//!   unsized coercion, e.g. `Arc<Mutex<JadxCommentsAttr>>` → `Arc<Mutex<dyn IJadxAttribute>>`.
//! - checked downcast (`(T) attr`, `attr instanceof T`): `s.downcast::<T>(|a| a)` — the closure
//!   upcasts `&dyn Trait` to `&dyn Any` (trait upcasting; the trait must have `Any` as a
//!   supertrait). `None` if the object isn't a `T` (Java: ClassCastException at a cast → `expect`).
//!
//! `get()` locks a `Mutex`: holding a guard while reaching the same object again deadlocks. A Java
//! getter returning a list that lives inside a shared object returns the handle (or `None` for
//! Java's `Collections.emptyList()`), never a snapshot; the caller reads through `get()`.

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Debug, Default)]
pub struct Shared<T: ?Sized>(Arc<Mutex<T>>);

impl<T: ?Sized> Clone for Shared<T> {
	fn clone(&self) -> Self {
		Shared(Arc::clone(&self.0))
	}
}

impl<T> Shared<T> {
	pub fn new(v: T) -> Self {
		Shared(Arc::new(Mutex::new(v)))
	}
}

impl<T: ?Sized> Shared<T> {
	/// Access the object. Don't hold the guard across calls that may reach the same object.
	pub fn get(&self) -> MutexGuard<'_, T> {
		self.0.lock().unwrap_or_else(|e| e.into_inner())
	}

	/// Java `a == b`.
	pub fn ptr_eq(&self, other: &Shared<T>) -> bool {
		Arc::ptr_eq(&self.0, &other.0)
	}

	/// Identity key for `IdentityHashMap` / identity sets.
	pub fn identity(&self) -> usize {
		Arc::as_ptr(&self.0) as *const () as usize
	}

	/// Same object under a wider static type (`coerce` is `|a| a as _`).
	pub fn upcast<U: ?Sized>(self, coerce: impl FnOnce(Arc<Mutex<T>>) -> Arc<Mutex<U>>) -> Shared<U> {
		Shared(coerce(self.0))
	}

	/// Same object under its concrete type `C`, if it is one (`as_any` is `|a| a`).
	/// Locks briefly: don't call while holding this object's guard.
	pub fn downcast<C: Any>(&self, as_any: impl FnOnce(&T) -> &dyn Any) -> Option<Shared<C>> {
		if !as_any(&*self.get()).is::<C>() {
			return None;
		}
		let raw = Arc::into_raw(Arc::clone(&self.0));
		// SAFETY: the allocation was created as `Arc<Mutex<C>>` (checked just above via `Any`) and
		// only unsized-coerced since, so the data pointer is a valid `*const Mutex<C>`.
		Some(Shared(unsafe { Arc::from_raw(raw.cast::<Mutex<C>>()) }))
	}
}

/// An attribute object stored in an `AttributeStorage` (shared on copy, as in Java).
pub type AttrRef<T> = Shared<T>;

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn aliasing_like_java() {
		let a = Shared::new(vec![1]);
		let b = a.clone();
		b.get().push(2);
		assert_eq!(*a.get(), vec![1, 2]);
		assert!(a.ptr_eq(&b));
		assert!(!a.ptr_eq(&Shared::new(vec![1, 2])));
	}

	trait Attr: Any {
		fn name(&self) -> &'static str;
	}
	#[derive(Debug)]
	struct Comments(Vec<u8>);
	impl Attr for Comments {
		fn name(&self) -> &'static str {
			"comments"
		}
	}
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
		assert_eq!(erased.get().name(), "comments");
		let back = erased.downcast::<Comments>(|a| a).expect("is Comments");
		back.get().0.push(1);
		assert_eq!(c.get().0, vec![1]);
		assert_eq!(erased.identity(), c.identity());
		assert!(back.ptr_eq(&c));
		assert!(erased.downcast::<Other>(|a| a).is_none());
	}
}
