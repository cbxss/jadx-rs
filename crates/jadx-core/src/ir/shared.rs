//! `Shared<T>`: a Java object reference for objects that are aliased and mutated through several
//! holders and are not arena nodes — attributes (`AttrRef`), `VarNode`, and value types that Java
//! compares with `==`. Clone = copy the reference; `ptr_eq` = Java `==`.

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
}
