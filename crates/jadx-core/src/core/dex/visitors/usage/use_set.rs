// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/usage/UseSet.java

use std::any::{Any, TypeId};
use std::hash::Hash;

use crate::core::dex::nodes::class_node::ClassNodeKey;
use crate::core::dex::nodes::method_node::MethodNodeKey;
use crate::java::JavaHash;
use crate::java::util::{FxBuildHasher, FxLinkedHashMap, HashMap, HashSet};

type FxHashSet<V> = std::collections::HashSet<V, FxBuildHasher>;

// JAVA: public class UseSet<K, V>
pub struct UseSet<K, V> {
	// JAVA: private final Map<K, Set<V>> useMap = new HashMap<>();
	use_map: HashMap<K, HashSet<V>>,
}

impl<K: JavaHash + Eq + 'static, V: JavaHash + Eq + 'static> UseSet<K, V> {
	// JAVA: implicit default constructor
	pub fn new() -> Self {
		UseSet { use_map: HashMap::new() }
	}

	// JAVA: public void add(K obj, V use)
	pub fn add(&mut self, obj: K, use_: V) {
		// JAVA: if (obj == use) { return; }  — Java reference identity between two type variables.
		// K and V are the same key type in 4 of 7 instantiations (clsDeps, clsUsage, mthUsage,
		// mthUses: ClassNodeKey/ClassNodeKey, MethodNodeKey/MethodNodeKey), so the self-exclusion
		// is live there; with distinct types (clsUseInMth, fieldUsage, unresolvedMthUsage) the
		// references can never be the same object. Reference identity is the arena id of the node
		// (not the keys' `==`, which is ClassNode/MethodNode equals and can match distinct nodes).
		let obj_any = &obj as &dyn Any;
		let use_any = &use_ as &dyn Any;
		let same_object = if let (Some(a), Some(b)) =
			(obj_any.downcast_ref::<ClassNodeKey>(), use_any.downcast_ref::<ClassNodeKey>())
		{
			a.id == b.id
		} else if let (Some(a), Some(b)) =
			(obj_any.downcast_ref::<MethodNodeKey>(), use_any.downcast_ref::<MethodNodeKey>())
		{
			a.id == b.id
		} else {
			// other key types: fall back to equality when K and V are the same type
			obj_any.downcast_ref::<V>().is_some_and(|o| *o == use_)
		};
		if same_object {
			// self excluded
			return;
		}
		// JAVA: Set<V> set = useMap.computeIfAbsent(obj, k -> new HashSet<>());
		let set = self.use_map.compute_if_absent(obj, |_k| HashSet::new());
		// JAVA: set.add(use);
		set.add(use_);
	}

	/// Not Java API: a `useMap.computeIfAbsent(obj, ..)` on a key that is already present (no
	/// insert). It only reproduces the resize that Java's `computeIfAbsent` performs at its start
	/// when a previous insert left `size > threshold`; see `IdUseSet::to_java`.
	fn touch(&mut self, obj: K) {
		self.use_map.compute_if_absent(obj, |_k| HashSet::new());
	}

	// JAVA: public Set<V> get(K obj)
	pub fn get(&self, obj: K) -> Option<&HashSet<V>> {
		self.use_map.get(&obj)
	}

	// JAVA: public Set<V> getOrDefault(K obj, Set<V> defaultValue)
	pub fn get_or_default<'a>(&'a self, obj: K, default_value: &'a HashSet<V>) -> &'a HashSet<V> {
		self.use_map.get(&obj).unwrap_or(default_value)
	}

	// JAVA: public void visit(BiConsumer<K, Set<V>> consumer)
	pub fn visit(&self, mut consumer: impl FnMut(&K, &HashSet<V>)) {
		// JAVA: for (Map.Entry<K, Set<V>> entry : useMap.entrySet())
		for (k, v) in self.use_map.iter() {
			// JAVA: consumer.accept(entry.getKey(), entry.getValue());
			consumer(k, v);
		}
	}
}

/// Not a Java type: the fast accumulator behind `UsageInfo`'s use sets (`UsageInfoVisitor`
/// performance; Java-observable behavior unchanged).
///
/// Java's `UseSet<K, V>` is a `HashMap<K, HashSet<V>>` keyed by node `equals`/`hashCode`. This
/// keeps the same adds keyed by bare arena IDs (`K`/`V` = `ClassId`, `MethodId`, `FieldId`,
/// `MethodInfoId`), deduplicated by ID (Java reference identity), in first-insertion order, each
/// with the global sequence number of its add. Everything Java observes is a function of that
/// sequence:
/// - a Java `HashSet` / `HashMap` layout depends only on its sequence of structural inserts (an
///   `add`/`computeIfAbsent` of a present element changes nothing, except that a
///   `computeIfAbsent` first performs a resize left pending by an earlier insert); an add that is a
///   duplicate by ID is also a duplicate under `equals`, so replaying the ID-deduplicated adds in
///   sequence order (plus one trailing `computeIfAbsent` when the last add was a dropped duplicate)
///   rebuilds the exact Java `UseSet` (`to_java`);
/// - `keys_in_java_order` replays only the key inserts, which is enough for the Java key iteration
///   order when no two distinct keys are Java-`equals`.
pub struct IdUseSet<K, V> {
	map: FxLinkedHashMap<K, IdUses<V>>,
	/// Sequence number of the next stored add.
	seq: u32,
	/// The last non-self add was a duplicate (K, V) pair (not stored, so not replayed).
	trailing_dup: bool,
	/// The last non-self add was for an already present key (no key insert).
	trailing_key_call: bool,
}

/// The uses of one key: (use, add sequence number) in first-insertion order, deduplicated by ID.
pub struct IdUses<V> {
	list: Vec<(V, u32)>,
	/// Lookup index, built once the list outgrows a linear scan.
	index: Option<FxHashSet<V>>,
}

const ID_USES_LINEAR_MAX: usize = 16;

impl<V: Copy + Eq + Hash> IdUses<V> {
	fn new() -> Self {
		IdUses { list: Vec::new(), index: None }
	}

	/// Returns true if `v` was not present.
	fn add(&mut self, v: V, seq: u32) -> bool {
		match self.index.as_mut() {
			Some(index) => {
				if !index.insert(v) {
					return false;
				}
			}
			None => {
				if self.list.iter().any(|e| e.0 == v) {
					return false;
				}
				if self.list.len() >= ID_USES_LINEAR_MAX {
					let mut index: FxHashSet<V> =
						FxHashSet::with_capacity_and_hasher(self.list.len() * 2, FxBuildHasher::default());
					index.extend(self.list.iter().map(|e| e.0));
					index.insert(v);
					self.index = Some(index);
				}
			}
		}
		self.list.push((v, seq));
		true
	}

	/// The uses in first-insertion order.
	pub fn ids(&self) -> impl Iterator<Item = V> + '_ {
		self.list.iter().map(|e| e.0)
	}

	pub fn len(&self) -> usize {
		self.list.len()
	}
}

impl<K: Copy + Eq + Hash + 'static, V: Copy + Eq + Hash + 'static> IdUseSet<K, V> {
	pub fn new() -> Self {
		IdUseSet { map: FxLinkedHashMap::default(), seq: 0, trailing_dup: false, trailing_key_call: false }
	}

	/// Java `UseSet.add(K obj, V use)`, by ID.
	pub fn add(&mut self, obj: K, use_: V) {
		// JAVA: if (obj == use) { return; } — reference identity = same arena ID; only possible
		// when K and V are the same ID type.
		if TypeId::of::<K>() == TypeId::of::<V>() && (&obj as &dyn Any).downcast_ref::<V>() == Some(&use_) {
			return;
		}
		let seq = self.seq;
		let entry = self.map.entry(obj);
		let new_key = matches!(entry, indexmap::map::Entry::Vacant(_));
		let uses = entry.or_insert_with(IdUses::new);
		if uses.add(use_, seq) {
			self.seq += 1;
			self.trailing_dup = false;
		} else {
			self.trailing_dup = true;
		}
		self.trailing_key_call = !new_key;
	}

	/// The uses of `obj` (by ID), if any.
	pub fn get(&self, obj: K) -> Option<&IdUses<V>> {
		self.map.get(&obj)
	}

	/// Keys (by ID) in first-insertion order with their uses.
	pub fn iter(&self) -> impl Iterator<Item = (K, &IdUses<V>)> {
		self.map.iter().map(|(k, v)| (*k, v))
	}

	/// The keys in Java `useMap` iteration order, or `None` if two distinct key IDs are
	/// Java-`equals` (Java merged their sets: use `to_java`). Replays the key inserts in order into
	/// a Java `HashMap` (`kf` makes the Java key).
	pub fn keys_in_java_order<KK: JavaHash + Eq>(&self, kf: impl Fn(K) -> KK) -> Option<Vec<K>> {
		let mut java: HashMap<KK, K> = HashMap::new();
		let mut last: Option<KK> = None;
		for (&k, _) in self.map.iter() {
			let mut inserted = false;
			java.compute_if_absent(kf(k), |_| {
				inserted = true;
				k
			});
			if !inserted {
				return None;
			}
			last = Some(kf(k));
		}
		if self.trailing_key_call {
			if let Some(last) = last {
				java.compute_if_absent(last, |_| unreachable!());
			}
		}
		Some(java.values().copied().collect())
	}

	/// Rebuilds the Java `UseSet` exactly: the stored adds replayed in sequence order.
	pub fn to_java<KK, VK>(&self, kf: impl Fn(K) -> KK, vf: impl Fn(V) -> VK) -> UseSet<KK, VK>
	where
		KK: JavaHash + Eq + Clone + 'static,
		VK: JavaHash + Eq + 'static,
	{
		let mut adds: Vec<(u32, K, V)> = Vec::with_capacity(self.seq as usize);
		for (&k, uses) in self.map.iter() {
			adds.extend(uses.list.iter().map(|&(v, seq)| (seq, k, v)));
		}
		adds.sort_unstable_by_key(|e| e.0);
		let mut java: UseSet<KK, VK> = UseSet::new();
		let mut last: Option<KK> = None;
		for &(_, k, v) in adds.iter() {
			let kk = kf(k);
			last = Some(kk.clone());
			java.add(kk, vf(v));
		}
		if self.trailing_dup {
			if let Some(last) = last {
				java.touch(last);
			}
		}
		java
	}
}
