// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/usage/UseSet.java

use std::any::Any;

use crate::core::dex::nodes::class_node::ClassNodeKey;
use crate::core::dex::nodes::method_node::MethodNodeKey;
use crate::java::JavaHash;
use crate::java::util::{HashMap, HashSet};

// JAVA: public class UseSet<K, V>
pub struct UseSet<K, V> {
	// JAVA: private final Map<K, Set<V>> useMap = new HashMap<>();
	use_map: HashMap<K, HashSet<V>>,
}

impl<K: JavaHash + Eq + Clone + 'static, V: JavaHash + Eq + Clone + 'static> UseSet<K, V> {
	// JAVA: implicit default constructor
	pub fn new() -> Self {
		UseSet { use_map: HashMap::new() }
	}

	// JAVA: public void add(K obj, V use)
	//
	// The keys are borrowed (Java passes references): a key is cloned into the map / set only when
	// it is structurally inserted, so an add of a present pair stores and drops nothing.
	pub fn add(&mut self, obj: &K, use_: &V) {
		// JAVA: if (obj == use) { return; }  — Java reference identity between two type variables.
		// K and V are the same key type in 4 of 7 instantiations (clsDeps, clsUsage, mthUsage,
		// mthUses: ClassNodeKey/ClassNodeKey, MethodNodeKey/MethodNodeKey), so the self-exclusion
		// is live there; with distinct types (clsUseInMth, fieldUsage, unresolvedMthUsage) the
		// references can never be the same object. Reference identity is the arena id of the node
		// (not the keys' `==`, which is ClassNode/MethodNode equals and can match distinct nodes).
		let obj_any = obj as &dyn Any;
		let use_any = use_ as &dyn Any;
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
			obj_any.downcast_ref::<V>().is_some_and(|o| o == use_)
		};
		if same_object {
			// self excluded
			return;
		}
		// JAVA: Set<V> set = useMap.computeIfAbsent(obj, k -> new HashSet<>());
		// `computeIfAbsent` first resizes when the table is unallocated or an earlier insert left
		// `size > threshold` (threshold = 3/4 of the power-of-two table length), even when `obj` is
		// present; that resize changes the iteration order, so such a call goes through
		// `compute_if_absent`. Otherwise a present key is found by a borrowed lookup.
		let table_len: usize = self.use_map.table_len();
		let resize_pending: bool = table_len == 0 || self.use_map.len() > table_len * 3 / 4;
		if !resize_pending {
			if let Some(set) = self.use_map.get_mut(obj) {
				add_to_set(set, use_);
				return;
			}
		}
		let set = self.use_map.compute_if_absent(obj.clone(), |_k| HashSet::new());
		add_to_set(set, use_);
	}

	// JAVA: public Set<V> get(K obj)  — the key is borrowed (lookup only)
	pub fn get(&self, obj: &K) -> Option<&HashSet<V>> {
		self.use_map.get(obj)
	}

	// JAVA: public Set<V> getOrDefault(K obj, Set<V> defaultValue)  — the key is borrowed
	pub fn get_or_default<'a>(&'a self, obj: &K, default_value: &'a HashSet<V>) -> &'a HashSet<V> {
		self.use_map.get(obj).unwrap_or(default_value)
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

/// JAVA: `set.add(use)`. `HashSet.add` (`HashMap.put`) changes nothing for a present element (its
/// resize check follows an insert), so a present `use_` is found by a borrowed lookup and only a new
/// one is cloned in.
fn add_to_set<V: JavaHash + Eq + Clone>(set: &mut HashSet<V>, use_: &V) {
	if !set.contains(use_) {
		set.add(use_.clone());
	}
}
