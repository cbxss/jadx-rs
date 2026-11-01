// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/usage/UseSet.java

use crate::java::JavaHash;
use crate::java::util::{HashMap, HashSet};

// JAVA: public class UseSet<K, V>
pub struct UseSet<K, V> {
	// JAVA: private final Map<K, Set<V>> useMap = new HashMap<>();
	use_map: HashMap<K, HashSet<V>>,
}

impl<K: JavaHash + Eq, V: JavaHash + Eq> UseSet<K, V> {
	// JAVA: implicit default constructor
	pub fn new() -> Self {
		UseSet { use_map: HashMap::new() }
	}

	// JAVA: public void add(K obj, V use)
	pub fn add(&mut self, obj: K, use_: V) {
		// JAVA: if (obj == use) { return; }  — Java reference identity between two type variables.
		// K and V are the same ID type in 4 of 7 instantiations (clsDeps, clsUsage, mthUsage,
		// mthUses: ClassId/ClassId, MethodId/MethodId), so the self-exclusion is live behavior there.
		// The other 3 (clsUseInMth, fieldUsage, unresolvedMthUsage) have distinct ID types.
		// No guide rule covers == between generic type parameters that are arena IDs; blocking
		// guide gap for phase 4/5 (needs a same-object rule for K/V, e.g. an ID-equality trait bound).
		if todo!(
			"UseSet.java:13: needs same-object (==) rule for generic K/V arena IDs; \
			 same type in 4 of 7 instantiations (clsDeps, clsUsage, mthUsage, mthUses)"
		) {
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
