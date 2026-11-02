//! `java.util` collections whose iteration order reaches output.
//!
//! `HashMap`/`HashSet` reproduce `java.util.HashMap` iteration order: power-of-two table,
//! `h ^ (h >>> 16)` spreading, load factor 0.75, new entries appended to their bucket chain, and
//! resize splitting each chain into lo/hi lists that keep relative order. Treeification is
//! modelled too, because it changes the `next` order Java iterates in: a chain reaching
//! `TREEIFY_THRESHOLD + 1` entries resizes a table shorter than `MIN_TREEIFY_CAPACITY`, otherwise
//! becomes a red-black tree bin (`HashMap.TreeNode`) whose root is moved to the front of the chain
//! (`moveRootToFront`) and whose new nodes are linked right after their tree parent
//! (`putTreeVal`). Equal-hash keys are ordered by a deterministic stand-in for
//! `compareComparables`/`tieBreakOrder` (DIVERGENCES.md).

use std::borrow::Borrow;
use std::marker::PhantomData;

use super::hash::JavaHash;

/// Stack size for threads started through the `java.lang.Thread` shim (and so for every
/// `ExecutorService` worker): the JVM runs jadx's deep recursive passes on its own stacks, and the
/// Rust port's frames are larger, so worker threads get the same large stack as the main thread.
pub const JAVA_THREAD_STACK: usize = 1 << 30;

const DEFAULT_CAPACITY: usize = 16;
const MAX_CAPACITY: usize = 1 << 30;
/// `HashMap.TREEIFY_THRESHOLD`.
const TREEIFY_THRESHOLD: usize = 8;
/// `HashMap.UNTREEIFY_THRESHOLD`.
const UNTREEIFY_THRESHOLD: usize = 6;
/// `HashMap.MIN_TREEIFY_CAPACITY`.
const MIN_TREEIFY_CAPACITY: usize = 64;

fn spread(h: i32) -> u32 {
	let h = h as u32;
	h ^ (h >> 16)
}

/// `HashMap.tableSizeFor`.
fn table_size_for(cap: usize) -> usize {
	cap.max(1).next_power_of_two().min(MAX_CAPACITY)
}

/// Tree links of one `HashMap.TreeNode` (the entry itself stays in the bucket chain, whose
/// `Vec` order is the `next`/`prev` order).
#[derive(Clone, Debug)]
struct TreeLinks {
	h: u32,
	left: Option<usize>,
	right: Option<usize>,
	parent: Option<usize>,
	red: bool,
}

/// A treeified bin: `ids[i]` is the tree node of chain entry `i`; `nodes` is a slab indexed by
/// node id (removed nodes stay as detached slots).
#[derive(Clone, Debug)]
struct TreeBin {
	ids: Vec<usize>,
	nodes: Vec<TreeLinks>,
}

/// Direction of `h` relative to a node of hash `ph` (`treeify` / `putTreeVal`): `ph > h` → left,
/// `ph < h` → right (signed `int` hashes); equal hashes fall to `compareComparables` and then
/// `tieBreakOrder`.
fn tree_dir(h: u32, ph: u32) -> i32 {
	let (h, ph) = (h as i32, ph as i32);
	if ph > h {
		-1
	} else if ph < h {
		1
	} else {
		tie_break_order()
	}
}

/// `compareComparables` + `tieBreakOrder` stand-in for equal hashes. Java compares
/// `Comparable` keys of the same class with `compareTo`, else class names, else
/// `System.identityHashCode` (varies per JVM run, JAVA-NONDET). `JavaHash` keys carry no
/// comparator, so this always answers `-1` (left), as `tieBreakOrder` does when
/// `identityHashCode(a) <= identityHashCode(b)` (DIVERGENCES.md).
fn tie_break_order() -> i32 {
	-1
}

/// `TreeNode.moveRootToFront`: unlink `root` from the `next` order and make it the bin head.
fn move_root_to_front<E>(chain: &mut Vec<E>, tree: &mut TreeBin, root: usize) {
	let pos = tree.ids.iter().position(|&id| id == root).expect("tree root not in its bin");
	if pos != 0 {
		let e = chain.remove(pos);
		chain.insert(0, e);
		let id = tree.ids.remove(pos);
		tree.ids.insert(0, id);
	}
}

impl TreeBin {
	fn is_red(&self, n: Option<usize>) -> bool {
		n.is_some_and(|n| self.nodes[n].red)
	}

	/// `TreeNode.root()`, starting from the bin head.
	fn root_from(&self, mut n: usize) -> usize {
		while let Some(p) = self.nodes[n].parent {
			n = p;
		}
		n
	}

	/// `TreeNode.treeify` over the chain hashes (in `next` order). Returns the bin and its root;
	/// the caller runs `moveRootToFront`.
	fn treeify(hashes: impl Iterator<Item = u32>) -> (TreeBin, usize) {
		let nodes: Vec<TreeLinks> =
			hashes.map(|h| TreeLinks { h, left: None, right: None, parent: None, red: false }).collect();
		let mut t = TreeBin { ids: (0..nodes.len()).collect(), nodes };
		let mut root: Option<usize> = None;
		for x in 0..t.nodes.len() {
			let Some(r) = root else {
				t.nodes[x].parent = None;
				t.nodes[x].red = false;
				root = Some(x);
				continue;
			};
			let h = t.nodes[x].h;
			let mut p = r;
			loop {
				let dir = tree_dir(h, t.nodes[p].h);
				let xp = p;
				let next = if dir <= 0 { t.nodes[p].left } else { t.nodes[p].right };
				match next {
					Some(c) => p = c,
					None => {
						t.nodes[x].parent = Some(xp);
						if dir <= 0 {
							t.nodes[xp].left = Some(x);
						} else {
							t.nodes[xp].right = Some(x);
						}
						root = Some(t.balance_insertion(r, x));
						break;
					}
				}
			}
		}
		(t, root.expect("treeify of an empty bin"))
	}

	/// `TreeNode.putTreeVal` for a key known to be absent: links the new node into the tree and
	/// into the `next` order right after its tree parent, then `moveRootToFront`. Returns the
	/// new node id.
	fn put_tree_val<E>(&mut self, chain: &mut Vec<E>, h: u32, e: E) -> usize {
		let root = self.root_from(self.ids[0]);
		let mut p = root;
		loop {
			let dir = tree_dir(h, self.nodes[p].h);
			let xp = p;
			let next = if dir <= 0 { self.nodes[p].left } else { self.nodes[p].right };
			match next {
				Some(c) => p = c,
				None => {
					let x = self.nodes.len();
					self.nodes.push(TreeLinks { h, left: None, right: None, parent: Some(xp), red: false });
					if dir <= 0 {
						self.nodes[xp].left = Some(x);
					} else {
						self.nodes[xp].right = Some(x);
					}
					// JAVA: xp.next = x; x.prev = xp
					let pos = self.ids.iter().position(|&id| id == xp).expect("tree parent not in its bin") + 1;
					chain.insert(pos, e);
					self.ids.insert(pos, x);
					let r = self.balance_insertion(root, x);
					move_root_to_front(chain, self, r);
					return x;
				}
			}
		}
	}

	/// `TreeNode.removeTreeNode` of chain entry `pos`. Returns the removed entry and whether the
	/// bin stops being a tree (emptied, or too small and `movable`: `untreeify`).
	fn remove_tree_node<E>(&mut self, chain: &mut Vec<E>, pos: usize, movable: bool) -> (E, bool) {
		let p = self.ids[pos];
		let old_first = self.ids[0];
		let e = chain.remove(pos);
		self.ids.remove(pos);
		if self.ids.is_empty() {
			return (e, true);
		}
		let mut root = self.root_from(old_first);
		if movable {
			let too_small = match (self.nodes[root].right, self.nodes[root].left) {
				(None, _) | (_, None) => true,
				(Some(_), Some(rl)) => self.nodes[rl].left.is_none(),
			};
			if too_small {
				return (e, true); // too small: untreeify (chain order unchanged)
			}
		}
		let pl = self.nodes[p].left;
		let pr = self.nodes[p].right;
		let replacement;
		if let (Some(pl), Some(pr)) = (pl, pr) {
			let mut s = pr;
			while let Some(sl) = self.nodes[s].left {
				s = sl; // find successor
			}
			let c = self.nodes[s].red;
			self.nodes[s].red = self.nodes[p].red;
			self.nodes[p].red = c; // swap colors
			let sr = self.nodes[s].right;
			let pp = self.nodes[p].parent;
			if s == pr {
				// p was s's direct parent
				self.nodes[p].parent = Some(s);
				self.nodes[s].right = Some(p);
			} else {
				let sp = self.nodes[s].parent;
				self.nodes[p].parent = sp;
				if let Some(sp) = sp {
					if self.nodes[sp].left == Some(s) {
						self.nodes[sp].left = Some(p);
					} else {
						self.nodes[sp].right = Some(p);
					}
				}
				self.nodes[s].right = Some(pr);
				self.nodes[pr].parent = Some(s);
			}
			self.nodes[p].left = None;
			self.nodes[p].right = sr;
			if let Some(sr) = sr {
				self.nodes[sr].parent = Some(p);
			}
			self.nodes[s].left = Some(pl);
			self.nodes[pl].parent = Some(s);
			self.nodes[s].parent = pp;
			match pp {
				None => root = s,
				Some(pp) => {
					if self.nodes[pp].left == Some(p) {
						self.nodes[pp].left = Some(s);
					} else {
						self.nodes[pp].right = Some(s);
					}
				}
			}
			replacement = sr.unwrap_or(p);
		} else if let Some(pl) = pl {
			replacement = pl;
		} else if let Some(pr) = pr {
			replacement = pr;
		} else {
			replacement = p;
		}
		if replacement != p {
			let pp = self.nodes[p].parent;
			self.nodes[replacement].parent = pp;
			match pp {
				None => {
					root = replacement;
					self.nodes[replacement].red = false;
				}
				Some(pp) => {
					if self.nodes[pp].left == Some(p) {
						self.nodes[pp].left = Some(replacement);
					} else {
						self.nodes[pp].right = Some(replacement);
					}
				}
			}
			self.nodes[p].left = None;
			self.nodes[p].right = None;
			self.nodes[p].parent = None;
		}
		let r = if self.nodes[p].red { root } else { self.balance_deletion(root, Some(replacement)) };
		if replacement == p {
			// detach
			let pp = self.nodes[p].parent;
			self.nodes[p].parent = None;
			if let Some(pp) = pp {
				if self.nodes[pp].left == Some(p) {
					self.nodes[pp].left = None;
				} else if self.nodes[pp].right == Some(p) {
					self.nodes[pp].right = None;
				}
			}
		}
		if movable {
			move_root_to_front(chain, self, r);
		}
		(e, false)
	}

	/// `TreeNode.rotateLeft`.
	fn rotate_left(&mut self, mut root: usize, p: usize) -> usize {
		if let Some(r) = self.nodes[p].right {
			let rl = self.nodes[r].left;
			self.nodes[p].right = rl;
			if let Some(rl) = rl {
				self.nodes[rl].parent = Some(p);
			}
			let pp = self.nodes[p].parent;
			self.nodes[r].parent = pp;
			match pp {
				None => {
					root = r;
					self.nodes[r].red = false;
				}
				Some(pp) => {
					if self.nodes[pp].left == Some(p) {
						self.nodes[pp].left = Some(r);
					} else {
						self.nodes[pp].right = Some(r);
					}
				}
			}
			self.nodes[r].left = Some(p);
			self.nodes[p].parent = Some(r);
		}
		root
	}

	/// `TreeNode.rotateRight`.
	fn rotate_right(&mut self, mut root: usize, p: usize) -> usize {
		if let Some(l) = self.nodes[p].left {
			let lr = self.nodes[l].right;
			self.nodes[p].left = lr;
			if let Some(lr) = lr {
				self.nodes[lr].parent = Some(p);
			}
			let pp = self.nodes[p].parent;
			self.nodes[l].parent = pp;
			match pp {
				None => {
					root = l;
					self.nodes[l].red = false;
				}
				Some(pp) => {
					if self.nodes[pp].right == Some(p) {
						self.nodes[pp].right = Some(l);
					} else {
						self.nodes[pp].left = Some(l);
					}
				}
			}
			self.nodes[l].right = Some(p);
			self.nodes[p].parent = Some(l);
		}
		root
	}

	/// `TreeNode.balanceInsertion`.
	fn balance_insertion(&mut self, mut root: usize, mut x: usize) -> usize {
		self.nodes[x].red = true;
		loop {
			let Some(xp) = self.nodes[x].parent else {
				self.nodes[x].red = false;
				return x;
			};
			if !self.nodes[xp].red {
				return root;
			}
			let Some(xpp) = self.nodes[xp].parent else {
				return root;
			};
			let xppl = self.nodes[xpp].left;
			if xppl == Some(xp) {
				let xppr = self.nodes[xpp].right;
				if let Some(u) = xppr.filter(|&u| self.nodes[u].red) {
					self.nodes[u].red = false;
					self.nodes[xp].red = false;
					self.nodes[xpp].red = true;
					x = xpp;
				} else {
					let mut xp_o = Some(xp);
					let mut xpp_o = Some(xpp);
					if self.nodes[xp].right == Some(x) {
						x = xp;
						root = self.rotate_left(root, x);
						xp_o = self.nodes[x].parent;
						xpp_o = xp_o.and_then(|p| self.nodes[p].parent);
					}
					if let Some(p) = xp_o {
						self.nodes[p].red = false;
						if let Some(g) = xpp_o {
							self.nodes[g].red = true;
							root = self.rotate_right(root, g);
						}
					}
				}
			} else {
				if let Some(u) = xppl.filter(|&u| self.nodes[u].red) {
					self.nodes[u].red = false;
					self.nodes[xp].red = false;
					self.nodes[xpp].red = true;
					x = xpp;
				} else {
					let mut xp_o = Some(xp);
					let mut xpp_o = Some(xpp);
					if self.nodes[xp].left == Some(x) {
						x = xp;
						root = self.rotate_right(root, x);
						xp_o = self.nodes[x].parent;
						xpp_o = xp_o.and_then(|p| self.nodes[p].parent);
					}
					if let Some(p) = xp_o {
						self.nodes[p].red = false;
						if let Some(g) = xpp_o {
							self.nodes[g].red = true;
							root = self.rotate_left(root, g);
						}
					}
				}
			}
		}
	}

	/// `TreeNode.balanceDeletion`.
	fn balance_deletion(&mut self, mut root: usize, mut x: Option<usize>) -> usize {
		loop {
			let xi = match x {
				None => return root,
				Some(xi) if xi == root => return root,
				Some(xi) => xi,
			};
			let Some(xp0) = self.nodes[xi].parent else {
				self.nodes[xi].red = false;
				return xi;
			};
			if self.nodes[xi].red {
				self.nodes[xi].red = false;
				return root;
			}
			let mut xp = Some(xp0);
			if self.nodes[xp0].left == Some(xi) {
				let mut xpr = self.nodes[xp0].right;
				if let Some(w) = xpr.filter(|&w| self.nodes[w].red) {
					self.nodes[w].red = false;
					self.nodes[xp0].red = true;
					root = self.rotate_left(root, xp0);
					xp = self.nodes[xi].parent;
					xpr = xp.and_then(|p| self.nodes[p].right);
				}
				match xpr {
					None => x = xp,
					Some(w) => {
						let sl = self.nodes[w].left;
						let sr = self.nodes[w].right;
						if !self.is_red(sr) && !self.is_red(sl) {
							self.nodes[w].red = true;
							x = xp;
						} else {
							let mut w_o = Some(w);
							if !self.is_red(sr) {
								if let Some(sl) = sl {
									self.nodes[sl].red = false;
								}
								self.nodes[w].red = true;
								root = self.rotate_right(root, w);
								xp = self.nodes[xi].parent;
								w_o = xp.and_then(|p| self.nodes[p].right);
							}
							if let Some(w) = w_o {
								self.nodes[w].red = xp.is_some_and(|p| self.nodes[p].red);
								if let Some(sr) = self.nodes[w].right {
									self.nodes[sr].red = false;
								}
							}
							if let Some(p) = xp {
								self.nodes[p].red = false;
								root = self.rotate_left(root, p);
							}
							x = Some(root);
						}
					}
				}
			} else {
				// symmetric
				let mut xpl = self.nodes[xp0].left;
				if let Some(w) = xpl.filter(|&w| self.nodes[w].red) {
					self.nodes[w].red = false;
					self.nodes[xp0].red = true;
					root = self.rotate_right(root, xp0);
					xp = self.nodes[xi].parent;
					xpl = xp.and_then(|p| self.nodes[p].left);
				}
				match xpl {
					None => x = xp,
					Some(w) => {
						let sl = self.nodes[w].left;
						let sr = self.nodes[w].right;
						if !self.is_red(sl) && !self.is_red(sr) {
							self.nodes[w].red = true;
							x = xp;
						} else {
							let mut w_o = Some(w);
							if !self.is_red(sl) {
								if let Some(sr) = sr {
									self.nodes[sr].red = false;
								}
								self.nodes[w].red = true;
								root = self.rotate_left(root, w);
								xp = self.nodes[xi].parent;
								w_o = xp.and_then(|p| self.nodes[p].left);
							}
							if let Some(w) = w_o {
								self.nodes[w].red = xp.is_some_and(|p| self.nodes[p].red);
								if let Some(sl) = self.nodes[w].left {
									self.nodes[sl].red = false;
								}
							}
							if let Some(p) = xp {
								self.nodes[p].red = false;
								root = self.rotate_right(root, p);
							}
							x = Some(root);
						}
					}
				}
			}
		}
	}
}

#[derive(Clone, Debug)]
pub struct HashMap<K, V> {
	table: Vec<Vec<(u32, K, V)>>, // empty until first put (lazy, like Java)
	/// Parallel to `table`: `Some` for a treeified bin (`TreeNode` head).
	trees: Vec<Option<Box<TreeBin>>>,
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
		HashMap { table: Vec::new(), trees: Vec::new(), init_capacity: DEFAULT_CAPACITY, len: 0 }
	}

	/// `new HashMap<>(initialCapacity)`.
	pub fn with_capacity(cap: usize) -> Self {
		HashMap { table: Vec::new(), trees: Vec::new(), init_capacity: table_size_for(cap), len: 0 }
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
		let old_trees = std::mem::take(&mut self.trees);
		self.table = (0..new_cap).map(|_| Vec::new()).collect();
		self.trees = (0..new_cap).map(|_| None).collect();
		let old_cap = old.len();
		for (j, (chain, tree)) in old.into_iter().zip(old_trees).enumerate() {
			if chain.is_empty() {
				continue;
			}
			if chain.len() == 1 {
				// JAVA: e.next == null -> newTab[e.hash & (newCap - 1)] = e (a lone TreeNode stays one)
				let idx = (chain[0].0 as usize) & (new_cap - 1);
				self.table[idx] = chain;
				self.trees[idx] = tree;
				continue;
			}
			match tree {
				Some(tree) => self.split(chain, *tree, j, old_cap),
				None => {
					// lo/hi split preserving order (HashMap.resize)
					for e in chain {
						let idx = if (e.0 as usize) & old_cap == 0 { j } else { j + old_cap };
						self.table[idx].push(e);
					}
				}
			}
		}
	}

	/// `TreeNode.split`: lo/hi lists in `next` order; a half of at most `UNTREEIFY_THRESHOLD`
	/// entries is untreeified, a bigger one is re-treeified if the other half is non-empty, else
	/// keeps the old tree as is.
	fn split(&mut self, chain: Vec<(u32, K, V)>, tree: TreeBin, index: usize, bit: usize) {
		let (mut lo, mut lo_ids, mut hi, mut hi_ids) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
		for (e, id) in chain.into_iter().zip(tree.ids.iter().copied()) {
			if (e.0 as usize) & bit == 0 {
				lo.push(e);
				lo_ids.push(id);
			} else {
				hi.push(e);
				hi_ids.push(id);
			}
		}
		let lo_empty = lo.is_empty();
		let hi_empty = hi.is_empty();
		let mut nodes = Some(tree.nodes);
		if !lo_empty {
			let lc = lo.len();
			self.table[index] = lo;
			if lc <= UNTREEIFY_THRESHOLD {
				self.trees[index] = None;
			} else if !hi_empty {
				self.treeify_at(index);
			} else {
				self.trees[index] = Some(Box::new(TreeBin { ids: lo_ids, nodes: nodes.take().unwrap() }));
			}
		}
		if !hi_empty {
			let hc = hi.len();
			self.table[index + bit] = hi;
			if hc <= UNTREEIFY_THRESHOLD {
				self.trees[index + bit] = None;
			} else if !lo_empty {
				self.treeify_at(index + bit);
			} else {
				self.trees[index + bit] = Some(Box::new(TreeBin { ids: hi_ids, nodes: nodes.take().unwrap() }));
			}
		}
	}

	/// `hd.treeify(tab)` on bucket `idx` (including `moveRootToFront`).
	fn treeify_at(&mut self, idx: usize) {
		let (mut tree, root) = TreeBin::treeify(self.table[idx].iter().map(|e| e.0));
		move_root_to_front(&mut self.table[idx], &mut tree, root);
		self.trees[idx] = Some(Box::new(tree));
	}

	/// `treeifyBin`: resize a table shorter than `MIN_TREEIFY_CAPACITY`, else treeify the bin.
	/// Returns true if it resized.
	fn treeify_bin(&mut self, idx: usize) -> bool {
		if self.table.len() < MIN_TREEIFY_CAPACITY {
			self.resize();
			true
		} else {
			self.treeify_at(idx);
			false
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
		if let Some(tree) = self.trees[idx].as_mut() {
			tree.put_tree_val(&mut self.table[idx], h, (h, k, v));
		} else {
			self.table[idx].push((h, k, v));
			// JAVA: binCount >= TREEIFY_THRESHOLD - 1 -> treeifyBin(tab, hash)
			if self.table[idx].len() > TREEIFY_THRESHOLD {
				self.treeify_bin(idx);
			}
		}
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

	/// `remove` (`removeNode(..., movable = true)`): the rest of the chain keeps its order,
	/// except that a tree bin's root moves to the front.
	pub fn remove<Q: JavaHash + Eq + ?Sized>(&mut self, k: &Q) -> Option<V>
	where
		K: Borrow<Q>,
	{
		let (i, p) = self.find(k)?;
		self.len -= 1;
		match self.trees[i].as_mut() {
			Some(tree) => {
				let (e, untreeify) = tree.remove_tree_node(&mut self.table[i], p, true);
				if untreeify {
					self.trees[i] = None;
				}
				Some(e.2)
			}
			None => Some(self.table[i].remove(p).2),
		}
	}

	/// `computeIfAbsent` (value never null): a new entry goes to the FRONT of a list bin.
	pub fn compute_if_absent(&mut self, k: K, f: impl FnOnce(&K) -> V) -> &mut V {
		if self.len > self.threshold() || self.table.is_empty() {
			self.resize();
		}
		if let Some((i, p)) = self.find(&k) {
			return &mut self.table[i][p].2;
		}
		let v = f(&k);
		let h = spread(k.java_hash());
		let idx = self.index(h);
		let (i, p) = if let Some(tree) = self.trees[idx].as_mut() {
			let x = tree.put_tree_val(&mut self.table[idx], h, (h, k, v));
			(idx, tree.ids.iter().position(|&id| id == x).unwrap())
		} else {
			let bin_count = self.table[idx].len();
			self.table[idx].insert(0, (h, k, v));
			if bin_count >= TREEIFY_THRESHOLD - 1 {
				if self.treeify_bin(idx) {
					// resized list bins: the new entry heads its lo/hi half
					(self.index(h), 0)
				} else {
					// treeify numbered the nodes by chain position: the new entry is node 0
					let tree = self.trees[idx].as_ref().unwrap();
					(idx, tree.ids.iter().position(|&id| id == 0).unwrap())
				}
			} else {
				(idx, 0)
			}
		};
		self.len += 1;
		&mut self.table[i][p].2
	}

	pub fn clear(&mut self) {
		for c in self.table.iter_mut() {
			c.clear();
		}
		for t in self.trees.iter_mut() {
			*t = None;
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

	/// `entrySet().removeIf` / `values().removeIf`: iterator removal
	/// (`removeNode(..., movable = false)`), so tree bins are neither untreeified nor re-rooted.
	pub fn retain(&mut self, mut f: impl FnMut(&K, &mut V) -> bool) {
		for (c, t) in self.table.iter_mut().zip(self.trees.iter_mut()) {
			match t.as_mut() {
				None => c.retain_mut(|e| f(&e.1, &mut e.2)),
				Some(tree) => {
					let mut pos = 0;
					while pos < c.len() {
						let e = &mut c[pos];
						if f(&e.1, &mut e.2) {
							pos += 1;
						} else if tree.remove_tree_node(c, pos, false).1 {
							*t = None; // bin emptied
							break;
						}
					}
				}
			}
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
pub type IdentityMap<K, V> = indexmap::IndexMap<K, V, FxBuildHasher>;

/// `LinkedHashMap` / `LinkedHashSet`: insertion order (use `shift_remove` for Java `remove`).
/// Hashed with `FxHasher`: iteration order is insertion order whatever the hasher, so output does
/// not depend on it. Construct with `::default()` / `with_capacity_and_hasher(n, Default::default())`.
pub type LinkedHashMap<K, V> = indexmap::IndexMap<K, V, FxBuildHasher>;
pub type LinkedHashSet<K> = indexmap::IndexSet<K, FxBuildHasher>;

/// Not a Java type: a fast non-cryptographic hasher (the rustc `FxHasher` algorithm) for maps
/// keyed by arena IDs on hot paths. Only for lookup maps or insertion-ordered `IndexMap`s, whose
/// iteration order does not depend on the hasher.
#[derive(Default, Clone, Copy)]
pub struct FxHasher {
	hash: u64,
}

const FX_SEED: u64 = 0xf135_7aea_2e62_a9c5;

impl FxHasher {
	#[inline]
	fn add(&mut self, word: u64) {
		self.hash = self.hash.wrapping_add(word).wrapping_mul(FX_SEED);
	}
}

impl std::hash::Hasher for FxHasher {
	#[inline]
	fn write(&mut self, bytes: &[u8]) {
		let mut chunks = bytes.chunks_exact(8);
		for c in &mut chunks {
			self.add(u64::from_le_bytes(c.try_into().unwrap()));
		}
		let rest = chunks.remainder();
		if !rest.is_empty() {
			let mut buf = [0u8; 8];
			buf[..rest.len()].copy_from_slice(rest);
			self.add(u64::from_le_bytes(buf));
		}
		self.add(bytes.len() as u64);
	}
	#[inline]
	fn write_u8(&mut self, i: u8) {
		self.add(i as u64);
	}
	#[inline]
	fn write_u16(&mut self, i: u16) {
		self.add(i as u64);
	}
	#[inline]
	fn write_u32(&mut self, i: u32) {
		self.add(i as u64);
	}
	#[inline]
	fn write_u64(&mut self, i: u64) {
		self.add(i);
	}
	#[inline]
	fn write_usize(&mut self, i: usize) {
		self.add(i as u64);
	}
	#[inline]
	fn finish(&self) -> u64 {
		// rotate so the well-mixed high bits also reach hashbrown's bucket index (low bits)
		self.hash.rotate_left(26)
	}
}

pub type FxBuildHasher = std::hash::BuildHasherDefault<FxHasher>;
/// Insertion-ordered map with `FxHasher` (iteration order identical to `LinkedHashMap`).
pub type FxLinkedHashMap<K, V> = indexmap::IndexMap<K, V, FxBuildHasher>;
/// Lookup-only map with `FxHasher`: never iterate it where order is observable.
pub type FxHashMap<K, V> = std::collections::HashMap<K, V, FxBuildHasher>;

/// `java.util.BitSet`, ported from the JDK implementation (`long[] words`, `wordsInUse`,
/// `sizeIsSticky`), so `size()`, `length()`, `hashCode()`, `equals()` and `toString()` match Java.
///
/// Also carries the `jadx.core.utils.EmptyBitSet` subclass as a kind flag (PORTING.md resolved
/// question 5): `new_empty_kind()` builds it, `clone()` keeps it, the overridden mutators
/// (`set*`, `and`, `or`, `xor`, `and_not`) throw `UnsupportedOperationException`, the overridden
/// queries return their constant values, and `equals`/`hashCode`/`toString` ignore the flag (as
/// Java's `BitSet` versions do). Non-overridden methods (`clear*`, `flip*`) behave as in `BitSet`.
#[derive(Debug)]
pub struct BitSet {
	words: Vec<u64>,
	words_in_use: usize,
	size_is_sticky: bool,
	empty_kind: bool,
}

const ADDRESS_BITS_PER_WORD: u32 = 6;
const BITS_PER_WORD: i32 = 1 << ADDRESS_BITS_PER_WORD;
const WORD_MASK: u64 = u64::MAX;

fn word_index(bit_index: i32) -> usize {
	(bit_index >> ADDRESS_BITS_PER_WORD) as usize
}

fn bitset_ioobe(msg: String) -> ! {
	super::exceptions::throw(super::JavaThrowable::new(&super::exceptions::INDEX_OUT_OF_BOUNDS_EXCEPTION, msg))
}

fn check_range(from_index: i32, to_index: i32) {
	if from_index < 0 {
		bitset_ioobe(format!("fromIndex < 0: {from_index}"));
	}
	if to_index < 0 {
		bitset_ioobe(format!("toIndex < 0: {to_index}"));
	}
	if from_index > to_index {
		bitset_ioobe(format!("fromIndex: {from_index} > toIndex: {to_index}"));
	}
}

impl Default for BitSet {
	fn default() -> Self {
		BitSet::new()
	}
}

impl BitSet {
	/// `new BitSet()`.
	pub fn new() -> BitSet {
		BitSet { words: vec![0; word_index(BITS_PER_WORD - 1) + 1], words_in_use: 0, size_is_sticky: false, empty_kind: false }
	}

	/// `new BitSet(int nbits)`.
	pub fn with_capacity(nbits: i32) -> BitSet {
		if nbits < 0 {
			super::exceptions::throw(super::JavaThrowable::new(
				&super::exceptions::NEGATIVE_ARRAY_SIZE_EXCEPTION,
				format!("nbits < 0: {nbits}"),
			));
		}
		let len = if nbits == 0 { 0 } else { word_index(nbits - 1) + 1 };
		BitSet { words: vec![0; len], words_in_use: 0, size_is_sticky: true, empty_kind: false }
	}

	/// `new BitSet(int nbits)` (overload-suffixed alias of `with_capacity`).
	pub fn new_int(nbits: i32) -> BitSet {
		BitSet::with_capacity(nbits)
	}

	/// `new EmptyBitSet()` (`super(0)`): the immutable-empty kind.
	pub fn new_empty_kind() -> BitSet {
		let mut s = BitSet::with_capacity(0);
		s.empty_kind = true;
		s
	}

	/// `instanceof EmptyBitSet`.
	pub fn is_empty_kind(&self) -> bool {
		self.empty_kind
	}

	fn unsupported_if_empty_kind(&self) {
		if self.empty_kind {
			super::exceptions::throw(super::JavaThrowable::without_message(
				&super::exceptions::UNSUPPORTED_OPERATION_EXCEPTION,
			));
		}
	}

	/// `BitSet.valueOf(long[])`.
	pub fn value_of(longs: &[i64]) -> BitSet {
		let mut n = longs.len();
		while n > 0 && longs[n - 1] == 0 {
			n -= 1;
		}
		let words: Vec<u64> = longs[..n].iter().map(|&l| l as u64).collect();
		BitSet { words_in_use: words.len(), words, size_is_sticky: false, empty_kind: false }
	}

	/// `toLongArray()`.
	pub fn to_long_array(&self) -> Vec<i64> {
		self.words[..self.words_in_use].iter().map(|&w| w as i64).collect()
	}

	fn recalculate_words_in_use(&mut self) {
		let mut i = self.words_in_use;
		while i > 0 && self.words[i - 1] == 0 {
			i -= 1;
		}
		self.words_in_use = i;
	}

	fn ensure_capacity(&mut self, words_required: usize) {
		if self.words.len() < words_required {
			let request = (2 * self.words.len()).max(words_required);
			self.words.resize(request, 0);
			self.size_is_sticky = false;
		}
	}

	fn expand_to(&mut self, word_index: usize) {
		let words_required = word_index + 1;
		if self.words_in_use < words_required {
			self.ensure_capacity(words_required);
			self.words_in_use = words_required;
		}
	}

	fn trim_to_size(&mut self) {
		if self.words_in_use != self.words.len() {
			self.words.truncate(self.words_in_use);
			self.words.shrink_to_fit();
		}
	}

	/// `flip(int bitIndex)`.
	pub fn flip_int(&mut self, bit_index: i32) {
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		self.expand_to(wi);
		self.words[wi] ^= 1u64 << (bit_index & 63);
		self.recalculate_words_in_use();
	}

	/// `flip(int fromIndex, int toIndex)`.
	pub fn flip_int_int(&mut self, from_index: i32, to_index: i32) {
		check_range(from_index, to_index);
		if from_index == to_index {
			return;
		}
		let start = word_index(from_index);
		let end = word_index(to_index - 1);
		self.expand_to(end);
		let first_mask = WORD_MASK << (from_index & 63);
		let last_mask = WORD_MASK >> ((-to_index) & 63);
		if start == end {
			self.words[start] ^= first_mask & last_mask;
		} else {
			self.words[start] ^= first_mask;
			for i in start + 1..end {
				self.words[i] ^= WORD_MASK;
			}
			self.words[end] ^= last_mask;
		}
		self.recalculate_words_in_use();
	}

	/// `set(int bitIndex)`.
	pub fn set_int(&mut self, bit_index: i32) {
		// JAVA: EmptyBitSet.set(int) throws UnsupportedOperationException
		self.unsupported_if_empty_kind();
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		self.expand_to(wi);
		self.words[wi] |= 1u64 << (bit_index & 63);
	}

	/// `set(int bitIndex, boolean value)`.
	pub fn set_int_boolean(&mut self, bit_index: i32, value: bool) {
		self.unsupported_if_empty_kind();
		if value { self.set_int(bit_index) } else { self.clear_int(bit_index) }
	}

	/// `set(int fromIndex, int toIndex)`.
	pub fn set_int_int(&mut self, from_index: i32, to_index: i32) {
		self.unsupported_if_empty_kind();
		check_range(from_index, to_index);
		if from_index == to_index {
			return;
		}
		let start = word_index(from_index);
		let end = word_index(to_index - 1);
		self.expand_to(end);
		let first_mask = WORD_MASK << (from_index & 63);
		let last_mask = WORD_MASK >> ((-to_index) & 63);
		if start == end {
			self.words[start] |= first_mask & last_mask;
		} else {
			self.words[start] |= first_mask;
			for i in start + 1..end {
				self.words[i] = WORD_MASK;
			}
			self.words[end] |= last_mask;
		}
	}

	/// `set(int fromIndex, int toIndex, boolean value)`.
	pub fn set_int_int_boolean(&mut self, from_index: i32, to_index: i32, value: bool) {
		self.unsupported_if_empty_kind();
		if value { self.set_int_int(from_index, to_index) } else { self.clear_int_int(from_index, to_index) }
	}

	/// `clear(int bitIndex)`.
	pub fn clear_int(&mut self, bit_index: i32) {
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		if wi >= self.words_in_use {
			return;
		}
		self.words[wi] &= !(1u64 << (bit_index & 63));
		self.recalculate_words_in_use();
	}

	/// `clear(int fromIndex, int toIndex)`.
	pub fn clear_int_int(&mut self, from_index: i32, mut to_index: i32) {
		check_range(from_index, to_index);
		if from_index == to_index {
			return;
		}
		let start = word_index(from_index);
		if start >= self.words_in_use {
			return;
		}
		let mut end = word_index(to_index - 1);
		if end >= self.words_in_use {
			to_index = self.length();
			end = self.words_in_use - 1;
		}
		let first_mask = WORD_MASK << (from_index & 63);
		let last_mask = WORD_MASK >> ((-to_index) & 63);
		if start == end {
			self.words[start] &= !(first_mask & last_mask);
		} else {
			self.words[start] &= !first_mask;
			for i in start + 1..end {
				self.words[i] = 0;
			}
			self.words[end] &= !last_mask;
		}
		self.recalculate_words_in_use();
	}

	/// `clear()`.
	pub fn clear(&mut self) {
		while self.words_in_use > 0 {
			self.words_in_use -= 1;
			self.words[self.words_in_use] = 0;
		}
	}

	/// `get(int bitIndex)`.
	pub fn get_int(&self, bit_index: i32) -> bool {
		// JAVA: EmptyBitSet.get(int) returns false (no index check)
		if self.empty_kind {
			return false;
		}
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		wi < self.words_in_use && (self.words[wi] & (1u64 << (bit_index & 63))) != 0
	}

	/// `get(int fromIndex, int toIndex)`.
	pub fn get_int_int(&self, from_index: i32, mut to_index: i32) -> BitSet {
		// JAVA: EmptyBitSet.get(int, int) returns EMPTY
		if self.empty_kind {
			return BitSet::new_empty_kind();
		}
		check_range(from_index, to_index);
		let len = self.length();
		if len <= from_index || from_index == to_index {
			return BitSet::with_capacity(0);
		}
		if to_index > len {
			to_index = len;
		}
		let mut result = BitSet::with_capacity(to_index - from_index);
		let target_words = word_index(to_index - from_index - 1) + 1;
		let mut source_index = word_index(from_index);
		let word_aligned = (from_index & 63) == 0;
		let shift = (from_index & 63) as u32;
		for i in 0..target_words - 1 {
			result.words[i] = if word_aligned {
				self.words[source_index]
			} else {
				(self.words[source_index] >> shift) | (self.words[source_index + 1] << ((64 - shift) & 63))
			};
			source_index += 1;
		}
		let last_word_mask = WORD_MASK >> ((-to_index) & 63);
		result.words[target_words - 1] = if ((to_index - 1) & 63) < (from_index & 63) {
			(self.words[source_index] >> shift) | ((self.words[source_index + 1] & last_word_mask) << ((64 - shift) & 63))
		} else {
			(self.words[source_index] & last_word_mask) >> shift
		};
		result.words_in_use = target_words;
		result.recalculate_words_in_use();
		result
	}

	/// `nextSetBit(int fromIndex)`.
	pub fn next_set_bit(&self, from_index: i32) -> i32 {
		// JAVA: EmptyBitSet.nextSetBit returns -1
		if self.empty_kind {
			return -1;
		}
		if from_index < 0 {
			bitset_ioobe(format!("fromIndex < 0: {from_index}"));
		}
		let mut u = word_index(from_index);
		if u >= self.words_in_use {
			return -1;
		}
		let mut word = self.words[u] & (WORD_MASK << (from_index & 63));
		loop {
			if word != 0 {
				return (u as i32) * BITS_PER_WORD + word.trailing_zeros() as i32;
			}
			u += 1;
			if u == self.words_in_use {
				return -1;
			}
			word = self.words[u];
		}
	}

	/// `nextClearBit(int fromIndex)`.
	pub fn next_clear_bit(&self, from_index: i32) -> i32 {
		if from_index < 0 {
			bitset_ioobe(format!("fromIndex < 0: {from_index}"));
		}
		let mut u = word_index(from_index);
		if u >= self.words_in_use {
			return from_index;
		}
		let mut word = !self.words[u] & (WORD_MASK << (from_index & 63));
		loop {
			if word != 0 {
				return (u as i32) * BITS_PER_WORD + word.trailing_zeros() as i32;
			}
			u += 1;
			if u == self.words_in_use {
				return self.words_in_use as i32 * BITS_PER_WORD;
			}
			word = !self.words[u];
		}
	}

	/// `previousSetBit(int fromIndex)`.
	pub fn previous_set_bit(&self, from_index: i32) -> i32 {
		if from_index < 0 {
			if from_index == -1 {
				return -1;
			}
			bitset_ioobe(format!("fromIndex < -1: {from_index}"));
		}
		let mut u = word_index(from_index) as isize;
		if u as usize >= self.words_in_use {
			return self.length() - 1;
		}
		let mut word = self.words[u as usize] & (WORD_MASK >> (-(from_index + 1) & 63));
		loop {
			if word != 0 {
				return (u as i32 + 1) * BITS_PER_WORD - 1 - word.leading_zeros() as i32;
			}
			if u == 0 {
				return -1;
			}
			u -= 1;
			word = self.words[u as usize];
		}
	}

	/// `length()`.
	pub fn length(&self) -> i32 {
		// JAVA: EmptyBitSet.length returns 0
		if self.empty_kind || self.words_in_use == 0 {
			return 0;
		}
		BITS_PER_WORD * (self.words_in_use as i32 - 1)
			+ (BITS_PER_WORD - self.words[self.words_in_use - 1].leading_zeros() as i32)
	}

	/// `isEmpty()`.
	pub fn is_empty(&self) -> bool {
		// JAVA: EmptyBitSet.isEmpty returns true
		self.empty_kind || self.words_in_use == 0
	}

	/// `intersects(BitSet)`.
	pub fn intersects(&self, set: &BitSet) -> bool {
		let n = self.words_in_use.min(set.words_in_use);
		(0..n).any(|i| self.words[i] & set.words[i] != 0)
	}

	/// `cardinality()`.
	pub fn cardinality(&self) -> i32 {
		// JAVA: EmptyBitSet.cardinality returns 0
		if self.empty_kind {
			return 0;
		}
		self.words[..self.words_in_use].iter().map(|w| w.count_ones() as i32).sum()
	}

	/// `and(BitSet)`. (Java's `this == set` early return can't occur: `&mut self` and `&set` never alias.)
	pub fn and(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		while self.words_in_use > set.words_in_use {
			self.words_in_use -= 1;
			self.words[self.words_in_use] = 0;
		}
		for i in 0..self.words_in_use {
			self.words[i] &= set.words[i];
		}
		self.recalculate_words_in_use();
	}

	/// `or(BitSet)`.
	pub fn or(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let words_in_common = self.words_in_use.min(set.words_in_use);
		if self.words_in_use < set.words_in_use {
			self.ensure_capacity(set.words_in_use);
			self.words_in_use = set.words_in_use;
		}
		for i in 0..words_in_common {
			self.words[i] |= set.words[i];
		}
		if words_in_common < set.words_in_use {
			self.words[words_in_common..set.words_in_use].copy_from_slice(&set.words[words_in_common..set.words_in_use]);
		}
	}

	/// `xor(BitSet)`.
	pub fn xor(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let words_in_common = self.words_in_use.min(set.words_in_use);
		if self.words_in_use < set.words_in_use {
			self.ensure_capacity(set.words_in_use);
			self.words_in_use = set.words_in_use;
		}
		for i in 0..words_in_common {
			self.words[i] ^= set.words[i];
		}
		if words_in_common < set.words_in_use {
			self.words[words_in_common..set.words_in_use].copy_from_slice(&set.words[words_in_common..set.words_in_use]);
		}
		self.recalculate_words_in_use();
	}

	/// `andNot(BitSet)`.
	pub fn and_not(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let n = self.words_in_use.min(set.words_in_use);
		for i in (0..n).rev() {
			self.words[i] &= !set.words[i];
		}
		self.recalculate_words_in_use();
	}

	/// `size()`.
	pub fn size(&self) -> i32 {
		// JAVA: EmptyBitSet.size returns 0
		if self.empty_kind {
			return 0;
		}
		self.words.len() as i32 * BITS_PER_WORD
	}

	/// `stream()`: indices of set bits in ascending order.
	pub fn stream(&self) -> impl Iterator<Item = i32> + '_ {
		self.iter()
	}

	/// Iterate set bit indices ascending (Java `for (i = nextSetBit(0); i >= 0; i = nextSetBit(i + 1))`).
	pub fn iter(&self) -> impl Iterator<Item = i32> + '_ {
		let mut next = self.next_set_bit(0);
		std::iter::from_fn(move || {
			if next < 0 {
				return None;
			}
			let cur = next;
			next = if cur == i32::MAX { -1 } else { self.next_set_bit(cur + 1) };
			Some(cur)
		})
	}

	/// `toString()`: `{0, 2, 4}`.
	pub fn to_jstring(&self) -> super::JStr {
		super::JStr::from(self.to_string())
	}
}

/// `clone()`: trims to size unless the size is sticky; keeps the EmptyBitSet kind.
impl Clone for BitSet {
	fn clone(&self) -> Self {
		let mut result = BitSet {
			words: self.words.clone(),
			words_in_use: self.words_in_use,
			size_is_sticky: self.size_is_sticky,
			empty_kind: self.empty_kind,
		};
		if !result.size_is_sticky {
			result.trim_to_size();
		}
		result
	}
}

/// `equals(Object)`: compares set bits only (kind and capacity ignored, as in Java).
impl PartialEq for BitSet {
	fn eq(&self, other: &Self) -> bool {
		self.words_in_use == other.words_in_use && self.words[..self.words_in_use] == other.words[..other.words_in_use]
	}
}

impl Eq for BitSet {}

impl std::hash::Hash for BitSet {
	fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
		self.words[..self.words_in_use].hash(state);
	}
}

/// `hashCode()`.
impl JavaHash for BitSet {
	fn java_hash(&self) -> i32 {
		let mut h: i64 = 1234;
		let mut i = self.words_in_use;
		while i > 0 {
			i -= 1;
			h ^= (self.words[i] as i64).wrapping_mul(i as i64 + 1);
		}
		((h >> 32) ^ h) as i32
	}
}

/// `toString()`.
impl std::fmt::Display for BitSet {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("{")?;
		let mut first = true;
		for i in self.iter() {
			if !first {
				f.write_str(", ")?;
			}
			first = false;
			write!(f, "{i}")?;
		}
		f.write_str("}")
	}
}

/// `java.util.ServiceLoader` as a registry (PORTING.md "External libraries"). Plugin crates'
/// `register_services()` call `register` (stands in for `META-INF/services` entries); binaries
/// and the test harness call those once. `load()` instantiates every provider in registration
/// order (Java: classpath order), a fresh instance per call like a new `ServiceLoader`.
pub struct ServiceLoader<S: ?Sized>(PhantomData<S>);

type ServiceRegistry = std::sync::Mutex<Vec<(std::any::TypeId, Box<dyn std::any::Any + Send>)>>;

fn service_registry() -> &'static ServiceRegistry {
	static REGISTRY: std::sync::OnceLock<ServiceRegistry> = std::sync::OnceLock::new();
	REGISTRY.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

impl<S: ?Sized + 'static> ServiceLoader<S> {
	/// Register a provider of service `S`. Registering the same provider twice is a no-op
	/// (a `META-INF/services` file lists a class once).
	pub fn register(provider: fn() -> crate::shared::Shared<S>) {
		let key = std::any::TypeId::of::<S>();
		let mut reg = service_registry().lock().unwrap_or_else(|e| e.into_inner());
		let dup = reg.iter().any(|(k, p)| {
			*k == key
				&& p.downcast_ref::<fn() -> crate::shared::Shared<S>>()
					.is_some_and(|f| std::ptr::fn_addr_eq(*f, provider))
		});
		if !dup {
			reg.push((key, Box::new(provider)));
		}
	}

	/// `ServiceLoader.load(S.class)` iterated to the end.
	pub fn load() -> Vec<crate::shared::Shared<S>> {
		let key = std::any::TypeId::of::<S>();
		let providers: Vec<fn() -> crate::shared::Shared<S>> = {
			let reg = service_registry().lock().unwrap_or_else(|e| e.into_inner());
			reg.iter()
				.filter(|(k, _)| *k == key)
				.filter_map(|(_, p)| p.downcast_ref::<fn() -> crate::shared::Shared<S>>().copied())
				.collect()
		};
		providers.into_iter().map(|f| f()).collect()
	}
}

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

	#[test]
	fn treeify_bin_resizes_small_table() {
		// JDK 25: new HashMap, put 0, 16, ..., 128, then 1 -> [0, 32, 64, 96, 128, 1, 16, 48, 80, 112]
		let mut m = HashMap::new();
		for k in (0..=128).step_by(16) {
			m.insert(k, ());
		}
		m.insert(1, ());
		assert_eq!(m.keys().copied().collect::<Vec<_>>(), vec![0, 32, 64, 96, 128, 1, 16, 48, 80, 112]);
		// JDK 25: computeIfAbsent puts new entries at the front of a list bin
		let mut d = HashMap::new();
		for i in 0..8 {
			d.compute_if_absent(i * 16, |_| ());
		}
		assert_eq!(d.keys().copied().collect::<Vec<_>>(), vec![96, 64, 32, 0, 112, 80, 48, 16]);
	}

	#[test]
	fn tree_bins_keep_java_order() {
		// JDK 25 outputs for the same operation sequence on HashMap<Integer, Integer>(64).
		let keys = |m: &HashMap<i32, i32>| m.keys().copied().collect::<Vec<_>>();
		let mut m = HashMap::with_capacity(64);
		for i in 0..9 {
			m.insert(i * 64, 0);
		}
		assert_eq!(keys(&m), vec![192, 0, 64, 128, 256, 320, 384, 448, 512]);
		m.insert(9 * 64, 0);
		m.insert(-64, 0);
		assert_eq!(keys(&m), vec![192, 0, 64, 128, 256, 320, 384, 448, 512, 576, -64]);
		m.remove(&256);
		assert_eq!(keys(&m), vec![192, 0, 64, 128, 320, 384, 448, 512, 576, -64]);
		m.retain(|k, _| *k != 0);
		assert_eq!(keys(&m), vec![192, 64, 128, 320, 384, 448, 512, 576, -64]);
		let mut c = HashMap::with_capacity(64);
		for i in 0..8 {
			c.compute_if_absent(i * 64, |_| 0);
		}
		assert_eq!(keys(&c), vec![256, 448, 384, 320, 192, 128, 64, 0]);
		let mut f = HashMap::with_capacity(64);
		for i in 0..40 {
			f.insert(i * 64, i);
		}
		for i in (0..40).step_by(3) {
			assert_eq!(f.remove(&(i * 64)), Some(i));
		}
		assert_eq!(
			keys(&f),
			vec![
				1024, 448, 64, 128, 256, 320, 512, 640, 704, 832, 896, 1088, 1216, 1280, 1408, 1472, 1600, 1664, 1792, 1856,
				1984, 2048, 2176, 2240, 2368, 2432
			]
		);
		for i in 0..40 {
			*f.compute_if_absent(i * 64 + 1, |_| 0) += 1;
		}
		for i in 0..13 {
			f.remove(&(i * 64));
		}
		assert_eq!(
			keys(&f),
			vec![
				1408, 1024, 896, 1280, 1664, 1792, 2048, 2176, 2432, 769, 513, 257, 641, 897, 1025, 1153, 1281, 1409, 1537,
				1665, 1793, 1921, 2049, 2177, 2305, 2433, 385, 129, 1, 1472, 832, 1088, 1216, 1600, 1856, 1984, 2240, 2368,
				833, 449, 577, 705, 961, 1089, 1217, 1345, 1473, 1601, 1729, 1857, 1985, 2113, 2241, 2369, 2497, 321, 193, 65
			]
		);
		assert_eq!(f.len(), 58);
		assert_eq!(f.get(&65), Some(&1));
	}
}

/// `java.util.Random`: the JDK 48-bit linear congruential generator, bit-for-bit
/// (`seed = (seed * 0x5DEECE66D + 0xB) mod 2^48`), so seeded sequences match the JDK.
#[derive(Clone, Debug)]
pub struct Random {
	seed: i64,
}

impl Random {
	const MULTIPLIER: i64 = 0x5DEECE66D;
	const ADDEND: i64 = 0xB;
	const MASK: i64 = (1i64 << 48) - 1;
	const DOUBLE_UNIT: f64 = 1.0 / (1i64 << 53) as f64;
	const FLOAT_UNIT: f32 = 1.0 / (1i32 << 24) as f32;

	/// `new Random(long seed)`.
	pub fn new(seed: i64) -> Random {
		Random { seed: Self::initial_scramble(seed) }
	}

	/// `new Random()`: `this(seedUniquifier() ^ System.nanoTime())`.
	pub fn new_unseeded() -> Random {
		Random::new(Self::seed_uniquifier() ^ super::lang::System::nano_time())
	}

	fn seed_uniquifier() -> i64 {
		use std::sync::atomic::{AtomicI64, Ordering};
		static SEED_UNIQUIFIER: AtomicI64 = AtomicI64::new(8682522807148012);
		loop {
			let current = SEED_UNIQUIFIER.load(Ordering::Relaxed);
			let next = current.wrapping_mul(1181783497276652981);
			if SEED_UNIQUIFIER.compare_exchange(current, next, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
				return next;
			}
		}
	}

	fn initial_scramble(seed: i64) -> i64 {
		(seed ^ Self::MULTIPLIER) & Self::MASK
	}

	/// `setSeed(long seed)`.
	pub fn set_seed(&mut self, seed: i64) {
		self.seed = Self::initial_scramble(seed);
	}

	/// `protected int next(int bits)`.
	pub fn next(&mut self, bits: u32) -> i32 {
		self.seed = self.seed.wrapping_mul(Self::MULTIPLIER).wrapping_add(Self::ADDEND) & Self::MASK;
		(self.seed >> (48 - bits)) as i32
	}

	/// `nextInt()`.
	pub fn next_int(&mut self) -> i32 {
		self.next(32)
	}

	/// `nextInt(int bound)`: `IllegalArgumentException("bound must be positive")` if `bound <= 0`.
	pub fn next_int_bound(&mut self, bound: i32) -> i32 {
		if bound <= 0 {
			super::exceptions::throw(super::exceptions::JavaThrowable::new(
				&super::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
				"bound must be positive",
			));
		}
		let mut r = self.next(31);
		let m = bound - 1;
		if bound & m == 0 {
			// i.e., bound is a power of 2
			r = ((bound as i64 * r as i64) >> 31) as i32;
		} else {
			let mut u = r;
			loop {
				r = u % bound;
				if u.wrapping_sub(r).wrapping_add(m) >= 0 {
					break;
				}
				u = self.next(31);
			}
		}
		r
	}

	/// `nextLong()`.
	pub fn next_long(&mut self) -> i64 {
		((self.next(32) as i64) << 32).wrapping_add(self.next(32) as i64)
	}

	/// `nextBoolean()`.
	pub fn next_boolean(&mut self) -> bool {
		self.next(1) != 0
	}

	/// `nextFloat()`.
	pub fn next_float(&mut self) -> f32 {
		self.next(24) as f32 * Self::FLOAT_UNIT
	}

	/// `nextDouble()`.
	pub fn next_double(&mut self) -> f64 {
		(((self.next(26) as i64) << 27) + self.next(27) as i64) as f64 * Self::DOUBLE_UNIT
	}

	/// `nextBytes(byte[] bytes)`.
	pub fn next_bytes(&mut self, bytes: &mut [i8]) {
		let mut i = 0;
		let len = bytes.len();
		while i < len {
			let mut rnd = self.next_int();
			let mut n = std::cmp::min(len - i, 4);
			while n > 0 {
				bytes[i] = rnd as i8;
				i += 1;
				n -= 1;
				rnd >>= 8;
			}
		}
	}
}

#[cfg(test)]
mod random_tests {
	use super::Random;
	use crate::java::exceptions::java_try;

	#[test]
	fn jdk_sequences() {
		// Values from OpenJDK 17: new Random(42).nextInt() etc.
		let mut r = Random::new(42);
		assert_eq!(r.next_int(), -1170105035);
		assert_eq!(r.next_int(), 234785527);
		let mut r = Random::new(42);
		assert_eq!(r.next_int_bound(10), 0);
		assert_eq!(r.next_int_bound(10), 3);
		assert_eq!(r.next_int_bound(10), 8);
		let mut r = Random::new(42);
		assert_eq!(r.next_long(), -5025562857975149833);
		let mut r = Random::new(0);
		assert_eq!(r.next_int(), -1155484576);
		assert_eq!(r.next_boolean(), true);
		let mut r = Random::new(42);
		assert_eq!(r.next_double(), 0.7275636800328681);
		let mut r = Random::new(42);
		assert_eq!(r.next_int_bound(16), 11);
		let mut r = Random::new(7);
		let mut b = [0i8; 6];
		r.next_bytes(&mut b);
		assert_eq!(b, [-103, 23, 15, -69, 24, 52]);
		assert_eq!(r.next_float(), 0.7491696);
	}

	#[test]
	fn bad_bound() {
		let e = java_try(|| Ok(Random::new(1).next_int_bound(0))).unwrap_err();
		assert_eq!(e.get_message().unwrap(), "bound must be positive");
	}

	#[test]
	fn unseeded_differ() {
		let a = Random::new_unseeded().next_long();
		let b = Random::new_unseeded().next_long();
		assert_ne!(a, b);
	}
}

// Shim modules that ports reach through java::util (see enum_map.rs, zip.rs, lang.rs).
pub use super::enum_map::EnumMap;
pub use super::lang::Arrays;
pub use super::zip;
pub use super::zip::jar;
pub use super::props::Properties;

/// `java.util.concurrent` subset: `ExecutorService` (a `ThreadPoolExecutor` with a fixed number of
/// core threads and an unbounded `LinkedBlockingQueue`, as built by `Executors.newFixedThreadPool`
/// / `newSingleThreadExecutor`), `ThreadFactory`, `TimeUnit`, and the `java.lang.Thread` surface
/// they need (named threads, uncaught-exception handlers, interrupt flags).
///
/// Interruption is cooperative, as in Java: `interrupt()` sets the target thread's flag, which
/// `is_interrupted()` / `Thread::interrupted()` report; blocking calls of this module
/// (`await_termination`) poll the flag and throw `InterruptedException`.
pub mod concurrent {
	use std::cell::RefCell;
	use std::collections::VecDeque;
	use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
	use std::sync::{Arc, Condvar, Mutex, MutexGuard};
	use std::time::{Duration, Instant};

	use crate::java::exceptions::{self, java_try, ThrowableClass, INTERRUPTED_EXCEPTION, RUNTIME_EXCEPTION};
	use crate::java::{JResult, JStr, JavaThrowable};

	/// `java.util.concurrent.RejectedExecutionException`.
	pub static REJECTED_EXECUTION_EXCEPTION: ThrowableClass =
		ThrowableClass { name: "java.util.concurrent.RejectedExecutionException", parent: Some(&RUNTIME_EXCEPTION) };
	/// `java.lang.IllegalThreadStateException`.
	pub static ILLEGAL_THREAD_STATE_EXCEPTION: ThrowableClass =
		ThrowableClass { name: "java.lang.IllegalThreadStateException", parent: Some(&exceptions::ILLEGAL_ARGUMENT_EXCEPTION) };

	/// `java.lang.Runnable` handed to an executor or thread (run once, on another thread).
	pub type Runnable = Box<dyn FnOnce() + Send + 'static>;

	/// `java.lang.Thread.UncaughtExceptionHandler.uncaughtException(Thread t, Throwable e)`.
	pub type UncaughtExceptionHandler = Arc<dyn Fn(&Thread, &JavaThrowable) + Send + Sync + 'static>;

	/// Locks ignoring poisoning (a panicking task must not wedge the pool, as in Java).
	fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
		m.lock().unwrap_or_else(|e| e.into_inner())
	}

	// ---------------------------------------------------------------- TimeUnit

	/// `java.util.concurrent.TimeUnit`.
	#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
	#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
	pub enum TimeUnit {
		NANOSECONDS,
		MICROSECONDS,
		MILLISECONDS,
		SECONDS,
		MINUTES,
		HOURS,
		DAYS,
	}

	impl TimeUnit {
		fn scale_nanos(self) -> i64 {
			match self {
				TimeUnit::NANOSECONDS => 1,
				TimeUnit::MICROSECONDS => 1_000,
				TimeUnit::MILLISECONDS => 1_000_000,
				TimeUnit::SECONDS => 1_000_000_000,
				TimeUnit::MINUTES => 60_000_000_000,
				TimeUnit::HOURS => 3_600_000_000_000,
				TimeUnit::DAYS => 86_400_000_000_000,
			}
		}

		/// `toNanos(long duration)` (saturating at `Long.MIN_VALUE`/`MAX_VALUE`, like Java).
		pub fn to_nanos(self, duration: i64) -> i64 {
			duration.saturating_mul(self.scale_nanos())
		}

		/// `toMillis(long duration)` (saturating).
		pub fn to_millis(self, duration: i64) -> i64 {
			let s = self.scale_nanos();
			if s >= 1_000_000 {
				duration.saturating_mul(s / 1_000_000)
			} else {
				duration / (1_000_000 / s)
			}
		}
	}

	// ---------------------------------------------------------------- Thread

	struct ThreadInner {
		name: Mutex<JStr>,
		interrupted: AtomicBool,
		daemon: AtomicBool,
		started: AtomicBool,
		alive: AtomicBool,
		target: Mutex<Option<Runnable>>,
		handler: Mutex<Option<UncaughtExceptionHandler>>,
		join_handle: Mutex<Option<std::thread::JoinHandle<()>>>,
	}

	/// `java.lang.Thread` (reference type: clones share one thread object).
	#[derive(Clone)]
	pub struct Thread(Arc<ThreadInner>);

	impl std::fmt::Debug for Thread {
		fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
			write!(f, "Thread[{}]", self.get_name())
		}
	}

	impl PartialEq for Thread {
		fn eq(&self, other: &Thread) -> bool {
			Arc::ptr_eq(&self.0, &other.0)
		}
	}
	impl Eq for Thread {}

	/// `Thread.threadInitNumber` (names `Thread-N` for unnamed threads).
	static THREAD_INIT_NUMBER: AtomicI32 = AtomicI32::new(0);

	thread_local! {
		static CURRENT: RefCell<Option<Thread>> = const { RefCell::new(None) };
	}

	impl Thread {
		fn with_parts(target: Option<Runnable>, name: JStr) -> Thread {
			Thread(Arc::new(ThreadInner {
				name: Mutex::new(name),
				interrupted: AtomicBool::new(false),
				daemon: AtomicBool::new(false),
				started: AtomicBool::new(false),
				alive: AtomicBool::new(false),
				target: Mutex::new(target),
				handler: Mutex::new(None),
				join_handle: Mutex::new(None),
			}))
		}

		/// `new Thread(Runnable target, String name)`.
		pub fn new_runnable_string(target: Runnable, name: JStr) -> Thread {
			Thread::with_parts(Some(target), name)
		}

		/// `new Thread(Runnable target)`: named `Thread-N`.
		pub fn new_runnable(target: Runnable) -> Thread {
			let n = THREAD_INIT_NUMBER.fetch_add(1, Ordering::SeqCst);
			Thread::with_parts(Some(target), JStr::from(format!("Thread-{n}")))
		}

		/// `Thread.currentThread()`. Threads not started through this shim (e.g. `main`) get a
		/// thread object on first use, named after the OS thread.
		pub fn current_thread() -> Thread {
			CURRENT.with(|c| {
				let mut c = c.borrow_mut();
				if let Some(t) = c.as_ref() {
					return t.clone();
				}
				let name = match std::thread::current().name() {
					Some(n) => JStr::from(n.to_string()),
					None => JStr::from(format!("Thread-{}", THREAD_INIT_NUMBER.fetch_add(1, Ordering::SeqCst))),
				};
				let t = Thread::with_parts(None, name);
				t.0.started.store(true, Ordering::SeqCst);
				t.0.alive.store(true, Ordering::SeqCst);
				*c = Some(t.clone());
				t
			})
		}

		/// `static boolean interrupted()`: test and clear the current thread's interrupt flag.
		pub fn interrupted() -> bool {
			Thread::current_thread().0.interrupted.swap(false, Ordering::SeqCst)
		}

		/// `getName()`.
		pub fn get_name(&self) -> JStr {
			lock(&self.0.name).clone()
		}

		/// `setName(String)`.
		pub fn set_name(&self, name: JStr) {
			*lock(&self.0.name) = name;
		}

		/// `setDaemon(boolean)`: `IllegalThreadStateException` once started. (Rust threads never keep
		/// the process alive, so the flag is recorded only.)
		pub fn set_daemon(&self, on: bool) {
			if self.0.started.load(Ordering::SeqCst) {
				exceptions::throw(JavaThrowable::without_message(&ILLEGAL_THREAD_STATE_EXCEPTION));
			}
			self.0.daemon.store(on, Ordering::SeqCst);
		}

		/// `isDaemon()`.
		pub fn is_daemon(&self) -> bool {
			self.0.daemon.load(Ordering::SeqCst)
		}

		/// `setUncaughtExceptionHandler(UncaughtExceptionHandler)`.
		pub fn set_uncaught_exception_handler(&self, handler: Option<UncaughtExceptionHandler>) {
			*lock(&self.0.handler) = handler;
		}

		/// `interrupt()`.
		pub fn interrupt(&self) {
			self.0.interrupted.store(true, Ordering::SeqCst);
		}

		/// `isInterrupted()`.
		pub fn is_interrupted(&self) -> bool {
			self.0.interrupted.load(Ordering::SeqCst)
		}

		/// `isAlive()`.
		pub fn is_alive(&self) -> bool {
			self.0.alive.load(Ordering::SeqCst)
		}

		/// `start()`: `IllegalThreadStateException` if already started. An exception escaping the
		/// target goes to the uncaught-exception handler, or (Java's default) is printed to stderr
		/// as `Exception in thread "name" ...`.
		pub fn start(&self) {
			if self.0.started.swap(true, Ordering::SeqCst) {
				exceptions::throw(JavaThrowable::without_message(&ILLEGAL_THREAD_STATE_EXCEPTION));
			}
			self.0.alive.store(true, Ordering::SeqCst);
			let me = self.clone();
			let target = lock(&self.0.target).take();
			let spawned = std::thread::Builder::new().name(self.get_name().to_string()).stack_size(super::JAVA_THREAD_STACK).spawn(move || {
				CURRENT.with(|c| *c.borrow_mut() = Some(me.clone()));
				// PORTING 18g: a non-Java panic (e.g. a Shared guard conflict) unwinding out of
				// java_try must crash the run, not leave the thread silently dead (nothing joins
				// pool workers). The panic hook has already printed the message.
				let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
					let result = java_try(|| {
						if let Some(r) = target {
							r();
						}
						Ok(())
					});
					if let Err(e) = result {
						let handler = lock(&me.0.handler).clone();
						match handler {
							Some(h) => {
								// JAVA: exceptions thrown by the handler itself are ignored by the JVM.
								let _ = java_try(|| {
									h(&me, &e);
									Ok(())
								});
							}
							None => {
								// JAVA: `Exception in thread "name" ` + `e.printStackTrace()`; the
								// port has no stack frames, so only the `Caused by:` chain follows.
								let mut text = format!("Exception in thread \"{}\" {}", me.get_name(), e);
								let mut cause = e.cause.as_deref();
								while let Some(c) = cause {
									text.push_str(&format!("\nCaused by: {c}"));
									cause = c.cause.as_deref();
								}
								eprintln!("{text}");
							}
						}
					}
				}));
				me.0.alive.store(false, Ordering::SeqCst);
				if outcome.is_err() {
					std::process::abort();
				}
			});
			match spawned {
				Ok(h) => *lock(&self.0.join_handle) = Some(h),
				Err(err) => {
					self.0.alive.store(false, Ordering::SeqCst);
					// JAVA: thread creation failure surfaces as OutOfMemoryError("unable to create native thread").
					exceptions::throw(JavaThrowable::new(
						&exceptions::OUT_OF_MEMORY_ERROR,
						format!("unable to create native thread: {err}"),
					));
				}
			}
		}

		/// `join()`: `InterruptedException` if the current thread is interrupted.
		pub fn join(&self) -> JResult<()> {
			loop {
				if Thread::interrupted() {
					return Err(JavaThrowable::without_message(&INTERRUPTED_EXCEPTION));
				}
				if !self.is_alive() {
					if let Some(h) = lock(&self.0.join_handle).take() {
						if let Err(payload) = h.join() {
							// PORTING 18g: propagate a joined thread's non-Java panic to the joiner.
							std::panic::resume_unwind(payload);
						}
					}
					return Ok(());
				}
				std::thread::sleep(Duration::from_millis(10));
			}
		}
	}

	// ---------------------------------------------------------------- ThreadFactory

	/// `java.util.concurrent.ThreadFactory`: `Thread newThread(Runnable r)`.
	pub trait ThreadFactory: Send + Sync {
		fn new_thread(&self, r: Runnable) -> Thread;
	}

	impl<F: Fn(Runnable) -> Thread + Send + Sync> ThreadFactory for F {
		fn new_thread(&self, r: Runnable) -> Thread {
			self(r)
		}
	}

	/// `Executors.DefaultThreadFactory.poolNumber`.
	static POOL_NUMBER: AtomicI32 = AtomicI32::new(1);

	/// `Executors.defaultThreadFactory()` result: non-daemon threads named `pool-N-thread-M`.
	pub struct DefaultThreadFactory {
		thread_number: AtomicI32,
		name_prefix: String,
	}

	impl DefaultThreadFactory {
		fn new() -> DefaultThreadFactory {
			let n = POOL_NUMBER.fetch_add(1, Ordering::SeqCst);
			DefaultThreadFactory { thread_number: AtomicI32::new(1), name_prefix: format!("pool-{n}-thread-") }
		}
	}

	impl ThreadFactory for DefaultThreadFactory {
		fn new_thread(&self, r: Runnable) -> Thread {
			let n = self.thread_number.fetch_add(1, Ordering::SeqCst);
			Thread::new_runnable_string(r, JStr::from(format!("{}{n}", self.name_prefix)))
		}
	}

	// ---------------------------------------------------------------- ExecutorService

	#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
	enum RunState {
		Running,
		Shutdown,
		Stop,
	}

	struct PoolState {
		run_state: RunState,
		queue: VecDeque<Runnable>,
		/// Live workers (created and not yet exited).
		worker_count: usize,
		workers: Vec<Thread>,
	}

	struct PoolInner {
		core_pool_size: usize,
		factory: Box<dyn ThreadFactory>,
		state: Mutex<PoolState>,
		work_available: Condvar,
		termination: Condvar,
	}

	/// `java.util.concurrent.ExecutorService` as returned by `Executors.newFixedThreadPool` /
	/// `newSingleThreadExecutor` (reference type: clones share one pool).
	#[derive(Clone)]
	pub struct ExecutorService(Arc<PoolInner>);

	impl std::fmt::Debug for ExecutorService {
		fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
			let st = lock(&self.0.state);
			write!(
				f,
				"ExecutorService[{:?}, pool size = {}, queued tasks = {}]",
				st.run_state,
				st.worker_count,
				st.queue.len()
			)
		}
	}

	impl PartialEq for ExecutorService {
		fn eq(&self, other: &ExecutorService) -> bool {
			Arc::ptr_eq(&self.0, &other.0)
		}
	}
	impl Eq for ExecutorService {}

	impl ExecutorService {
		fn new_pool(n_threads: i32, factory: Box<dyn ThreadFactory>) -> ExecutorService {
			if n_threads <= 0 {
				exceptions::throw(JavaThrowable::without_message(&exceptions::ILLEGAL_ARGUMENT_EXCEPTION));
			}
			ExecutorService(Arc::new(PoolInner {
				core_pool_size: n_threads as usize,
				factory,
				state: Mutex::new(PoolState {
					run_state: RunState::Running,
					queue: VecDeque::new(),
					worker_count: 0,
					workers: Vec::new(),
				}),
				work_available: Condvar::new(),
				termination: Condvar::new(),
			}))
		}

		/// `execute(Runnable command)`: start a new core worker with `command` as its first task
		/// while fewer than `nThreads` workers exist, otherwise queue it.
		/// `RejectedExecutionException` after shutdown.
		pub fn execute(&self, command: Runnable) {
			let mut st = lock(&self.0.state);
			if st.run_state != RunState::Running {
				drop(st);
				exceptions::throw(JavaThrowable::new(
					&REJECTED_EXECUTION_EXCEPTION,
					format!("Task rejected from {self:?}"),
				));
			}
			if st.worker_count < self.0.core_pool_size {
				st.worker_count += 1;
				drop(st);
				self.add_worker(Some(command));
			} else {
				st.queue.push_back(command);
				drop(st);
				self.0.work_available.notify_one();
			}
		}

		/// Creates and starts a worker thread (`worker_count` is already incremented).
		fn add_worker(&self, first_task: Option<Runnable>) {
			let pool = self.clone();
			let mut created: Option<Thread> = None;
			// JAVA: try { w = new Worker(firstTask) /* calls the ThreadFactory */; workers.add(w);
			// t.start(); } finally { if (!workerStarted) addWorkerFailed(w); }
			let started = java_try(|| {
				let thread = self.0.factory.new_thread(Box::new(move || pool.run_worker(first_task)));
				lock(&self.0.state).workers.push(thread.clone());
				created = Some(thread.clone());
				thread.start();
				Ok(())
			});
			if let Err(e) = started {
				// JAVA: addWorkerFailed: remove the worker (if added), decrementWorkerCount,
				// tryTerminate; then the exception propagates.
				match &created {
					Some(t) => self.worker_exited(t),
					None => {
						let mut st = lock(&self.0.state);
						st.worker_count = st.worker_count.saturating_sub(1);
						let terminated = Self::is_terminated_state(&st);
						drop(st);
						if terminated {
							self.0.termination.notify_all();
						}
					}
				}
				exceptions::throw(e);
			}
		}

		/// `ThreadPoolExecutor.runWorker`.
		fn run_worker(&self, first_task: Option<Runnable>) {
			let me = Thread::current_thread();
			// PORTING 18g: worker_exited also runs if a non-Java panic unwinds out of a task, so
			// worker_count reaches 0 and awaitTermination can return. `exited` skips the second
			// call on paths that already ran it.
			struct ExitGuard<'a> {
				pool: &'a ExecutorService,
				me: &'a Thread,
				exited: bool,
			}
			impl Drop for ExitGuard<'_> {
				fn drop(&mut self) {
					if !self.exited {
						self.exited = true;
						self.pool.worker_exited(self.me);
					}
				}
			}
			let mut guard = ExitGuard { pool: self, me: &me, exited: false };
			let mut task = first_task;
			loop {
				let t = match task.take() {
					Some(t) => t,
					None => match self.get_task() {
						Some(t) => t,
						None => break,
					},
				};
				// JAVA: if pool is stopping, ensure thread is interrupted; if not, clear the flag.
				if lock(&self.0.state).run_state >= RunState::Stop {
					me.interrupt();
				} else {
					Thread::interrupted();
				}
				let result = java_try(|| {
					t();
					Ok(())
				});
				if let Err(e) = result {
					// JAVA: processWorkerExit(completedAbruptly = true): replace the worker, then the
					// exception propagates to the thread's uncaught-exception handler.
					guard.exited = true;
					self.worker_exited(&me);
					let replace = {
						let mut st = lock(&self.0.state);
						let ok = st.run_state < RunState::Stop
							&& (st.run_state == RunState::Running || !st.queue.is_empty())
							&& st.worker_count < self.0.core_pool_size;
						if ok {
							st.worker_count += 1;
						}
						ok
					};
					if replace {
						let _ = java_try(|| {
							self.add_worker(None);
							Ok(())
						});
					}
					exceptions::throw(e);
				}
			}
			guard.exited = true;
			self.worker_exited(&me);
		}

		/// `ThreadPoolExecutor.getTask` for core-only pools: block until a task is available;
		/// `None` once stopped, or shut down with an empty queue.
		fn get_task(&self) -> Option<Runnable> {
			let mut st = lock(&self.0.state);
			loop {
				if st.run_state >= RunState::Stop {
					return None;
				}
				if let Some(t) = st.queue.pop_front() {
					return Some(t);
				}
				if st.run_state >= RunState::Shutdown {
					return None;
				}
				st = self.0.work_available.wait(st).unwrap_or_else(|e| e.into_inner());
			}
		}

		/// Worker bookkeeping on exit plus `tryTerminate`.
		fn worker_exited(&self, worker: &Thread) {
			let mut st = lock(&self.0.state);
			st.worker_count = st.worker_count.saturating_sub(1);
			if let Some(pos) = st.workers.iter().position(|w| w == worker) {
				st.workers.remove(pos);
			}
			let terminated = Self::is_terminated_state(&st);
			drop(st);
			if terminated {
				self.0.termination.notify_all();
			}
		}

		fn is_terminated_state(st: &PoolState) -> bool {
			st.worker_count == 0
				&& (st.run_state >= RunState::Stop || (st.run_state == RunState::Shutdown && st.queue.is_empty()))
		}

		/// `shutdown()`: previously submitted tasks are executed, no new tasks accepted.
		pub fn shutdown(&self) {
			let mut st = lock(&self.0.state);
			if st.run_state < RunState::Shutdown {
				st.run_state = RunState::Shutdown;
			}
			let terminated = Self::is_terminated_state(&st);
			drop(st);
			self.0.work_available.notify_all();
			if terminated {
				self.0.termination.notify_all();
			}
		}

		/// `shutdownNow()`: interrupt all workers and return the tasks that never started.
		pub fn shutdown_now(&self) -> Vec<Runnable> {
			let mut st = lock(&self.0.state);
			if st.run_state < RunState::Stop {
				st.run_state = RunState::Stop;
			}
			for w in &st.workers {
				w.interrupt();
			}
			let pending: Vec<Runnable> = st.queue.drain(..).collect();
			let terminated = Self::is_terminated_state(&st);
			drop(st);
			self.0.work_available.notify_all();
			if terminated {
				self.0.termination.notify_all();
			}
			pending
		}

		/// `isShutdown()`.
		pub fn is_shutdown(&self) -> bool {
			lock(&self.0.state).run_state >= RunState::Shutdown
		}

		/// `isTerminated()`.
		pub fn is_terminated(&self) -> bool {
			let st = lock(&self.0.state);
			st.run_state >= RunState::Shutdown && Self::is_terminated_state(&st)
		}

		/// `awaitTermination(long timeout, TimeUnit unit)`: `true` if terminated, `false` on timeout;
		/// `InterruptedException` if the current thread is (or gets) interrupted while waiting.
		pub fn await_termination(&self, timeout: i64, unit: TimeUnit) -> JResult<bool> {
			const POLL: Duration = Duration::from_millis(50);
			let nanos = unit.to_nanos(timeout);
			let start = Instant::now();
			let deadline = if nanos <= 0 { Some(start) } else { start.checked_add(Duration::from_nanos(nanos as u64)) };
			let mut st = lock(&self.0.state);
			loop {
				if st.run_state >= RunState::Shutdown && Self::is_terminated_state(&st) {
					return Ok(true);
				}
				// `if (nanos <= 0L) return false;` precedes `awaitNanos`, which is what throws
				// `InterruptedException`.
				let wait = match deadline {
					Some(d) => {
						let now = Instant::now();
						if now >= d {
							return Ok(false);
						}
						(d - now).min(POLL)
					}
					None => POLL,
				};
				if Thread::interrupted() {
					return Err(JavaThrowable::without_message(&INTERRUPTED_EXCEPTION));
				}
				st = self.0.termination.wait_timeout(st, wait).unwrap_or_else(|e| e.into_inner()).0;
			}
		}

		/// `close()` (Java 19+): `shutdown()` then wait for termination; on interrupt,
		/// `shutdownNow()` and re-assert the interrupt flag.
		pub fn close(&self) {
			self.shutdown();
			let mut interrupted = false;
			loop {
				match self.await_termination(1, TimeUnit::DAYS) {
					Ok(true) => break,
					Ok(false) => {}
					Err(_) => {
						if !interrupted {
							self.shutdown_now();
							interrupted = true;
						}
					}
				}
			}
			if interrupted {
				Thread::current_thread().interrupt();
			}
		}
	}

	// ---------------------------------------------------------------- Executors

	/// `java.util.concurrent.Executors` (static factory methods).
	pub struct Executors;

	impl Executors {
		/// `defaultThreadFactory()`.
		pub fn default_thread_factory() -> DefaultThreadFactory {
			DefaultThreadFactory::new()
		}

		/// `newFixedThreadPool(int nThreads)`.
		pub fn new_fixed_thread_pool_int(n_threads: i32) -> ExecutorService {
			ExecutorService::new_pool(n_threads, Box::new(DefaultThreadFactory::new()))
		}

		/// `newFixedThreadPool(int nThreads, ThreadFactory threadFactory)`.
		pub fn new_fixed_thread_pool_int_thread_factory(
			n_threads: i32,
			thread_factory: impl ThreadFactory + 'static,
		) -> ExecutorService {
			ExecutorService::new_pool(n_threads, Box::new(thread_factory))
		}

		/// `newSingleThreadExecutor()`.
		pub fn new_single_thread_executor() -> ExecutorService {
			ExecutorService::new_pool(1, Box::new(DefaultThreadFactory::new()))
		}

		/// `newSingleThreadExecutor(ThreadFactory threadFactory)`.
		pub fn new_single_thread_executor_thread_factory(thread_factory: impl ThreadFactory + 'static) -> ExecutorService {
			ExecutorService::new_pool(1, Box::new(thread_factory))
		}
	}

	#[allow(dead_code)]
	fn _assert_send_sync() {
		fn is<T: Send + Sync>() {}
		is::<ExecutorService>();
		is::<Thread>();
	}

	#[cfg(test)]
	mod tests {
		use super::*;
		use std::sync::atomic::AtomicUsize;

		#[test]
		fn fixed_pool_runs_all_tasks_and_terminates() {
			let pool = Executors::new_fixed_thread_pool_int(3);
			let count = Arc::new(AtomicUsize::new(0));
			for _ in 0..20 {
				let c = count.clone();
				pool.execute(Box::new(move || {
					c.fetch_add(1, Ordering::SeqCst);
				}));
			}
			pool.shutdown();
			assert!(pool.is_shutdown());
			assert!(pool.await_termination(10, TimeUnit::SECONDS).unwrap());
			assert!(pool.is_terminated());
			assert_eq!(count.load(Ordering::SeqCst), 20);
		}

		#[test]
		fn thread_factory_names_threads() {
			let pool = Executors::new_single_thread_executor_thread_factory(|r: Runnable| {
				Thread::new_runnable_string(r, JStr::from("named-worker"))
			});
			let name = Arc::new(Mutex::new(String::new()));
			let n = name.clone();
			pool.execute(Box::new(move || {
				*n.lock().unwrap() = Thread::current_thread().get_name().to_string();
			}));
			pool.shutdown();
			assert!(pool.await_termination(10, TimeUnit::SECONDS).unwrap());
			assert_eq!(*name.lock().unwrap(), "named-worker");
		}
	}
}
