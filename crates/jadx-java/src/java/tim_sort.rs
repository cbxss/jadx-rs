//! `java.util.TimSort` (OpenJDK), the algorithm behind `List.sort` / `Collections.sort` /
//! `Arrays.sort(T[], Comparator)`.
//!
//! For a consistent comparator any stable sort gives the same order, but jadx has comparators that
//! are not a total order (most pairs compare equal, not transitive). For those the result depends on
//! exactly which pairs the algorithm compares, so this is a step-for-step port: same run detection,
//! binary insertion sort below `MIN_MERGE`, merge stack invariants, galloping and `minGallop`
//! adaptation. Like the JDK it throws `IllegalArgumentException("Comparison method violates its
//! general contract!")` when a merge detects an inconsistent comparator.
//!
//! The algorithm permutes indices into the input (`usize`, freely copyable, which Java's reference
//! array semantics need for the temp array) and the elements are moved once at the end, so no
//! `T: Clone` bound is needed. Temp-array sizing (`ensureCapacity`) does not affect the order and
//! is not reproduced.

use std::cmp::Ordering;

use super::exceptions::{throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION};

const MIN_MERGE: usize = 32;
const MIN_GALLOP: usize = 7;

/// Sorts `v` like Java `list.sort(c)` on an `ArrayList` (`Arrays.sort(a, 0, size, c)` -> TimSort).
pub fn sort_by<T>(v: &mut Vec<T>, mut cmp: impl FnMut(&T, &T) -> Ordering) {
	let n = v.len();
	if n < 2 {
		return;
	}
	let mut idx: Vec<usize> = (0..n).collect();
	let result = {
		let items: &Vec<T> = v;
		let idx_ref = &mut idx;
		std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
			let mut c = |a: usize, b: usize| cmp(&items[a], &items[b]);
			sort_indices(idx_ref, &mut c);
		}))
	};
	match result {
		Ok(()) => apply_permutation(v, idx),
		Err(payload) => {
			// Java sorts `elementData` in place, so a throw (from the comparator or the "violates
			// its general contract" check) leaves the list partly sorted: `idx` holds exactly what
			// Java's array holds at that point. Mid-merge it can hold duplicate references (the
			// run being merged still lives in `tmp`); that state cannot be built without
			// `T: Clone`, so then the list keeps its original order.
			if is_permutation(&idx) {
				apply_permutation(v, idx);
			}
			std::panic::resume_unwind(payload);
		}
	}
}

fn is_permutation(idx: &[usize]) -> bool {
	let mut seen = vec![false; idx.len()];
	for &i in idx {
		if i >= seen.len() || seen[i] {
			return false;
		}
		seen[i] = true;
	}
	true
}

fn apply_permutation<T>(v: &mut Vec<T>, idx: Vec<usize>) {
	let mut slots: Vec<Option<T>> = std::mem::take(v).into_iter().map(Some).collect();
	v.extend(idx.into_iter().map(|i| slots[i].take().expect("permutation index used twice")));
}

/// Java `static <T> void sort(T[] a, int lo, int hi, Comparator<? super T> c, ...)` over the whole
/// array.
fn sort_indices(a: &mut [usize], c: &mut dyn FnMut(usize, usize) -> Ordering) {
	let mut lo = 0usize;
	let hi = a.len();
	let mut n_remaining = hi - lo;
	if n_remaining < 2 {
		return;
	}
	// If array is small, do a "mini-TimSort" with no merges
	if n_remaining < MIN_MERGE {
		let init_run_len = count_run_and_make_ascending(a, lo, hi, c);
		binary_sort(a, lo, hi, lo + init_run_len, c);
		return;
	}
	let mut ts = TimSort { tmp: Vec::new(), run_base: Vec::new(), run_len: Vec::new(), min_gallop: MIN_GALLOP };
	let min_run = min_run_length(n_remaining);
	loop {
		// Identify next run
		let mut run_len = count_run_and_make_ascending(a, lo, hi, c);
		// If run is short, extend to min(minRun, nRemaining)
		if run_len < min_run {
			let force = if n_remaining <= min_run { n_remaining } else { min_run };
			binary_sort(a, lo, lo + force, lo + run_len, c);
			run_len = force;
		}
		// Push run onto pending-run stack, and maybe merge
		ts.push_run(lo, run_len);
		ts.merge_collapse(a, c);
		// Advance to find next run
		lo += run_len;
		n_remaining -= run_len;
		if n_remaining == 0 {
			break;
		}
	}
	// Merge all remaining runs to complete sort
	ts.merge_force_collapse(a, c);
}

fn lt(c: &mut dyn FnMut(usize, usize) -> Ordering, x: usize, y: usize) -> bool {
	c(x, y) == Ordering::Less
}

fn gt(c: &mut dyn FnMut(usize, usize) -> Ordering, x: usize, y: usize) -> bool {
	c(x, y) == Ordering::Greater
}

/// Java `private static <T> void binarySort(T[] a, int lo, int hi, int start, Comparator c)`.
fn binary_sort(a: &mut [usize], lo: usize, hi: usize, mut start: usize, c: &mut dyn FnMut(usize, usize) -> Ordering) {
	if start == lo {
		start += 1;
	}
	while start < hi {
		let pivot = a[start];
		let mut left = lo;
		let mut right = start;
		while left < right {
			let mid = (left + right) >> 1;
			if lt(c, pivot, a[mid]) {
				right = mid;
			} else {
				left = mid + 1;
			}
		}
		// shift a[left..start) right by one
		a.copy_within(left..start, left + 1);
		a[left] = pivot;
		start += 1;
	}
}

/// Java `private static <T> int countRunAndMakeAscending(T[] a, int lo, int hi, Comparator c)`.
fn count_run_and_make_ascending(a: &mut [usize], lo: usize, hi: usize, c: &mut dyn FnMut(usize, usize) -> Ordering) -> usize {
	let mut run_hi = lo + 1;
	if run_hi == hi {
		return 1;
	}
	// Find end of run, and reverse range if descending
	let first_lt = lt(c, a[run_hi], a[lo]);
	run_hi += 1;
	if first_lt {
		// Descending
		while run_hi < hi && lt(c, a[run_hi], a[run_hi - 1]) {
			run_hi += 1;
		}
		a[lo..run_hi].reverse();
	} else {
		// Ascending
		while run_hi < hi && !lt(c, a[run_hi], a[run_hi - 1]) {
			run_hi += 1;
		}
	}
	run_hi - lo
}

/// Java `private static int minRunLength(int n)`.
fn min_run_length(mut n: usize) -> usize {
	let mut r = 0;
	while n >= MIN_MERGE {
		r |= n & 1;
		n >>= 1;
	}
	n + r
}

/// Java `private static <T> int gallopLeft(T key, T[] a, int base, int len, int hint, Comparator c)`;
/// `a` is the array the run lives in (the main array or `tmp`).
fn gallop_left(key: usize, a: &[usize], base: usize, len: usize, hint: usize, c: &mut dyn FnMut(usize, usize) -> Ordering) -> usize {
	let mut last_ofs: isize = 0;
	let mut ofs: isize = 1;
	let hint_i = hint as isize;
	let len_i = len as isize;
	if gt(c, key, a[base + hint]) {
		// Gallop right until a[base+hint+lastOfs] < key <= a[base+hint+ofs]
		let max_ofs = len_i - hint_i;
		while ofs < max_ofs && gt(c, key, a[(base as isize + hint_i + ofs) as usize]) {
			last_ofs = ofs;
			ofs = (ofs << 1) + 1;
		}
		if ofs > max_ofs {
			ofs = max_ofs;
		}
		// Make offsets relative to base
		last_ofs += hint_i;
		ofs += hint_i;
	} else {
		// key <= a[base + hint]
		// Gallop left until a[base+hint-ofs] < key <= a[base+hint-lastOfs]
		let max_ofs = hint_i + 1;
		while ofs < max_ofs && !gt(c, key, a[(base as isize + hint_i - ofs) as usize]) {
			last_ofs = ofs;
			ofs = (ofs << 1) + 1;
		}
		if ofs > max_ofs {
			ofs = max_ofs;
		}
		// Make offsets relative to base
		let tmp = last_ofs;
		last_ofs = hint_i - ofs;
		ofs = hint_i - tmp;
	}
	// Now a[base+lastOfs] < key <= a[base+ofs], so key belongs somewhere to the right of
	// lastOfs but no farther right than ofs. Do a binary search.
	last_ofs += 1;
	while last_ofs < ofs {
		let m = last_ofs + ((ofs - last_ofs) >> 1);
		if gt(c, key, a[(base as isize + m) as usize]) {
			last_ofs = m + 1; // a[base + m] < key
		} else {
			ofs = m; // key <= a[base + m]
		}
	}
	ofs as usize
}

/// Java `private static <T> int gallopRight(T key, T[] a, int base, int len, int hint, Comparator c)`.
fn gallop_right(key: usize, a: &[usize], base: usize, len: usize, hint: usize, c: &mut dyn FnMut(usize, usize) -> Ordering) -> usize {
	let mut ofs: isize = 1;
	let mut last_ofs: isize = 0;
	let hint_i = hint as isize;
	let len_i = len as isize;
	if lt(c, key, a[base + hint]) {
		// Gallop left until a[b+hint - ofs] <= key < a[b+hint - lastOfs]
		let max_ofs = hint_i + 1;
		while ofs < max_ofs && lt(c, key, a[(base as isize + hint_i - ofs) as usize]) {
			last_ofs = ofs;
			ofs = (ofs << 1) + 1;
		}
		if ofs > max_ofs {
			ofs = max_ofs;
		}
		// Make offsets relative to b
		let tmp = last_ofs;
		last_ofs = hint_i - ofs;
		ofs = hint_i - tmp;
	} else {
		// a[b + hint] <= key
		// Gallop right until a[b+hint + lastOfs] <= key < a[b+hint + ofs]
		let max_ofs = len_i - hint_i;
		while ofs < max_ofs && !lt(c, key, a[(base as isize + hint_i + ofs) as usize]) {
			last_ofs = ofs;
			ofs = (ofs << 1) + 1;
		}
		if ofs > max_ofs {
			ofs = max_ofs;
		}
		// Make offsets relative to b
		last_ofs += hint_i;
		ofs += hint_i;
	}
	// Now a[b + lastOfs] <= key < a[b + ofs], so key belongs somewhere to the right of
	// lastOfs but no farther right than ofs. Do a binary search.
	last_ofs += 1;
	while last_ofs < ofs {
		let m = last_ofs + ((ofs - last_ofs) >> 1);
		if lt(c, key, a[(base as isize + m) as usize]) {
			ofs = m; // key < a[b + m]
		} else {
			last_ofs = m + 1; // a[b + m] <= key
		}
	}
	ofs as usize
}

fn contract_violation() -> ! {
	throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Comparison method violates its general contract!".to_string()))
}

/// The per-sort state of a Java `TimSort` instance.
struct TimSort {
	tmp: Vec<usize>,
	run_base: Vec<usize>,
	run_len: Vec<usize>,
	min_gallop: usize,
}

impl TimSort {
	fn stack_size(&self) -> usize {
		self.run_base.len()
	}

	/// Java `private void pushRun(int runBase, int runLen)`.
	fn push_run(&mut self, run_base: usize, run_len: usize) {
		self.run_base.push(run_base);
		self.run_len.push(run_len);
	}

	/// Java `private void mergeCollapse()`.
	fn merge_collapse(&mut self, a: &mut [usize], c: &mut dyn FnMut(usize, usize) -> Ordering) {
		while self.stack_size() > 1 {
			let mut n = self.stack_size() - 2;
			let rl = &self.run_len;
			if (n > 0 && rl[n - 1] <= rl[n] + rl[n + 1]) || (n > 1 && rl[n - 2] <= rl[n] + rl[n - 1]) {
				if rl[n - 1] < rl[n + 1] {
					n -= 1;
				}
			} else if rl[n] > rl[n + 1] {
				break; // Invariant is established
			}
			self.merge_at(a, n, c);
		}
	}

	/// Java `private void mergeForceCollapse()`.
	fn merge_force_collapse(&mut self, a: &mut [usize], c: &mut dyn FnMut(usize, usize) -> Ordering) {
		while self.stack_size() > 1 {
			let mut n = self.stack_size() - 2;
			if n > 0 && self.run_len[n - 1] < self.run_len[n + 1] {
				n -= 1;
			}
			self.merge_at(a, n, c);
		}
	}

	/// Java `private void mergeAt(int i)`.
	fn merge_at(&mut self, a: &mut [usize], i: usize, c: &mut dyn FnMut(usize, usize) -> Ordering) {
		let mut base1 = self.run_base[i];
		let mut len1 = self.run_len[i];
		let base2 = self.run_base[i + 1];
		let mut len2 = self.run_len[i + 1];

		// Record the length of the combined runs; if i is the 3rd-last run now, also slide over the
		// last run (which isn't involved in this merge). The current run (i+1) goes away in any case.
		self.run_len[i] = len1 + len2;
		if i + 3 == self.stack_size() {
			self.run_base[i + 1] = self.run_base[i + 2];
			self.run_len[i + 1] = self.run_len[i + 2];
		}
		self.run_base.pop();
		self.run_len.pop();

		// Find where the first element of run2 goes in run1. Prior elements in run1 can be
		// ignored (because they're already in place).
		let k = gallop_right(a[base2], a, base1, len1, 0, c);
		base1 += k;
		len1 -= k;
		if len1 == 0 {
			return;
		}

		// Find where the last element of run1 goes in run2. Subsequent elements in run2 can be
		// ignored (because they're already in place).
		len2 = gallop_left(a[base1 + len1 - 1], a, base2, len2, len2 - 1, c);
		if len2 == 0 {
			return;
		}

		// Merge remaining runs, using tmp array with min(len1, len2) elements
		if len1 <= len2 {
			self.merge_lo(a, base1, len1, base2, len2, c);
		} else {
			self.merge_hi(a, base1, len1, base2, len2, c);
		}
	}

	/// Java `private void mergeLo(int base1, int len1, int base2, int len2)`.
	fn merge_lo(
		&mut self,
		a: &mut [usize],
		base1: usize,
		mut len1: usize,
		base2: usize,
		mut len2: usize,
		c: &mut dyn FnMut(usize, usize) -> Ordering,
	) {
		// Copy first run into temp array
		self.tmp.clear();
		self.tmp.extend_from_slice(&a[base1..base1 + len1]);
		let tmp = std::mem::take(&mut self.tmp);
		let mut cursor1 = 0usize; // Indexes into tmp array
		let mut cursor2 = base2; // Indexes int a
		let mut dest = base1; // Indexes int a

		// Move first element of second run and deal with degenerate cases
		a[dest] = a[cursor2];
		dest += 1;
		cursor2 += 1;
		len2 -= 1;
		if len2 == 0 {
			a[dest..dest + len1].copy_from_slice(&tmp[cursor1..cursor1 + len1]);
			self.tmp = tmp;
			return;
		}
		if len1 == 1 {
			a.copy_within(cursor2..cursor2 + len2, dest);
			a[dest + len2] = tmp[cursor1]; // Last elt of run 1 to end of merge
			self.tmp = tmp;
			return;
		}

		let mut min_gallop = self.min_gallop as isize;
		'outer: loop {
			let mut count1: usize = 0; // Number of times in a row that first run won
			let mut count2: usize = 0; // Number of times in a row that second run won

			// Do the straightforward thing until (if ever) one run starts winning consistently.
			loop {
				if lt(c, a[cursor2], tmp[cursor1]) {
					a[dest] = a[cursor2];
					dest += 1;
					cursor2 += 1;
					count2 += 1;
					count1 = 0;
					len2 -= 1;
					if len2 == 0 {
						break 'outer;
					}
				} else {
					a[dest] = tmp[cursor1];
					dest += 1;
					cursor1 += 1;
					count1 += 1;
					count2 = 0;
					len1 -= 1;
					if len1 == 1 {
						break 'outer;
					}
				}
				if ((count1 | count2) as isize) >= min_gallop {
					break;
				}
			}

			// One run is winning so consistently that galloping may be a huge win. So try that,
			// and continue galloping until (if ever) neither run appears to be winning consistently.
			loop {
				count1 = gallop_right(a[cursor2], &tmp, cursor1, len1, 0, c);
				if count1 != 0 {
					a[dest..dest + count1].copy_from_slice(&tmp[cursor1..cursor1 + count1]);
					dest += count1;
					cursor1 += count1;
					len1 -= count1;
					if len1 <= 1 {
						// len1 == 1 || len1 == 0
						break 'outer;
					}
				}
				a[dest] = a[cursor2];
				dest += 1;
				cursor2 += 1;
				len2 -= 1;
				if len2 == 0 {
					break 'outer;
				}

				count2 = gallop_left(tmp[cursor1], a, cursor2, len2, 0, c);
				if count2 != 0 {
					a.copy_within(cursor2..cursor2 + count2, dest);
					dest += count2;
					cursor2 += count2;
					len2 -= count2;
					if len2 == 0 {
						break 'outer;
					}
				}
				a[dest] = tmp[cursor1];
				dest += 1;
				cursor1 += 1;
				len1 -= 1;
				if len1 == 1 {
					break 'outer;
				}
				min_gallop -= 1;
				if !(count1 >= MIN_GALLOP || count2 >= MIN_GALLOP) {
					break;
				}
			}
			if min_gallop < 0 {
				min_gallop = 0;
			}
			min_gallop += 2; // Penalize for leaving gallop mode
		} // End of "outer" loop
		self.min_gallop = if min_gallop < 1 { 1 } else { min_gallop as usize }; // Write back to field

		if len1 == 1 {
			a.copy_within(cursor2..cursor2 + len2, dest);
			a[dest + len2] = tmp[cursor1]; //  Last elt of run 1 to end of merge
		} else if len1 == 0 {
			contract_violation();
		} else {
			a[dest..dest + len1].copy_from_slice(&tmp[cursor1..cursor1 + len1]);
		}
		self.tmp = tmp;
	}

	/// Java `private void mergeHi(int base1, int len1, int base2, int len2)`.
	///
	/// Cursors are kept as `isize` because Java lets them reach `base - 1` (= -1 for base 0).
	fn merge_hi(
		&mut self,
		a: &mut [usize],
		base1: usize,
		mut len1: usize,
		base2: usize,
		mut len2: usize,
		c: &mut dyn FnMut(usize, usize) -> Ordering,
	) {
		// Copy second run into temp array
		self.tmp.clear();
		self.tmp.extend_from_slice(&a[base2..base2 + len2]);
		let tmp = std::mem::take(&mut self.tmp);
		let tmp_base: isize = 0;
		let mut cursor1: isize = (base1 + len1) as isize - 1; // Indexes into a
		let mut cursor2: isize = tmp_base + len2 as isize - 1; // Indexes into tmp array
		let mut dest: isize = (base2 + len2) as isize - 1; // Indexes into a

		macro_rules! at {
			($i:expr) => {
				($i) as usize
			};
		}

		// Move last element of first run and deal with degenerate cases
		a[at!(dest)] = a[at!(cursor1)];
		dest -= 1;
		cursor1 -= 1;
		len1 -= 1;
		if len1 == 0 {
			let d = at!(dest - (len2 as isize - 1));
			a[d..d + len2].copy_from_slice(&tmp[at!(tmp_base)..at!(tmp_base) + len2]);
			self.tmp = tmp;
			return;
		}
		if len2 == 1 {
			dest -= len1 as isize;
			cursor1 -= len1 as isize;
			a.copy_within(at!(cursor1 + 1)..at!(cursor1 + 1) + len1, at!(dest + 1));
			a[at!(dest)] = tmp[at!(cursor2)];
			self.tmp = tmp;
			return;
		}

		let mut min_gallop = self.min_gallop as isize;
		'outer: loop {
			let mut count1: usize = 0; // Number of times in a row that first run won
			let mut count2: usize = 0; // Number of times in a row that second run won

			// Do the straightforward thing until (if ever) one run appears to win consistently.
			loop {
				if lt(c, tmp[at!(cursor2)], a[at!(cursor1)]) {
					a[at!(dest)] = a[at!(cursor1)];
					dest -= 1;
					cursor1 -= 1;
					count1 += 1;
					count2 = 0;
					len1 -= 1;
					if len1 == 0 {
						break 'outer;
					}
				} else {
					a[at!(dest)] = tmp[at!(cursor2)];
					dest -= 1;
					cursor2 -= 1;
					count2 += 1;
					count1 = 0;
					len2 -= 1;
					if len2 == 1 {
						break 'outer;
					}
				}
				if ((count1 | count2) as isize) >= min_gallop {
					break;
				}
			}

			// One run is winning so consistently that galloping may be a huge win. So try that,
			// and continue galloping until (if ever) neither run appears to be winning consistently.
			loop {
				count1 = len1 - gallop_right(tmp[at!(cursor2)], a, base1, len1, len1 - 1, c);
				if count1 != 0 {
					dest -= count1 as isize;
					cursor1 -= count1 as isize;
					len1 -= count1;
					a.copy_within(at!(cursor1 + 1)..at!(cursor1 + 1) + count1, at!(dest + 1));
					if len1 == 0 {
						break 'outer;
					}
				}
				a[at!(dest)] = tmp[at!(cursor2)];
				dest -= 1;
				cursor2 -= 1;
				len2 -= 1;
				if len2 == 1 {
					break 'outer;
				}

				count2 = len2 - gallop_left(a[at!(cursor1)], &tmp, at!(tmp_base), len2, len2 - 1, c);
				if count2 != 0 {
					dest -= count2 as isize;
					cursor2 -= count2 as isize;
					len2 -= count2;
					let s = at!(cursor2 + 1);
					let d = at!(dest + 1);
					a[d..d + count2].copy_from_slice(&tmp[s..s + count2]);
					if len2 <= 1 {
						// len2 == 1 || len2 == 0
						break 'outer;
					}
				}
				a[at!(dest)] = a[at!(cursor1)];
				dest -= 1;
				cursor1 -= 1;
				len1 -= 1;
				if len1 == 0 {
					break 'outer;
				}
				min_gallop -= 1;
				if !(count1 >= MIN_GALLOP || count2 >= MIN_GALLOP) {
					break;
				}
			}
			if min_gallop < 0 {
				min_gallop = 0;
			}
			min_gallop += 2; // Penalize for leaving gallop mode
		} // End of "outer" loop
		self.min_gallop = if min_gallop < 1 { 1 } else { min_gallop as usize }; // Write back to field

		if len2 == 1 {
			dest -= len1 as isize;
			cursor1 -= len1 as isize;
			a.copy_within(at!(cursor1 + 1)..at!(cursor1 + 1) + len1, at!(dest + 1));
			a[at!(dest)] = tmp[at!(cursor2)]; // Move first elt of run2 to front of merge
		} else if len2 == 0 {
			contract_violation();
		} else {
			let d = at!(dest - (len2 as isize - 1));
			a[d..d + len2].copy_from_slice(&tmp[at!(tmp_base)..at!(tmp_base) + len2]);
		}
		self.tmp = tmp;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sorts_like_a_stable_sort_for_total_orders() {
		let mut seed: u64 = 0x2545F4914F6CDD1D;
		for n in [0usize, 1, 2, 5, 31, 32, 33, 64, 100, 257, 1000, 5000] {
			for _ in 0..4 {
				let mut v: Vec<(u32, usize)> = (0..n)
					.map(|i| {
						seed ^= seed << 13;
						seed ^= seed >> 7;
						seed ^= seed << 17;
						((seed % 50) as u32, i)
					})
					.collect();
				let mut expected = v.clone();
				expected.sort_by(|a, b| a.0.cmp(&b.0));
				sort_by(&mut v, |a, b| a.0.cmp(&b.0));
				assert_eq!(v, expected);
			}
		}
		// Long ascending/descending runs exercise galloping.
		let mut v: Vec<(u32, usize)> = (0..3000).map(|i| (((i * 7919) % 3000 / 100) as u32, i)).collect();
		v.extend((0..3000).map(|i| ((3000 - i) as u32 / 3, i + 3000)));
		let mut expected = v.clone();
		expected.sort_by(|a, b| a.0.cmp(&b.0));
		sort_by(&mut v, |a, b| a.0.cmp(&b.0));
		assert_eq!(v, expected);
	}
}
