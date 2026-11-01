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

use std::ops::Deref;

use super::exceptions::{throw, JavaThrowable, CONCURRENT_MODIFICATION_EXCEPTION, NO_SUCH_ELEMENT_EXCEPTION};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JList<T> {
	items: Vec<T>,
	mod_count: u32,
}

impl<T> Default for JList<T> {
	fn default() -> Self {
		JList { items: Vec::new(), mod_count: 0 }
	}
}

impl<T> From<Vec<T>> for JList<T> {
	fn from(items: Vec<T>) -> Self {
		JList { items, mod_count: 0 }
	}
}

/// Read access is plain slice access (`get`, `len`, `iter`, `contains` by `==`).
impl<T> Deref for JList<T> {
	type Target = [T];
	fn deref(&self) -> &[T] {
		&self.items
	}
}

impl<T> JList<T> {
	pub fn new() -> Self {
		Self::default()
	}

	pub fn with_capacity(cap: usize) -> Self {
		JList { items: Vec::with_capacity(cap), mod_count: 0 }
	}

	pub fn mod_count(&self) -> u32 {
		self.mod_count
	}

	/// `add(e)`.
	pub fn add(&mut self, e: T) {
		self.mod_count = self.mod_count.wrapping_add(1);
		self.items.push(e);
	}

	/// `add(index, e)`.
	pub fn insert(&mut self, i: usize, e: T) {
		self.mod_count = self.mod_count.wrapping_add(1);
		self.items.insert(i, e);
	}

	/// `remove(int index)`.
	pub fn remove_at(&mut self, i: usize) -> T {
		self.mod_count = self.mod_count.wrapping_add(1);
		self.items.remove(i)
	}

	/// `remove(Object)` with Java `equals` given as `eq`: removes the first match.
	pub fn remove_first(&mut self, mut eq: impl FnMut(&T) -> bool) -> bool {
		match self.items.iter().position(&mut eq) {
			Some(i) => {
				self.remove_at(i);
				true
			}
			None => false,
		}
	}

	/// `removeIf`: bumps modCount only if something was removed (ArrayList.removeIf).
	pub fn remove_if(&mut self, mut pred: impl FnMut(&T) -> bool) -> bool {
		let before = self.items.len();
		self.items.retain(|e| !pred(e));
		let removed = self.items.len() != before;
		if removed {
			self.mod_count = self.mod_count.wrapping_add(1);
		}
		removed
	}

	/// `set(i, e)`: not a structural modification.
	pub fn set(&mut self, i: usize, e: T) -> T {
		std::mem::replace(&mut self.items[i], e)
	}

	pub fn get_mut(&mut self, i: usize) -> &mut T {
		&mut self.items[i]
	}

	pub fn clear(&mut self) {
		self.mod_count = self.mod_count.wrapping_add(1);
		self.items.clear();
	}

	pub fn add_all(&mut self, it: impl IntoIterator<Item = T>) {
		self.mod_count = self.mod_count.wrapping_add(1);
		self.items.extend(it);
	}

	/// `List.sort` (stable).
	pub fn sort_by(&mut self, cmp: impl FnMut(&T, &T) -> std::cmp::Ordering) {
		self.mod_count = self.mod_count.wrapping_add(1);
		self.items.sort_by(cmp);
	}

	pub fn as_vec(&self) -> &Vec<T> {
		&self.items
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
		self.cursor != list.items.len()
	}

	pub fn next<T: Clone>(&mut self, list: &JList<T>) -> T {
		if list.mod_count != self.expected_mod_count {
			throw(JavaThrowable::without_message(&CONCURRENT_MODIFICATION_EXCEPTION));
		}
		if self.cursor >= list.items.len() {
			throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION));
		}
		let e = list.items[self.cursor].clone();
		self.cursor += 1;
		e
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::exceptions::java_try;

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
}
