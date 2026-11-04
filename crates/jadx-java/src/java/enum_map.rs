//! `java.util.EnumMap<E, V>`: an ordinal-indexed map over a `JavaEnum` key. Iteration (`entrySet`,
//! `keySet`, `values`) is always in ordinal order, as in Java. Null keys are impossible here (Java
//! throws NPE for them); null values are not modelled (ported code never stores null in an
//! `EnumMap`), so `get` returning `None` means "absent".

use super::util::JavaEnum;

/// Sparse layout (PORTING.md 23, M5): only present entries are stored, as `(key, value)` pairs kept
/// sorted by ordinal, so iteration is still Java's ordinal order. An empty map allocates nothing;
/// most maps hold one or two of their enum's constants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumMap<E: JavaEnum, V> {
	entries: Vec<(E, V)>,
}

impl<E: JavaEnum, V> Default for EnumMap<E, V> {
	fn default() -> Self {
		EnumMap::new()
	}
}

impl<E: JavaEnum, V> EnumMap<E, V> {
	/// `new EnumMap<>(E.class)`.
	pub fn new() -> Self {
		EnumMap { entries: Vec::new() }
	}

	/// Position of `k` (`Ok`) or its ordinal-order insertion point (`Err`).
	#[inline]
	fn find(&self, k: E) -> Result<usize, usize> {
		let o = k.ordinal();
		self.entries.binary_search_by(|(e, _)| e.ordinal().cmp(&o))
	}

	/// Ordered insert at `i` with exact capacity growth: a map holds at most `E::VALUES.len()`
	/// entries (usually one or two), so `Vec`'s default minimum capacity of 4 would mostly be waste.
	#[inline]
	fn insert_at(&mut self, i: usize, k: E, v: V) {
		if self.entries.len() == self.entries.capacity() {
			self.entries.reserve_exact(1);
		}
		self.entries.insert(i, (k, v));
	}

	/// `size()`.
	pub fn len(&self) -> usize {
		self.entries.len()
	}

	/// `isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.entries.is_empty()
	}

	/// `get(key)`.
	pub fn get(&self, k: E) -> Option<&V> {
		self.find(k).ok().map(|i| &self.entries[i].1)
	}

	pub fn get_mut(&mut self, k: E) -> Option<&mut V> {
		self.find(k).ok().map(|i| &mut self.entries[i].1)
	}

	/// `containsKey(key)`.
	pub fn contains_key(&self, k: E) -> bool {
		self.find(k).is_ok()
	}

	/// `put(key, value)`: returns the previous value.
	pub fn put(&mut self, k: E, v: V) -> Option<V> {
		match self.find(k) {
			Ok(i) => Some(std::mem::replace(&mut self.entries[i].1, v)),
			Err(i) => {
				self.insert_at(i, k, v);
				None
			}
		}
	}

	/// `remove(key)`: returns the removed value.
	pub fn remove(&mut self, k: E) -> Option<V> {
		self.find(k).ok().map(|i| self.entries.remove(i).1)
	}

	/// `computeIfAbsent(key, f)` (the mapping function never returns null in ported code).
	pub fn compute_if_absent(&mut self, k: E, f: impl FnOnce(&E) -> V) -> &mut V {
		let i = match self.find(k) {
			Ok(i) => i,
			Err(i) => {
				let v = f(&k);
				self.insert_at(i, k, v);
				i
			}
		};
		&mut self.entries[i].1
	}

	/// `clear()`.
	pub fn clear(&mut self) {
		self.entries.clear();
	}

	/// `entrySet()` iteration, ordinal order.
	pub fn iter(&self) -> impl Iterator<Item = (E, &V)> {
		self.entries.iter().map(|(k, v)| (*k, v))
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (E, &mut V)> {
		self.entries.iter_mut().map(|(k, v)| (*k, v))
	}

	/// `keySet()` iteration, ordinal order.
	pub fn keys(&self) -> impl Iterator<Item = E> + '_ {
		self.entries.iter().map(|(k, _)| *k)
	}

	/// `values()` iteration, ordinal order.
	pub fn values(&self) -> impl Iterator<Item = &V> {
		self.entries.iter().map(|(_, v)| v)
	}

	pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
		self.entries.iter_mut().map(|(_, v)| v)
	}

	/// `entrySet().removeIf` / `values().removeIf` (inverted: keep when `f` is true).
	pub fn retain(&mut self, mut f: impl FnMut(E, &mut V) -> bool) {
		self.entries.retain_mut(|(k, v)| f(*k, v));
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[derive(Clone, Copy, PartialEq, Eq, Debug)]
	enum Color {
		Red,
		Green,
		Blue,
	}

	impl JavaEnum for Color {
		const VALUES: &'static [Self] = &[Color::Red, Color::Green, Color::Blue];
		fn ordinal(self) -> usize {
			self as usize
		}
	}

	#[test]
	fn ordinal_iteration_order_regardless_of_insertion() {
		let mut m: EnumMap<Color, i32> = EnumMap::new();
		m.put(Color::Blue, 3);
		m.put(Color::Red, 1);
		let v: Vec<_> = m.iter().map(|(k, v)| (k, *v)).collect();
		assert_eq!(v, vec![(Color::Red, 1), (Color::Blue, 3)]);
		assert_eq!(m.keys().collect::<Vec<_>>(), vec![Color::Red, Color::Blue]);
		assert_eq!(m.values().copied().collect::<Vec<_>>(), vec![1, 3]);
	}

	#[test]
	fn put_get_remove_len() {
		let mut m: EnumMap<Color, &str> = EnumMap::new();
		assert!(m.is_empty());
		assert_eq!(m.put(Color::Green, "a"), None);
		assert_eq!(m.put(Color::Green, "b"), Some("a"));
		assert_eq!(m.len(), 1);
		assert_eq!(m.get(Color::Green), Some(&"b"));
		assert_eq!(m.get(Color::Red), None);
		assert_eq!(m.remove(Color::Red), None);
		assert_eq!(m.remove(Color::Green), Some("b"));
		assert_eq!(m.len(), 0);
	}

	#[test]
	fn compute_if_absent_only_calls_once() {
		let mut m: EnumMap<Color, Vec<i32>> = EnumMap::new();
		let mut calls = 0;
		m.compute_if_absent(Color::Red, |_| {
			calls += 1;
			Vec::with_capacity(3)
		})
		.push(1);
		m.compute_if_absent(Color::Red, |_| {
			calls += 1;
			Vec::new()
		})
		.push(2);
		assert_eq!(calls, 1);
		assert_eq!(m.get(Color::Red), Some(&vec![1, 2]));
		assert_eq!(m.len(), 1);
	}

	#[test]
	fn retain_and_clear() {
		let mut m: EnumMap<Color, i32> = EnumMap::new();
		m.put(Color::Red, 1);
		m.put(Color::Green, 2);
		m.put(Color::Blue, 3);
		m.retain(|_, v| *v != 2);
		assert_eq!(m.len(), 2);
		assert!(!m.contains_key(Color::Green));
		m.clear();
		assert!(m.is_empty());
		assert_eq!(m.iter().count(), 0);
	}
}
