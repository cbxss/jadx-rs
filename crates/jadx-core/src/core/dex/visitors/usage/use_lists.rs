//! Not Java: compact storage for the relations that Java `UsageInfo` keeps in `UseSet`s
//! (`Map<K, Set<V>>`).
//!
//! Java adds every use of every instruction to nested hash sets, and sorts each set when it is
//! applied. Here the uses are appended to one list of ID pairs per relation, and `UseLists::build`
//! groups them by key, sorts each group and removes repeated uses in one go. The lists are the ones
//! Java's `sortedList(set)` returns.

/// Pairs `(key, use)` in the order they were added. Repeats are allowed.
#[derive(Default)]
pub struct UsePairs {
	pairs: Vec<(u32, u32)>,
}

impl UsePairs {
	/// Java `UseSet.add(obj, use)` without its `obj == use` check, which is the caller's.
	#[inline]
	pub fn add(&mut self, key: u32, use_: u32) {
		self.pairs.push((key, use_));
	}

	/// Every added use, with repeats.
	pub fn uses(&self) -> impl Iterator<Item = u32> + '_ {
		self.pairs.iter().map(|p| p.1)
	}

	/// Replace every key by `f(key)`.
	pub fn map_keys(&mut self, mut f: impl FnMut(u32) -> u32) {
		for p in self.pairs.iter_mut() {
			p.0 = f(p.0);
		}
	}
}

/// For each key the sorted list of its uses: the uses of key `k` are
/// `uses[starts[k]..starts[k + 1]]`. A key without uses has an empty list (Java has no entry).
pub struct UseLists {
	starts: Box<[u32]>,
	uses: Box<[u32]>,
}

impl UseLists {
	/// `rank_of(use)`: position of a use in Java's sort order; uses that are `equals` have the same
	/// rank, and the one added first stays (as in a Java `HashSet`).
	pub fn build(pairs: UsePairs, rank_of: impl Fn(u32) -> u32) -> UseLists {
		let pairs = pairs.pairs;
		assert!(pairs.len() < u32::MAX as usize, "too many uses: {}", pairs.len());
		let keys: usize = pairs.iter().map(|p| p.0 as usize + 1).max().unwrap_or(0);
		// Counting sort by key; keeps the order of the uses of one key.
		let mut starts: Vec<u32> = vec![0; keys + 1];
		for p in &pairs {
			starts[p.0 as usize + 1] += 1;
		}
		for i in 0..keys {
			starts[i + 1] += starts[i];
		}
		let mut next: Vec<u32> = starts.clone();
		let mut grouped: Vec<(u32, u32)> = vec![(0, 0); pairs.len()];
		for (key, use_) in pairs {
			let at = &mut next[key as usize];
			grouped[*at as usize] = (rank_of(use_), use_);
			*at += 1;
		}
		drop(next);
		// Sort every group (stable: the first of two equal uses stays first) and drop repeats.
		let mut uses: Vec<u32> = Vec::new();
		let mut start: usize = 0;
		for key in 0..keys {
			let end = starts[key + 1] as usize;
			let group = &mut grouped[start..end];
			group.sort_by_key(|u| u.0);
			starts[key] = uses.len() as u32;
			let mut last_rank: Option<u32> = None;
			for &(rank, use_) in group.iter() {
				if last_rank != Some(rank) {
					uses.push(use_);
					last_rank = Some(rank);
				}
			}
			start = end;
		}
		starts[keys] = uses.len() as u32;
		UseLists { starts: starts.into_boxed_slice(), uses: uses.into_boxed_slice() }
	}

	/// The uses of `key` (Java `getOrDefault(key, emptySet())`, sorted).
	pub fn get(&self, key: u32) -> &[u32] {
		let k = key as usize;
		if k + 1 >= self.starts.len() {
			return &[];
		}
		&self.uses[self.starts[k] as usize..self.starts[k + 1] as usize]
	}

	/// Every key that has uses, with them.
	pub fn iter(&self) -> impl Iterator<Item = (u32, &[u32])> {
		(0..self.starts.len().saturating_sub(1) as u32).map(|k| (k, self.get(k))).filter(|(_, u)| !u.is_empty())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn groups_sorts_and_removes_repeats() {
		let mut p = UsePairs::default();
		for (k, u) in [(3, 7), (1, 5), (3, 2), (1, 5), (3, 7), (3, 9)] {
			p.add(k, u);
		}
		// Reverse order.
		let l = UseLists::build(p, |u| 100 - u);
		assert_eq!(l.get(0), &[] as &[u32]);
		assert_eq!(l.get(1), &[5]);
		assert_eq!(l.get(3), &[9, 7, 2]);
		assert_eq!(l.get(4), &[] as &[u32]);
		assert_eq!(l.iter().map(|(k, u)| (k, u.len())).collect::<Vec<_>>(), [(1, 1), (3, 3)]);
	}

	#[test]
	fn first_of_equal_uses_stays() {
		let mut p = UsePairs::default();
		for u in [8, 4, 9] {
			p.add(0, u);
		}
		// 8 and 9 are equal.
		let l = UseLists::build(p, |u| u / 8);
		assert_eq!(l.get(0), &[4, 8]);
	}

	#[test]
	fn empty() {
		let l = UseLists::build(UsePairs::default(), |u| u);
		assert_eq!(l.get(0), &[] as &[u32]);
		assert_eq!(l.iter().count(), 0);
	}
}
