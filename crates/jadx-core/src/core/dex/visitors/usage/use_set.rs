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
