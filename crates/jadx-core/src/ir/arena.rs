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
