//! `java.util.EnumMap<E, V>`: an ordinal-indexed map over a `JavaEnum` key. Iteration (`entrySet`,
//! `keySet`, `values`) is always in ordinal order, as in Java. Null keys are impossible here (Java
//! throws NPE for them); null values are not modelled (ported code never stores null in an
//! `EnumMap`), so `get` returning `None` means "absent".

use super::util::JavaEnum;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumMap<E: JavaEnum, V> {
	vals: Vec<Option<V>>,
	len: usize,
	_e: std::marker::PhantomData<E>,
}

impl<E: JavaEnum, V> Default for EnumMap<E, V> {
	fn default() -> Self {
		EnumMap::new()
	}
}

impl<E: JavaEnum, V> EnumMap<E, V> {
	/// `new EnumMap<>(E.class)`.
	pub fn new() -> Self {
		EnumMap { vals: (0..E::VALUES.len()).map(|_| None).collect(), len: 0, _e: std::marker::PhantomData }
	}

	/// `size()`.
	pub fn len(&self) -> usize {
		self.len
	}

	/// `isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.len == 0
	}

	/// `get(key)`.
	pub fn get(&self, k: E) -> Option<&V> {
		self.vals[k.ordinal()].as_ref()
	}

	pub fn get_mut(&mut self, k: E) -> Option<&mut V> {
		self.vals[k.ordinal()].as_mut()
	}

	/// `containsKey(key)`.
	pub fn contains_key(&self, k: E) -> bool {
		self.vals[k.ordinal()].is_some()
	}

	/// `put(key, value)`: returns the previous value.
	pub fn put(&mut self, k: E, v: V) -> Option<V> {
		let old = self.vals[k.ordinal()].replace(v);
		if old.is_none() {
			self.len += 1;
		}
		old
	}

	/// `remove(key)`: returns the removed value.
	pub fn remove(&mut self, k: E) -> Option<V> {
		let old = self.vals[k.ordinal()].take();
		if old.is_some() {
			self.len -= 1;
		}
		old
	}

	/// `computeIfAbsent(key, f)` (the mapping function never returns null in ported code).
	pub fn compute_if_absent(&mut self, k: E, f: impl FnOnce(&E) -> V) -> &mut V {
		let slot = &mut self.vals[k.ordinal()];
		if slot.is_none() {
			*slot = Some(f(&k));
			self.len += 1;
		}
		slot.as_mut().unwrap()
	}

	/// `clear()`.
	pub fn clear(&mut self) {
		for v in self.vals.iter_mut() {
			*v = None;
		}
		self.len = 0;
	}

	/// `entrySet()` iteration, ordinal order.
	pub fn iter(&self) -> impl Iterator<Item = (E, &V)> {
		self.vals.iter().enumerate().filter_map(|(i, v)| v.as_ref().map(|v| (E::VALUES[i], v)))
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (E, &mut V)> {
		self.vals.iter_mut().enumerate().filter_map(|(i, v)| v.as_mut().map(|v| (E::VALUES[i], v)))
	}

	/// `keySet()` iteration, ordinal order.
	pub fn keys(&self) -> impl Iterator<Item = E> + '_ {
		self.iter().map(|(k, _)| k)
	}

	/// `values()` iteration, ordinal order.
	pub fn values(&self) -> impl Iterator<Item = &V> {
		self.vals.iter().flatten()
	}

	pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
		self.vals.iter_mut().flatten()
	}

	/// `entrySet().removeIf` / `values().removeIf` (inverted: keep when `f` is true).
	pub fn retain(&mut self, mut f: impl FnMut(E, &mut V) -> bool) {
		for (i, slot) in self.vals.iter_mut().enumerate() {
			if let Some(v) = slot {
				if !f(E::VALUES[i], v) {
					*slot = None;
					self.len -= 1;
				}
			}
		}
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
