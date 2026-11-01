//! `java.util` collections whose iteration order reaches output.
//!
//! `HashMap`/`HashSet` reproduce `java.util.HashMap` iteration order: power-of-two table,
//! `h ^ (h >>> 16)` spreading, load factor 0.75, new entries appended to their bucket chain, and
//! resize splitting each chain into lo/hi lists that keep relative order. (Tree bins keep the same
//! `next` order in Java, so iteration is unaffected by treeify.)

use std::borrow::Borrow;
use std::marker::PhantomData;

use super::hash::JavaHash;

const DEFAULT_CAPACITY: usize = 16;
const MAX_CAPACITY: usize = 1 << 30;

fn spread(h: i32) -> u32 {
	let h = h as u32;
	h ^ (h >> 16)
}

/// `HashMap.tableSizeFor`.
fn table_size_for(cap: usize) -> usize {
	cap.max(1).next_power_of_two().min(MAX_CAPACITY)
}

#[derive(Clone, Debug)]
pub struct HashMap<K, V> {
	table: Vec<Vec<(u32, K, V)>>, // empty until first put (lazy, like Java)
	init_capacity: usize,
	len: usize,
}

impl<K: JavaHash + Eq, V> Default for HashMap<K, V> {
	fn default() -> Self {
		HashMap::new()
	}
}

impl<K: JavaHash + Eq, V> HashMap<K, V> {
	/// `new HashMap<>()`.
	pub fn new() -> Self {
		HashMap { table: Vec::new(), init_capacity: DEFAULT_CAPACITY, len: 0 }
	}

	/// `new HashMap<>(initialCapacity)`.
	pub fn with_capacity(cap: usize) -> Self {
		HashMap { table: Vec::new(), init_capacity: table_size_for(cap), len: 0 }
	}

	pub fn len(&self) -> usize {
		self.len
	}

	pub fn is_empty(&self) -> bool {
		self.len == 0
	}

	fn threshold(&self) -> usize {
		self.table.len() * 3 / 4
	}

	fn index(&self, h: u32) -> usize {
		(h as usize) & (self.table.len() - 1)
	}

	fn resize(&mut self) {
		let new_cap = if self.table.is_empty() { self.init_capacity } else { (self.table.len() * 2).min(MAX_CAPACITY) };
		let old = std::mem::take(&mut self.table);
		self.table = (0..new_cap).map(|_| Vec::new()).collect();
		let old_cap = old.len();
		for (j, chain) in old.into_iter().enumerate() {
			// lo/hi split preserving order (HashMap.resize)
			for e in chain {
				let idx = if (e.0 as usize) & old_cap == 0 { j } else { j + old_cap };
				self.table[idx].push(e);
			}
		}
	}

	/// `put`: returns the previous value. Existing keys keep their position.
	pub fn insert(&mut self, k: K, v: V) -> Option<V> {
		if self.table.is_empty() {
			self.resize();
		}
		let h = spread(k.java_hash());
		let idx = self.index(h);
		for e in self.table[idx].iter_mut() {
			if e.0 == h && e.1 == k {
				return Some(std::mem::replace(&mut e.2, v));
			}
		}
		self.table[idx].push((h, k, v));
		self.len += 1;
		if self.len > self.threshold() {
			self.resize();
		}
		None
	}

	fn find<Q: JavaHash + Eq + ?Sized>(&self, k: &Q) -> Option<(usize, usize)>
	where
		K: Borrow<Q>,
	{
		if self.table.is_empty() {
			return None;
		}
		let h = spread(k.java_hash());
		let idx = self.index(h);
		self.table[idx].iter().position(|e| e.0 == h && e.1.borrow() == k).map(|p| (idx, p))
	}

	pub fn get<Q: JavaHash + Eq + ?Sized>(&self, k: &Q) -> Option<&V>
	where
		K: Borrow<Q>,
	{
		self.find(k).map(|(i, p)| &self.table[i][p].2)
	}

	pub fn get_mut<Q: JavaHash + Eq + ?Sized>(&mut self, k: &Q) -> Option<&mut V>
	where
		K: Borrow<Q>,
	{
		self.find(k).map(move |(i, p)| &mut self.table[i][p].2)
	}

	pub fn contains_key<Q: JavaHash + Eq + ?Sized>(&self, k: &Q) -> bool
	where
		K: Borrow<Q>,
	{
		self.find(k).is_some()
	}

	/// `remove`: the rest of the chain keeps its order.
	pub fn remove<Q: JavaHash + Eq + ?Sized>(&mut self, k: &Q) -> Option<V>
	where
		K: Borrow<Q>,
	{
		let (i, p) = self.find(k)?;
		self.len -= 1;
		Some(self.table[i].remove(p).2)
	}

	/// `computeIfAbsent` (value never null).
	pub fn compute_if_absent(&mut self, k: K, f: impl FnOnce(&K) -> V) -> &mut V {
		if self.find(&k).is_none() {
			let v = f(&k);
			let h = spread(k.java_hash());
			self.insert(k, v);
			// the new entry is the last of its chain (insert may have resized)
			let idx = self.index(h);
			let p = self.table[idx].len() - 1;
			return &mut self.table[idx][p].2;
		}
		let (i, p) = self.find(&k).unwrap();
		&mut self.table[i][p].2
	}

	pub fn clear(&mut self) {
		for c in self.table.iter_mut() {
			c.clear();
		}
		self.len = 0;
	}

	/// Iteration in Java's order: bucket index, then chain order.
	pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
		self.table.iter().flatten().map(|e| (&e.1, &e.2))
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
		self.table.iter_mut().flatten().map(|e| (&e.1, &mut e.2))
	}

	pub fn keys(&self) -> impl Iterator<Item = &K> {
		self.iter().map(|(k, _)| k)
	}

	pub fn values(&self) -> impl Iterator<Item = &V> {
		self.iter().map(|(_, v)| v)
	}

	pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
		self.iter_mut().map(|(_, v)| v)
	}

	/// `entrySet().removeIf` / `values().removeIf`.
	pub fn retain(&mut self, mut f: impl FnMut(&K, &mut V) -> bool) {
		for c in self.table.iter_mut() {
			c.retain_mut(|e| f(&e.1, &mut e.2));
		}
		self.len = self.table.iter().map(Vec::len).sum();
	}
}

/// `java.util.HashSet` (a `HashMap<K, ()>`), same iteration order as Java.
#[derive(Clone, Debug)]
pub struct HashSet<K> {
	map: HashMap<K, ()>,
}

impl<K: JavaHash + Eq> Default for HashSet<K> {
	fn default() -> Self {
		HashSet::new()
	}
}

impl<K: JavaHash + Eq> HashSet<K> {
	pub fn new() -> Self {
		HashSet { map: HashMap::new() }
	}

	pub fn with_capacity(cap: usize) -> Self {
		HashSet { map: HashMap::with_capacity(cap) }
	}

	/// `add`: true if newly added.
	pub fn add(&mut self, k: K) -> bool {
		if self.map.contains_key(&k) {
			return false;
		}
		self.map.insert(k, ());
		true
	}

	pub fn contains<Q: JavaHash + Eq + ?Sized>(&self, k: &Q) -> bool
	where
		K: Borrow<Q>,
	{
		self.map.contains_key(k)
	}

	pub fn remove<Q: JavaHash + Eq + ?Sized>(&mut self, k: &Q) -> bool
	where
		K: Borrow<Q>,
	{
		self.map.remove(k).is_some()
	}

	pub fn len(&self) -> usize {
		self.map.len()
	}

	pub fn is_empty(&self) -> bool {
		self.map.is_empty()
	}

	pub fn clear(&mut self) {
		self.map.clear()
	}

	pub fn iter(&self) -> impl Iterator<Item = &K> {
		self.map.keys()
	}

	pub fn retain(&mut self, mut f: impl FnMut(&K) -> bool) {
		self.map.retain(|k, _| f(k))
	}
}

/// `ConcurrentHashMap` (single-threaded port, PORTING.md decision 1). Lookups behave like Java's;
/// null keys/values (Java NPE) can't be expressed. Iteration order is `HashMap`'s, which differs
/// from Java's `ConcurrentHashMap` after a resize: a site that iterates one into output needs a
/// `DIVERGENCES.md` entry. `entrySet().removeIf` → `retain`.
pub type ConcurrentHashMap<K, V> = HashMap<K, V>;

/// A Java enum usable in `EnumSet` (ordinal order, bitset like `RegularEnumSet`).
pub trait JavaEnum: Copy + 'static {
	const VALUES: &'static [Self];
	fn ordinal(self) -> usize;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EnumSet<E: JavaEnum> {
	bits: u64,
	_e: PhantomData<E>,
}

impl<E: JavaEnum> Default for EnumSet<E> {
	fn default() -> Self {
		EnumSet::none_of()
	}
}

impl<E: JavaEnum> EnumSet<E> {
	pub fn none_of() -> Self {
		assert!(E::VALUES.len() <= 64, "EnumSet over 64 constants is not supported");
		EnumSet { bits: 0, _e: PhantomData }
	}

	pub fn add(&mut self, e: E) -> bool {
		let b = 1u64 << e.ordinal();
		let added = self.bits & b == 0;
		self.bits |= b;
		added
	}

	pub fn remove(&mut self, e: E) -> bool {
		let b = 1u64 << e.ordinal();
		let had = self.bits & b != 0;
		self.bits &= !b;
		had
	}

	pub fn contains(&self, e: E) -> bool {
		self.bits & (1u64 << e.ordinal()) != 0
	}

	pub fn add_all(&mut self, other: &EnumSet<E>) {
		self.bits |= other.bits;
	}

	pub fn clear(&mut self) {
		self.bits = 0;
	}

	pub fn len(&self) -> usize {
		self.bits.count_ones() as usize
	}

	pub fn is_empty(&self) -> bool {
		self.bits == 0
	}

	/// Ordinal order, as Java.
	pub fn iter(&self) -> impl Iterator<Item = E> + '_ {
		E::VALUES.iter().copied().filter(move |e| self.contains(*e))
	}
}

/// `IdentityHashMap` used for lookup. Java's iteration order is identity-hash based and varies per
/// run (JAVA-NONDET); this one iterates in insertion order (DIVERGENCES.md).
pub type IdentityMap<K, V> = indexmap::IndexMap<K, V>;

/// `LinkedHashMap` / `LinkedHashSet`: insertion order (use `shift_remove` for Java `remove`).
pub type LinkedHashMap<K, V> = indexmap::IndexMap<K, V>;
pub type LinkedHashSet<K> = indexmap::IndexSet<K>;

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn java_hashmap_iteration_order() {
		// Verified on JDK 25: new HashMap<Integer,Integer>(); put 100, 3, 17, 33, 1 -> keySet [17, 33, 1, 3, 100]
		let mut m = HashMap::new();
		for k in [100, 3, 17, 33, 1] {
			m.insert(k, k);
		}
		assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![17, 33, 1, 3, 100]);
		// Java: HashSet<String> of "b","a","c","aa" -> [aa, a, b, c]
		let mut s = HashSet::new();
		for k in ["b", "a", "c", "aa"] {
			s.add(crate::java::JStr::from(k));
		}
		let order: Vec<String> = s.iter().map(|j| j.to_string()).collect();
		assert_eq!(order, vec!["aa", "a", "b", "c"]);
	}

	#[test]
	fn resize_keeps_java_order() {
		// Java: put 0..=20 in order (forces resize 16 -> 32 at the 13th put) -> ascending order
		let mut m = HashMap::new();
		for k in (0..=20).rev() {
			m.insert(k, ());
		}
		assert_eq!(m.keys().copied().collect::<Vec<_>>(), (0..=20).collect::<Vec<_>>());
		*m.compute_if_absent(99, |_| ()) = ();
		assert!(m.contains_key(&99));
		assert_eq!(m.len(), 22);
	}
}

// Shim modules that ports reach through java::util (see enum_map.rs, zip.rs, lang.rs).
pub use super::enum_map::EnumMap;
pub use super::lang::Arrays;
pub use super::zip;
pub use super::props::Properties;
