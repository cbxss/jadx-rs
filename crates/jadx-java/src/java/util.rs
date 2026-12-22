//! `java.util` collections whose iteration order reaches output.
//!
//! `HashMap`/`HashSet` reproduce `java.util.HashMap` iteration order: power-of-two table,
//! `h ^ (h >>> 16)` spreading, load factor 0.75, new entries appended to their bucket chain, and
//! resize splitting each chain into lo/hi lists that keep relative order. The layout is Java's
//! node layout in an arena: bucket heads, a node arena (hash + `next` link, entries apart) and a
//! free list for removed nodes; iteration walks the heads, then the `next` chains. Treeification is
//! modelled too, because it changes the `next` order Java iterates in: a chain reaching
//! `TREEIFY_THRESHOLD + 1` entries resizes a table shorter than `MIN_TREEIFY_CAPACITY`, otherwise
//! becomes a red-black tree bin (`HashMap.TreeNode`) whose root is moved to the front of the chain
//! (`moveRootToFront`) and whose new nodes are linked right after their tree parent
//! (`putTreeVal`). Equal-hash keys are ordered by a deterministic stand-in for
//! `compareComparables`/`tieBreakOrder` (DIVERGENCES.md).

use std::borrow::Borrow;
use std::marker::PhantomData;
use std::ptr::NonNull;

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

/// "No node" in a bucket head, a `next` link or the free list.
const NIL: u32 = u32::MAX;

/// Per node of the map's arena: the spread hash and the `HashMap.Node.next` link of its bucket
/// chain (or of the free list). Kept apart from the entries so a chain walk reads only these
/// 8 bytes per node until a hash matches.
#[derive(Clone, Copy, Debug)]
struct Link {
	hash: u32,
	next: u32,
}

/// Tree links of one `HashMap.TreeNode`. `node` is the map arena node of the entry, whose
/// `Link.next` order is the `next`/`prev` order; `NIL` once the member was removed from the bin.
#[derive(Clone, Debug)]
struct TreeLinks {
	node: u32,
	h: u32,
	left: Option<usize>,
	right: Option<usize>,
	parent: Option<usize>,
	red: bool,
}

/// A treeified bin: `nodes` is a slab of tree members indexed by member id (removed members stay
/// as detached slots with `node == NIL`).
#[derive(Clone, Debug)]
struct TreeBin {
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

/// Unlink arena node `n` from the chain starting at `*head` (Java's `prev`/`next` fix-up; the
/// chain is singly linked, so the predecessor is found by walking from the head).
fn unlink(head: &mut u32, links: &mut [Link], n: u32) {
	if *head == n {
		*head = links[n as usize].next;
		return;
	}
	let mut p = *head;
	while links[p as usize].next != n {
		p = links[p as usize].next;
		debug_assert!(p != NIL, "node not in its bin");
	}
	links[p as usize].next = links[n as usize].next;
}

impl TreeBin {
	fn is_red(&self, n: Option<usize>) -> bool {
		n.is_some_and(|n| self.nodes[n].red)
	}

	/// The member id of arena node `n`.
	fn member_of(&self, n: u32) -> usize {
		self.nodes.iter().position(|m| m.node == n).expect("node not in its tree bin")
	}

	/// `TreeNode.root()`, starting from member `n`.
	fn root_from(&self, mut n: usize) -> usize {
		while let Some(p) = self.nodes[n].parent {
			n = p;
		}
		n
	}

	/// `TreeNode.moveRootToFront`: unlink `root` from the `next` order and make it the bin head.
	fn move_root_to_front(&self, head: &mut u32, links: &mut [Link], root: usize) {
		let r = self.nodes[root].node;
		if *head != r {
			unlink(head, links, r);
			links[r as usize].next = *head;
			*head = r;
		}
	}

	/// `TreeNode.treeify` of the chain starting at `head` (members numbered in `next` order),
	/// including `moveRootToFront`.
	fn treeify(head: &mut u32, links: &mut [Link]) -> TreeBin {
		let mut nodes = Vec::new();
		let mut e = *head;
		while e != NIL {
			let l = links[e as usize];
			nodes.push(TreeLinks { node: e, h: l.hash, left: None, right: None, parent: None, red: false });
			e = l.next;
		}
		let mut t = TreeBin { nodes };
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
		let root = root.expect("treeify of an empty bin");
		t.move_root_to_front(head, links, root);
		t
	}

	/// `TreeNode.putTreeVal` for a key known to be absent, whose entry is arena node `n` (not
	/// linked yet): links it into the tree and into the `next` order right after its tree parent,
	/// then `moveRootToFront`.
	fn put_tree_val(&mut self, head: &mut u32, links: &mut [Link], n: u32) {
		let h = links[n as usize].hash;
		let root = self.root_from(self.member_of(*head));
		let mut p = root;
		loop {
			let dir = tree_dir(h, self.nodes[p].h);
			let xp = p;
			let next = if dir <= 0 { self.nodes[p].left } else { self.nodes[p].right };
			match next {
				Some(c) => p = c,
				None => {
					let x = self.nodes.len();
					self.nodes.push(TreeLinks { node: n, h, left: None, right: None, parent: Some(xp), red: false });
					if dir <= 0 {
						self.nodes[xp].left = Some(x);
					} else {
						self.nodes[xp].right = Some(x);
					}
					// JAVA: xp.next = x; x.prev = xp
					let xpn = self.nodes[xp].node;
					links[n as usize].next = links[xpn as usize].next;
					links[xpn as usize].next = n;
					let r = self.balance_insertion(root, x);
					self.move_root_to_front(head, links, r);
					return;
				}
			}
		}
	}

	/// `TreeNode.removeTreeNode` of arena node `pn` (unlinked from the chain here; the caller
	/// frees the node). Returns whether the bin stops being a tree (emptied, or too small and
	/// `movable`: `untreeify`, which keeps the chain order).
	fn remove_tree_node(&mut self, head: &mut u32, links: &mut [Link], pn: u32, movable: bool) -> bool {
		let p = self.member_of(pn);
		let old_first = self.member_of(*head);
		unlink(head, links, pn);
		if *head == NIL {
			return true;
		}
		let mut root = self.root_from(old_first);
		if movable {
			let too_small = match (self.nodes[root].right, self.nodes[root].left) {
				(None, _) | (_, None) => true,
				(Some(_), Some(rl)) => self.nodes[rl].left.is_none(),
			};
			if too_small {
				return true; // too small: untreeify (chain order unchanged)
			}
		}
		self.nodes[p].node = NIL;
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
			self.move_root_to_front(head, links, r);
		}
		false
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

/// `java.util.HashMap` as Java lays it out, with the nodes in an arena: `heads[i]` is the first
/// node of bucket `i` (`table[i]`), `links[n].next` is `Node.next`, `entries[n]` the key and value.
/// Removed nodes go on a free list (threaded through `links[n].next`) and are reused by the next
/// insert, so node ids stay stable while they are in a chain or a tree bin.
#[derive(Clone, Debug)]
pub struct HashMap<K, V> {
	heads: Vec<u32>, // empty until first put (lazy, like Java)
	links: Vec<Link>,
	entries: Vec<Option<(K, V)>>, // `None` = on the free list
	free: u32,
	/// Empty while no bin was ever treeified; else parallel to `heads`, `Some` for a treeified
	/// bin (`TreeNode` head).
	trees: Vec<Option<Box<TreeBin>>>,
	init_capacity: usize,
	len: usize,
}

impl<K: JavaHash + Eq, V> Default for HashMap<K, V> {
	fn default() -> Self {
		HashMap::new()
	}
}

/// Iteration in Java's order: bucket index, then chain order.
struct NodeOrder<'a> {
	heads: &'a [u32],
	links: &'a [Link],
	bucket: usize,
	cur: u32,
}

impl Iterator for NodeOrder<'_> {
	type Item = usize;

	#[inline]
	fn next(&mut self) -> Option<usize> {
		while self.cur == NIL {
			let h = *self.heads.get(self.bucket)?;
			self.bucket += 1;
			self.cur = h;
		}
		let n = self.cur as usize;
		self.cur = self.links[n].next;
		Some(n)
	}
}

impl<K: JavaHash + Eq, V> HashMap<K, V> {
	/// `new HashMap<>()`.
	pub fn new() -> Self {
		Self::with_table_capacity(DEFAULT_CAPACITY)
	}

	/// `new HashMap<>(initialCapacity)`.
	pub fn with_capacity(cap: usize) -> Self {
		Self::with_table_capacity(table_size_for(cap))
	}

	fn with_table_capacity(init_capacity: usize) -> Self {
		HashMap {
			heads: Vec::new(),
			links: Vec::new(),
			entries: Vec::new(),
			free: NIL,
			trees: Vec::new(),
			init_capacity,
			len: 0,
		}
	}

	pub fn len(&self) -> usize {
		self.len
	}

	pub fn is_empty(&self) -> bool {
		self.len == 0
	}

	/// `table.length`: 0 while the table is not allocated (Java: `table == null`).
	pub fn table_len(&self) -> usize {
		self.heads.len()
	}

	fn threshold(&self) -> usize {
		self.heads.len() * 3 / 4
	}

	#[inline]
	fn index(&self, h: u32) -> usize {
		(h as usize) & (self.heads.len() - 1)
	}

	#[inline]
	fn is_tree(&self, idx: usize) -> bool {
		!self.trees.is_empty() && self.trees[idx].is_some()
	}

	/// `newNode`: an unlinked node, from the free list if there is one.
	fn alloc(&mut self, hash: u32, k: K, v: V) -> u32 {
		if self.free != NIL {
			let n = self.free;
			self.free = self.links[n as usize].next;
			self.links[n as usize] = Link { hash, next: NIL };
			self.entries[n as usize] = Some((k, v));
			n
		} else {
			let n = self.links.len() as u32;
			self.links.push(Link { hash, next: NIL });
			self.entries.push(Some((k, v)));
			n
		}
	}

	/// Puts an unlinked node on the free list and returns its entry.
	fn release(&mut self, n: u32) -> (K, V) {
		self.links[n as usize].next = self.free;
		self.free = n;
		self.entries[n as usize].take().expect("released a free node")
	}

	#[inline]
	fn entry(&self, n: u32) -> &(K, V) {
		self.entries[n as usize].as_ref().expect("free node in a chain")
	}

	#[inline]
	fn entry_mut(&mut self, n: u32) -> &mut (K, V) {
		self.entries[n as usize].as_mut().expect("free node in a chain")
	}

	fn order(&self) -> NodeOrder<'_> {
		NodeOrder { heads: &self.heads, links: &self.links, bucket: 0, cur: NIL }
	}

	fn resize(&mut self) {
		let old_cap = self.heads.len();
		let new_cap = if old_cap == 0 { self.init_capacity } else { (old_cap * 2).min(MAX_CAPACITY) };
		if new_cap == old_cap {
			return; // JAVA: oldCap >= MAXIMUM_CAPACITY -> threshold = Integer.MAX_VALUE
		}
		self.heads.resize(new_cap, NIL);
		let has_trees = !self.trees.is_empty();
		if has_trees {
			self.trees.resize_with(new_cap, || None);
		}
		for j in 0..old_cap {
			let first = self.heads[j];
			if first == NIL {
				continue;
			}
			let fl = self.links[first as usize];
			if fl.next == NIL {
				// JAVA: e.next == null -> newTab[e.hash & (newCap - 1)] = e (a lone TreeNode stays one)
				let idx = (fl.hash as usize) & (new_cap - 1);
				if idx != j {
					self.heads[j] = NIL;
					self.heads[idx] = first;
					if has_trees {
						self.trees[idx] = self.trees[j].take();
					}
				}
				continue;
			}
			// lo/hi split preserving order (HashMap.resize / TreeNode.split)
			let (mut lo_h, mut lo_t, mut hi_h, mut hi_t) = (NIL, NIL, NIL, NIL);
			let (mut lc, mut hc) = (0usize, 0usize);
			let mut e = first;
			while e != NIL {
				let l = self.links[e as usize];
				if (l.hash as usize) & old_cap == 0 {
					if lo_t == NIL {
						lo_h = e;
					} else {
						self.links[lo_t as usize].next = e;
					}
					lo_t = e;
					lc += 1;
				} else {
					if hi_t == NIL {
						hi_h = e;
					} else {
						self.links[hi_t as usize].next = e;
					}
					hi_t = e;
					hc += 1;
				}
				e = l.next;
			}
			if lo_t != NIL {
				self.links[lo_t as usize].next = NIL;
			}
			if hi_t != NIL {
				self.links[hi_t as usize].next = NIL;
			}
			self.heads[j] = lo_h;
			self.heads[j + old_cap] = hi_h;
			if has_trees {
				if let Some(tree) = self.trees[j].take() {
					self.split_tree(tree, j, old_cap, lc, hc);
				}
			}
		}
	}

	/// The tree half of `TreeNode.split`, after the chain was split into lo/hi halves: a half of
	/// at most `UNTREEIFY_THRESHOLD` entries is untreeified, a bigger one is re-treeified if the
	/// other half is non-empty, else keeps the old tree as is.
	fn split_tree(&mut self, tree: Box<TreeBin>, index: usize, bit: usize, lc: usize, hc: usize) {
		let mut old = Some(tree);
		if lc > UNTREEIFY_THRESHOLD {
			if hc != 0 {
				self.treeify_at(index);
			} else {
				self.trees[index] = old.take();
			}
		}
		if hc > UNTREEIFY_THRESHOLD {
			if lc != 0 {
				self.treeify_at(index + bit);
			} else {
				self.trees[index + bit] = old.take();
			}
		}
	}

	/// `hd.treeify(tab)` on bucket `idx` (including `moveRootToFront`).
	fn treeify_at(&mut self, idx: usize) {
		if self.trees.is_empty() {
			self.trees.resize_with(self.heads.len(), || None);
		}
		let tree = TreeBin::treeify(&mut self.heads[idx], &mut self.links);
		self.trees[idx] = Some(Box::new(tree));
	}

	/// `treeifyBin`: resize a table shorter than `MIN_TREEIFY_CAPACITY`, else treeify the bin.
	fn treeify_bin(&mut self, idx: usize) {
		if self.heads.len() < MIN_TREEIFY_CAPACITY {
			self.resize();
		} else {
			self.treeify_at(idx);
		}
	}

	/// `putTreeVal` of unlinked node `n` into tree bin `idx`.
	fn put_tree_node(&mut self, idx: usize, n: u32) {
		let tree = self.trees[idx].as_mut().expect("not a tree bin");
		tree.put_tree_val(&mut self.heads[idx], &mut self.links, n);
	}

	/// `put`: returns the previous value. Existing keys keep their position.
	pub fn insert(&mut self, k: K, v: V) -> Option<V> {
		if self.heads.is_empty() {
			self.resize();
		}
		let h = spread(k.java_hash());
		let idx = self.index(h);
		let mut e = self.heads[idx];
		let mut tail = NIL;
		let mut count = 0usize;
		while e != NIL {
			let l = self.links[e as usize];
			if l.hash == h && self.entry(e).0 == k {
				return Some(std::mem::replace(&mut self.entry_mut(e).1, v));
			}
			tail = e;
			count += 1;
			e = l.next;
		}
		let n = self.alloc(h, k, v);
		if self.is_tree(idx) {
			self.put_tree_node(idx, n);
		} else {
			if tail == NIL {
				self.heads[idx] = n;
			} else {
				self.links[tail as usize].next = n;
			}
			// JAVA: binCount >= TREEIFY_THRESHOLD - 1 -> treeifyBin(tab, hash)
			if count + 1 > TREEIFY_THRESHOLD {
				self.treeify_bin(idx);
			}
		}
		self.len += 1;
		if self.len > self.threshold() {
			self.resize();
		}
		None
	}

	/// The node holding `k`, or `NIL`.
	#[inline]
	fn find<Q: JavaHash + Eq + ?Sized>(&self, k: &Q) -> u32
	where
		K: Borrow<Q>,
	{
		self.find_hashed(k.java_hash(), k)
	}

	/// `find` with `k.hashCode()` supplied by the caller (`java_hash` must equal it).
	#[inline]
	fn find_hashed<Q: Eq + ?Sized>(&self, java_hash: i32, k: &Q) -> u32
	where
		K: Borrow<Q>,
	{
		if self.heads.is_empty() {
			return NIL;
		}
		let h = spread(java_hash);
		let mut e = self.heads[self.index(h)];
		while e != NIL {
			let l = self.links[e as usize];
			if l.hash == h && self.entry(e).0.borrow() == k {
				return e;
			}
			e = l.next;
		}
		NIL
	}

	pub fn get<Q: JavaHash + Eq + ?Sized>(&self, k: &Q) -> Option<&V>
	where
		K: Borrow<Q>,
	{
		match self.find(k) {
			NIL => None,
			n => Some(&self.entry(n).1),
		}
	}

	/// `get(k)` where the caller already holds `k.hashCode()` (e.g. Java's `ObjectType.hash`,
	/// which is `objName.hashCode()`). Same bucket and the same equality test, so the same entry.
	pub fn get_with_java_hash<Q: JavaHash + Eq + ?Sized>(&self, java_hash: i32, k: &Q) -> Option<&V>
	where
		K: Borrow<Q>,
	{
		debug_assert_eq!(java_hash, k.java_hash(), "get_with_java_hash: hash is not k.hashCode()");
		match self.find_hashed(java_hash, k) {
			NIL => None,
			n => Some(&self.entry(n).1),
		}
	}

	pub fn get_mut<Q: JavaHash + Eq + ?Sized>(&mut self, k: &Q) -> Option<&mut V>
	where
		K: Borrow<Q>,
	{
		match self.find(k) {
			NIL => None,
			n => Some(&mut self.entry_mut(n).1),
		}
	}

	pub fn contains_key<Q: JavaHash + Eq + ?Sized>(&self, k: &Q) -> bool
	where
		K: Borrow<Q>,
	{
		self.find(k) != NIL
	}

	/// `remove` (`removeNode(..., movable = true)`): the rest of the chain keeps its order,
	/// except that a tree bin's root moves to the front.
	pub fn remove<Q: JavaHash + Eq + ?Sized>(&mut self, k: &Q) -> Option<V>
	where
		K: Borrow<Q>,
	{
		if self.heads.is_empty() {
			return None;
		}
		let h = spread(k.java_hash());
		let idx = self.index(h);
		let mut prev = NIL;
		let mut e = self.heads[idx];
		while e != NIL {
			let l = self.links[e as usize];
			if l.hash == h && self.entry(e).0.borrow() == k {
				break;
			}
			prev = e;
			e = l.next;
		}
		if e == NIL {
			return None;
		}
		self.len -= 1;
		if self.is_tree(idx) {
			let tree = self.trees[idx].as_mut().unwrap();
			if tree.remove_tree_node(&mut self.heads[idx], &mut self.links, e, true) {
				self.trees[idx] = None;
			}
		} else if prev == NIL {
			self.heads[idx] = self.links[e as usize].next;
		} else {
			self.links[prev as usize].next = self.links[e as usize].next;
		}
		Some(self.release(e).1)
	}

	/// `computeIfAbsent` (value never null): a new entry goes to the FRONT of a list bin.
	pub fn compute_if_absent(&mut self, k: K, f: impl FnOnce(&K) -> V) -> &mut V {
		if self.len > self.threshold() || self.heads.is_empty() {
			self.resize();
		}
		let h = spread(k.java_hash());
		let idx = self.index(h);
		let mut e = self.heads[idx];
		let mut bin_count = 0usize;
		while e != NIL {
			let l = self.links[e as usize];
			if l.hash == h && self.entry(e).0 == k {
				return &mut self.entry_mut(e).1;
			}
			bin_count += 1;
			e = l.next;
		}
		let v = f(&k);
		let n = self.alloc(h, k, v);
		if self.is_tree(idx) {
			self.put_tree_node(idx, n);
		} else {
			self.links[n as usize].next = self.heads[idx];
			self.heads[idx] = n;
			if bin_count >= TREEIFY_THRESHOLD - 1 {
				self.treeify_bin(idx);
			}
		}
		self.len += 1;
		&mut self.entry_mut(n).1
	}

	pub fn clear(&mut self) {
		self.heads.fill(NIL);
		self.links.clear();
		self.entries.clear();
		self.free = NIL;
		self.trees.clear();
		self.len = 0;
	}

	/// Iteration in Java's order: bucket index, then chain order.
	pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
		let entries = &self.entries;
		self.order().map(move |n| {
			let (k, v) = entries[n].as_ref().expect("free node in a chain");
			(k, v)
		})
	}

	pub fn iter_mut(&mut self) -> impl Iterator<Item = (&K, &mut V)> {
		let order = NodeOrder { heads: &self.heads, links: &self.links, bucket: 0, cur: NIL };
		let len = self.entries.len();
		let base = self.entries.as_mut_ptr();
		order.map(move |n| {
			assert!(n < len);
			// SAFETY: `base` points to `entries`, which stays mutably borrowed for the iterator's
			// lifetime (heads/links are borrowed shared and not modified). Every node id is
			// yielded at most once (each node is in exactly one chain, each chain is walked once),
			// so no two returned references alias.
			let e = unsafe { &mut *base.add(n) };
			let (k, v) = e.as_mut().expect("free node in a chain");
			(&*k, v)
		})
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
		for idx in 0..self.heads.len() {
			let tree_bin = self.is_tree(idx);
			let mut prev = NIL;
			let mut e = self.heads[idx];
			while e != NIL {
				let next = self.links[e as usize].next;
				let (k, v) = self.entry_mut(e);
				if f(k, v) {
					prev = e;
				} else {
					if tree_bin {
						let tree = self.trees[idx].as_mut().unwrap();
						if tree.remove_tree_node(&mut self.heads[idx], &mut self.links, e, false) {
							self.trees[idx] = None; // bin emptied
						}
					} else if prev == NIL {
						self.heads[idx] = next;
					} else {
						self.links[prev as usize].next = next;
					}
					self.release(e);
					self.len -= 1;
				}
				e = next;
			}
		}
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

	/// `new HashSet<>(Collection c)` (JDK 19+): `HashMap.newHashMap(Math.max(c.size(), 12))`,
	/// i.e. initial capacity `ceil(max(n, 12) / 0.75)`, then `addAll(c)` in `c`'s order.
	pub fn from_collection<I>(c: I) -> Self
	where
		I: IntoIterator<Item = K>,
		I::IntoIter: ExactSizeIterator,
	{
		let it = c.into_iter();
		let n = it.len().max(12);
		let mut s = HashSet::with_capacity((n as f64 / 0.75).ceil() as usize);
		for k in it {
			s.add(k);
		}
		s
	}

	/// `add`: true if newly added (one probe: `map.put(e, PRESENT) == null`).
	pub fn add(&mut self, k: K) -> bool {
		self.map.insert(k, ()).is_none()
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

	/// The backing map's `table.length` (0 while not allocated).
	pub fn table_len(&self) -> usize {
		self.map.table_len()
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

	/// Not Java (PORTING.md 25 L2): the raw bit word, bit `i` = ordinal `i`.
	#[inline]
	pub fn bits(&self) -> u64 {
		self.bits
	}

	/// Not Java (PORTING.md 25 L2): the set whose bit word is `bits` (no bit at or past
	/// `E::VALUES.len()`).
	#[inline]
	pub fn from_bits(bits: u64) -> Self {
		debug_assert!(E::VALUES.len() >= 64 || bits >> E::VALUES.len() == 0);
		EnumSet { bits, _e: PhantomData }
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
///
/// Layout (not Java, PORTING.md 23 M2, 26 B7): `words` is an exact-length boxed slice (Java's
/// `long[]`: `words().len()` is `words.length`), kept as its raw parts (`store`, `len1`); `meta`
/// packs `wordsInUse` (low 30 bits) with the `sizeIsSticky` and EmptyBitSet-kind flags, so the
/// struct is 16 B.
///
/// PORTING.md §32 D6: a one-word array (`words.length == 1`, every set of at most 64 bits, so
/// most dominator / frontier sets) lives inline in `store` instead of in an 8 B heap block. Only
/// the storage changes: `words()` is the same slice, `words.length` is unchanged, and every
/// operation goes through `words()` / `words_mut()` / `grow_words`. `len1` is `words.length + 1`
/// (non-zero, so `Option<BitSet>` keeps its 16 B niche).
pub struct BitSet {
	store: WordStore,
	len1: std::num::NonZeroU32,
	meta: u32,
}

/// `BitSet` word storage: the heap buffer (`words.length` 0 = dangling, or >= 2) or the one word.
#[derive(Clone, Copy)]
union WordStore {
	heap: NonNull<u64>,
	inline: u64,
}

const _: () = assert!(std::mem::size_of::<BitSet>() == 16);
const _: () = assert!(std::mem::size_of::<Option<BitSet>>() == 16);

const META_WIU: u32 = (1 << 30) - 1;
const META_STICKY: u32 = 1 << 30;
const META_EMPTY_KIND: u32 = 1 << 31;

// The set owns its words, as `Box<[u64]>` does.
unsafe impl Send for BitSet {}
unsafe impl Sync for BitSet {}

impl Drop for BitSet {
	fn drop(&mut self) {
		self.free_words();
	}
}

impl std::fmt::Debug for BitSet {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("BitSet")
			.field("words", &self.words())
			.field("words_in_use", &(self.wiu() as u32))
			.field("size_is_sticky", &self.size_is_sticky())
			.field("empty_kind", &self.empty_kind())
			.finish()
	}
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

#[inline(always)]
fn len1_of(len: usize) -> std::num::NonZeroU32 {
	let l = u32::try_from(len).ok().and_then(|l| l.checked_add(1)).expect("BitSet too large");
	// SAFETY: `l = len + 1 >= 1`.
	unsafe { std::num::NonZeroU32::new_unchecked(l) }
}

impl BitSet {
	#[inline]
	fn meta_of(words_in_use: usize, size_is_sticky: bool, empty_kind: bool) -> u32 {
		assert!(words_in_use <= META_WIU as usize, "BitSet too large");
		let mut meta = words_in_use as u32;
		if size_is_sticky {
			meta |= META_STICKY;
		}
		if empty_kind {
			meta |= META_EMPTY_KIND;
		}
		meta
	}

	/// An empty (zero-length) word array.
	#[inline(always)]
	const fn no_words() -> WordStore {
		WordStore { heap: NonNull::dangling() }
	}

	/// The storage of a copy of `words` (inline for one word, heap otherwise).
	#[inline]
	fn store_of(words: &[u64]) -> WordStore {
		match words.len() {
			0 => Self::no_words(),
			1 => WordStore { inline: words[0] },
			_ => {
				let b: Box<[u64]> = Box::from(words);
				WordStore { heap: NonNull::new(Box::into_raw(b).cast::<u64>()).expect("Box is non-null") }
			}
		}
	}

	/// The storage of `len` zero words (inline for one word, heap otherwise).
	#[inline]
	fn store_zeroed(len: usize) -> WordStore {
		match len {
			0 => Self::no_words(),
			1 => WordStore { inline: 0 },
			_ => {
				let b: Box<[u64]> = vec![0u64; len].into_boxed_slice();
				WordStore { heap: NonNull::new(Box::into_raw(b).cast::<u64>()).expect("Box is non-null") }
			}
		}
	}

	#[inline]
	fn from_parts(words: Box<[u64]>, words_in_use: usize, size_is_sticky: bool, empty_kind: bool) -> BitSet {
		let meta = Self::meta_of(words_in_use, size_is_sticky, empty_kind);
		let len1 = len1_of(words.len());
		let store = match words.len() {
			0 | 1 => Self::store_of(&words),
			_ => WordStore { heap: NonNull::new(Box::into_raw(words).cast::<u64>()).expect("Box is non-null") },
		};
		BitSet { store, len1, meta }
	}

	/// `from_parts` with a copy of `words` (no intermediate box).
	#[inline]
	fn from_slice(words: &[u64], words_in_use: usize, size_is_sticky: bool, empty_kind: bool) -> BitSet {
		let meta = Self::meta_of(words_in_use, size_is_sticky, empty_kind);
		BitSet { store: Self::store_of(words), len1: len1_of(words.len()), meta }
	}

	/// `from_parts` with `len` zero words.
	#[inline]
	fn from_zeroed(len: usize, words_in_use: usize, size_is_sticky: bool, empty_kind: bool) -> BitSet {
		let meta = Self::meta_of(words_in_use, size_is_sticky, empty_kind);
		BitSet { store: Self::store_zeroed(len), len1: len1_of(len), meta }
	}

	/// Java `words.length`.
	#[inline(always)]
	fn words_len(&self) -> usize {
		(self.len1.get() - 1) as usize
	}

	/// Java `words`.
	#[inline(always)]
	fn words(&self) -> &[u64] {
		let len = self.words_len();
		if len == 1 {
			// SAFETY: a one-word array is the `inline` field.
			std::slice::from_ref(unsafe { &self.store.inline })
		} else {
			// SAFETY: otherwise `heap` / `len` are the raw parts of a `Box<[u64]>` this set owns
			// (dangling for an empty array).
			unsafe { std::slice::from_raw_parts(self.store.heap.as_ptr(), len) }
		}
	}

	#[inline(always)]
	fn words_mut(&mut self) -> &mut [u64] {
		let len = self.words_len();
		if len == 1 {
			// SAFETY: as `words`; `&mut self` makes the borrow unique.
			std::slice::from_mut(unsafe { &mut self.store.inline })
		} else {
			// SAFETY: as `words`; `&mut self` makes the borrow unique.
			unsafe { std::slice::from_raw_parts_mut(self.store.heap.as_ptr(), len) }
		}
	}

	/// Frees the words, leaving an empty (zero-length) array.
	fn free_words(&mut self) {
		let len = self.words_len();
		if len >= 2 {
			// SAFETY: `heap` / `len` are the raw parts of a `Box<[u64]>` this set owns; the parts
			// are replaced by an empty array right after, so it is freed once.
			drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(self.store.heap.as_ptr(), len)) });
		}
		self.store = Self::no_words();
		self.len1 = len1_of(0);
	}

	/// Java `words = Arrays.copyOf(words, len)` for `len >= words.length`.
	fn grow_words(&mut self, len: usize) {
		let copy = self.words();
		debug_assert!(copy.len() <= len);
		let store = if len == 1 {
			WordStore { inline: copy.first().copied().unwrap_or(0) }
		} else {
			let mut grown = vec![0u64; len].into_boxed_slice();
			grown[..copy.len()].copy_from_slice(copy);
			if len == 0 {
				Self::no_words()
			} else {
				WordStore { heap: NonNull::new(Box::into_raw(grown).cast::<u64>()).expect("Box is non-null") }
			}
		};
		self.free_words();
		self.store = store;
		self.len1 = len1_of(len);
	}

	#[inline(always)]
	fn size_is_sticky(&self) -> bool {
		self.meta & META_STICKY != 0
	}

	#[inline(always)]
	fn empty_kind(&self) -> bool {
		self.meta & META_EMPTY_KIND != 0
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
		BitSet::from_zeroed(word_index(BITS_PER_WORD - 1) + 1, 0, false, false)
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
		BitSet::from_zeroed(len, 0, true, false)
	}

	/// `new BitSet(int nbits)` (overload-suffixed alias of `with_capacity`).
	pub fn new_int(nbits: i32) -> BitSet {
		BitSet::with_capacity(nbits)
	}

	/// `new EmptyBitSet()` (`super(0)`): the immutable-empty kind.
	pub fn new_empty_kind() -> BitSet {
		let mut s = BitSet::with_capacity(0);
		s.meta |= META_EMPTY_KIND;
		s
	}

	/// `instanceof EmptyBitSet`.
	pub fn is_empty_kind(&self) -> bool {
		self.empty_kind()
	}

	fn unsupported_if_empty_kind(&self) {
		if self.empty_kind() {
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
		let words: Box<[u64]> = longs[..n].iter().map(|&l| l as u64).collect();
		let n = words.len();
		BitSet::from_parts(words, n, false, false)
	}

	/// `toLongArray()`.
	pub fn to_long_array(&self) -> Vec<i64> {
		self.words()[..self.wiu()].iter().map(|&w| w as i64).collect()
	}

	/// `wordsInUse`.
	#[inline]
	fn wiu(&self) -> usize {
		(self.meta & META_WIU) as usize
	}

	#[inline]
	fn set_wiu(&mut self, n: usize) {
		debug_assert!(n <= META_WIU as usize);
		self.meta = (self.meta & !META_WIU) | n as u32;
	}

	fn recalculate_words_in_use(&mut self) {
		let mut i = self.wiu();
		while i > 0 && self.words()[i - 1] == 0 {
			i -= 1;
		}
		self.set_wiu(i);
	}

	fn ensure_capacity(&mut self, words_required: usize) {
		if self.words().len() < words_required {
			let request = (2 * self.words().len()).max(words_required);
			// JAVA: words = Arrays.copyOf(words, request)
			// PORTING.md §32 D6: inline when `request` is one word.
			self.grow_words(request);
			self.meta &= !META_STICKY;
		}
	}

	fn expand_to(&mut self, word_index: usize) {
		let words_required = word_index + 1;
		if self.wiu() < words_required {
			self.ensure_capacity(words_required);
			self.set_wiu(words_required);
		}
	}

	/// `flip(int bitIndex)`.
	pub fn flip_int(&mut self, bit_index: i32) {
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		self.expand_to(wi);
		self.words_mut()[wi] ^= 1u64 << (bit_index & 63);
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
			self.words_mut()[start] ^= first_mask & last_mask;
		} else {
			self.words_mut()[start] ^= first_mask;
			for i in start + 1..end {
				self.words_mut()[i] ^= WORD_MASK;
			}
			self.words_mut()[end] ^= last_mask;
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
		self.words_mut()[wi] |= 1u64 << (bit_index & 63);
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
			self.words_mut()[start] |= first_mask & last_mask;
		} else {
			self.words_mut()[start] |= first_mask;
			for i in start + 1..end {
				self.words_mut()[i] = WORD_MASK;
			}
			self.words_mut()[end] |= last_mask;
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
		if wi >= self.wiu() {
			return;
		}
		self.words_mut()[wi] &= !(1u64 << (bit_index & 63));
		self.recalculate_words_in_use();
	}

	/// `clear(int fromIndex, int toIndex)`.
	pub fn clear_int_int(&mut self, from_index: i32, mut to_index: i32) {
		check_range(from_index, to_index);
		if from_index == to_index {
			return;
		}
		let start = word_index(from_index);
		if start >= self.wiu() {
			return;
		}
		let mut end = word_index(to_index - 1);
		if end >= self.wiu() {
			to_index = self.length();
			end = self.wiu() - 1;
		}
		let first_mask = WORD_MASK << (from_index & 63);
		let last_mask = WORD_MASK >> ((-to_index) & 63);
		if start == end {
			self.words_mut()[start] &= !(first_mask & last_mask);
		} else {
			self.words_mut()[start] &= !first_mask;
			for i in start + 1..end {
				self.words_mut()[i] = 0;
			}
			self.words_mut()[end] &= !last_mask;
		}
		self.recalculate_words_in_use();
	}

	/// `clear()`.
	pub fn clear(&mut self) {
		while self.wiu() > 0 {
			self.set_wiu(self.wiu() - 1);
			let w = self.wiu();
			self.words_mut()[w] = 0;
		}
	}

	/// `get(int bitIndex)`.
	pub fn get_int(&self, bit_index: i32) -> bool {
		// JAVA: EmptyBitSet.get(int) returns false (no index check)
		if self.empty_kind() {
			return false;
		}
		if bit_index < 0 {
			bitset_ioobe(format!("bitIndex < 0: {bit_index}"));
		}
		let wi = word_index(bit_index);
		wi < self.wiu() && (self.words()[wi] & (1u64 << (bit_index & 63))) != 0
	}

	/// `get(int fromIndex, int toIndex)`.
	pub fn get_int_int(&self, from_index: i32, mut to_index: i32) -> BitSet {
		// JAVA: EmptyBitSet.get(int, int) returns EMPTY
		if self.empty_kind() {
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
			result.words_mut()[i] = if word_aligned {
				self.words()[source_index]
			} else {
				(self.words()[source_index] >> shift) | (self.words()[source_index + 1] << ((64 - shift) & 63))
			};
			source_index += 1;
		}
		let last_word_mask = WORD_MASK >> ((-to_index) & 63);
		result.words_mut()[target_words - 1] = if ((to_index - 1) & 63) < (from_index & 63) {
			(self.words()[source_index] >> shift) | ((self.words()[source_index + 1] & last_word_mask) << ((64 - shift) & 63))
		} else {
			(self.words()[source_index] & last_word_mask) >> shift
		};
		result.set_wiu(target_words);
		result.recalculate_words_in_use();
		result
	}

	/// `nextSetBit(int fromIndex)`.
	pub fn next_set_bit(&self, from_index: i32) -> i32 {
		// JAVA: EmptyBitSet.nextSetBit returns -1
		if self.empty_kind() {
			return -1;
		}
		if from_index < 0 {
			bitset_ioobe(format!("fromIndex < 0: {from_index}"));
		}
		let mut u = word_index(from_index);
		if u >= self.wiu() {
			return -1;
		}
		let mut word = self.words()[u] & (WORD_MASK << (from_index & 63));
		loop {
			if word != 0 {
				return (u as i32) * BITS_PER_WORD + word.trailing_zeros() as i32;
			}
			u += 1;
			if u == self.wiu() {
				return -1;
			}
			word = self.words()[u];
		}
	}

	/// `nextClearBit(int fromIndex)`.
	pub fn next_clear_bit(&self, from_index: i32) -> i32 {
		if from_index < 0 {
			bitset_ioobe(format!("fromIndex < 0: {from_index}"));
		}
		let mut u = word_index(from_index);
		if u >= self.wiu() {
			return from_index;
		}
		let mut word = !self.words()[u] & (WORD_MASK << (from_index & 63));
		loop {
			if word != 0 {
				return (u as i32) * BITS_PER_WORD + word.trailing_zeros() as i32;
			}
			u += 1;
			if u == self.wiu() {
				return self.wiu() as i32 * BITS_PER_WORD;
			}
			word = !self.words()[u];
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
		if u as usize >= self.wiu() {
			return self.length() - 1;
		}
		let mut word = self.words()[u as usize] & (WORD_MASK >> (-(from_index + 1) & 63));
		loop {
			if word != 0 {
				return (u as i32 + 1) * BITS_PER_WORD - 1 - word.leading_zeros() as i32;
			}
			if u == 0 {
				return -1;
			}
			u -= 1;
			word = self.words()[u as usize];
		}
	}

	/// `length()`.
	pub fn length(&self) -> i32 {
		// JAVA: EmptyBitSet.length returns 0
		if self.empty_kind() || self.wiu() == 0 {
			return 0;
		}
		BITS_PER_WORD * (self.wiu() as i32 - 1)
			+ (BITS_PER_WORD - self.words()[self.wiu() - 1].leading_zeros() as i32)
	}

	/// `isEmpty()`.
	pub fn is_empty(&self) -> bool {
		// JAVA: EmptyBitSet.isEmpty returns true
		self.empty_kind() || self.wiu() == 0
	}

	/// `intersects(BitSet)`.
	pub fn intersects(&self, set: &BitSet) -> bool {
		let n = self.wiu().min(set.wiu());
		(0..n).any(|i| self.words()[i] & set.words()[i] != 0)
	}

	/// `cardinality()`.
	pub fn cardinality(&self) -> i32 {
		// JAVA: EmptyBitSet.cardinality returns 0
		if self.empty_kind() {
			return 0;
		}
		self.words()[..self.wiu()].iter().map(|w| w.count_ones() as i32).sum()
	}

	/// `and(BitSet)`. (Java's `this == set` early return can't occur: `&mut self` and `&set` never alias.)
	pub fn and(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		while self.wiu() > set.wiu() {
			self.set_wiu(self.wiu() - 1);
			let w = self.wiu();
			self.words_mut()[w] = 0;
		}
		for i in 0..self.wiu() {
			self.words_mut()[i] &= set.words()[i];
		}
		self.recalculate_words_in_use();
	}

	/// `or(BitSet)`.
	pub fn or(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let words_in_common = self.wiu().min(set.wiu());
		if self.wiu() < set.wiu() {
			self.ensure_capacity(set.wiu());
			self.set_wiu(set.wiu());
		}
		for i in 0..words_in_common {
			self.words_mut()[i] |= set.words()[i];
		}
		if words_in_common < set.wiu() {
			self.words_mut()[words_in_common..set.wiu()].copy_from_slice(&set.words()[words_in_common..set.wiu()]);
		}
	}

	/// `xor(BitSet)`.
	pub fn xor(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let words_in_common = self.wiu().min(set.wiu());
		if self.wiu() < set.wiu() {
			self.ensure_capacity(set.wiu());
			self.set_wiu(set.wiu());
		}
		for i in 0..words_in_common {
			self.words_mut()[i] ^= set.words()[i];
		}
		if words_in_common < set.wiu() {
			self.words_mut()[words_in_common..set.wiu()].copy_from_slice(&set.words()[words_in_common..set.wiu()]);
		}
		self.recalculate_words_in_use();
	}

	/// `andNot(BitSet)`.
	pub fn and_not(&mut self, set: &BitSet) {
		self.unsupported_if_empty_kind();
		let n = self.wiu().min(set.wiu());
		for i in (0..n).rev() {
			self.words_mut()[i] &= !set.words()[i];
		}
		self.recalculate_words_in_use();
	}

	/// `size()`.
	pub fn size(&self) -> i32 {
		// JAVA: EmptyBitSet.size returns 0
		if self.empty_kind() {
			return 0;
		}
		self.words().len() as i32 * BITS_PER_WORD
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
		// JAVA: words.clone() then trimToSize() unless sticky; the trimmed copy is made directly.
		let words: &[u64] = if self.size_is_sticky() { self.words() } else { &self.words()[..self.wiu()] };
		BitSet::from_slice(words, self.wiu(), self.size_is_sticky(), self.empty_kind())
	}
}

/// `equals(Object)`: compares set bits only (kind and capacity ignored, as in Java).
impl PartialEq for BitSet {
	fn eq(&self, other: &Self) -> bool {
		let n = self.wiu();
		if n != other.wiu() {
			return false;
		}
		// Word loop instead of the slice `==` (a `memcmp` call): most sets are 1-2 words, where
		// the call costs more than the compare (PORTING.md 24g C7). Same result.
		let (a, b) = (&self.words()[..n], &other.words()[..n]);
		let mut i = 0;
		while i < n {
			if a[i] != b[i] {
				return false;
			}
			i += 1;
		}
		true
	}
}

impl Eq for BitSet {}

impl std::hash::Hash for BitSet {
	fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
		self.words()[..self.wiu()].hash(state);
	}
}

/// `hashCode()`.
impl JavaHash for BitSet {
	fn java_hash(&self) -> i32 {
		let mut h: i64 = 1234;
		let mut i = self.wiu();
		while i > 0 {
			i -= 1;
			h ^= (self.words()[i] as i64).wrapping_mul(i as i64 + 1);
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
	fn get_with_java_hash_equals_get() {
		use crate::java::JStr;
		let mut m: HashMap<JStr, i32> = HashMap::new();
		for i in 0..300 {
			m.insert(JStr::from(format!("java.lang.C{i}").as_str()), i);
		}
		for i in 0..400 {
			let k = JStr::from(format!("java.lang.C{i}").as_str());
			assert_eq!(m.get_with_java_hash(k.java_hash(), &k), m.get(&k));
		}
		let empty: HashMap<JStr, i32> = HashMap::new();
		let k = JStr::from("x");
		assert_eq!(empty.get_with_java_hash(k.java_hash(), &k), None);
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

	fn order_key(r: &mut Random, kind: i32) -> i32 {
		match kind {
			1 => r.next_int_bound(300),
			2 => r.next_int_bound(48) * 64 + r.next_int_bound(3),
			_ => r.next_int_bound(60) * 16,
		}
	}

	/// Mirrors `MapOrder.mapRun` (JDK 25): seeded put / remove / computeIfAbsent / get /
	/// `entrySet().removeIf` / clear mix, folding every return value and, every 25 steps, the
	/// whole iteration order into a checksum. Kind 1: plain keys with many resizes; kind 2: keys
	/// colliding in tree bins that split on resize; kind 3: chains that resize small tables.
	fn map_order_run(seed: i64, cap: usize, kind: i32) -> i64 {
		let mut r = Random::new(seed);
		let mut m: HashMap<i32, i32> = if cap == 0 { HashMap::new() } else { HashMap::with_capacity(cap) };
		let mut acc: i64 = 0;
		let fold = |acc: i64, x: i64| acc.wrapping_mul(31).wrapping_add(x);
		for step in 0..3000 {
			let op = r.next_int_bound(20);
			let k = order_key(&mut r, kind);
			if op < 10 {
				acc = fold(acc, m.insert(k, step).map_or(-1, i64::from));
			} else if op < 14 {
				acc = fold(acc, m.remove(&k).map_or(-1, i64::from));
			} else if op < 17 {
				acc = fold(acc, i64::from(*m.compute_if_absent(k, |_| step)));
			} else if op == 17 {
				acc = fold(acc, m.get(&k).map_or(-1, |v| i64::from(*v)));
			} else if op == 18 {
				if step % 7 == 0 {
					m.retain(|k, _| k % 5 != 0);
				}
			} else if step % 11 == 0 && r.next_int_bound(8) == 0 {
				m.clear();
			}
			if step % 25 == 0 {
				for (k, v) in m.iter() {
					acc = fold(acc, i64::from(k * 7 + v));
				}
				acc = fold(acc, m.len() as i64);
			}
		}
		acc
	}

	/// Mirrors `MapOrder.setRun` (JDK 25) on `HashSet<String>`.
	fn set_order_run(seed: i64) -> i64 {
		let mut r = Random::new(seed);
		let mut s: HashSet<crate::java::JStr> = HashSet::new();
		let mut acc: i64 = 0;
		let fold = |acc: i64, x: i64| acc.wrapping_mul(31).wrapping_add(x);
		for step in 0..3000 {
			let op = r.next_int_bound(10);
			let k = crate::java::JStr::from(format!("k{}", r.next_int_bound(500)).as_str());
			if op < 6 {
				acc = fold(acc, i64::from(s.add(k)));
			} else if op < 8 {
				acc = fold(acc, i64::from(s.remove(&k)));
			} else if op == 8 {
				acc = fold(acc, i64::from(s.contains(&k)));
			} else if step % 13 == 0 {
				s.retain(|x| x.to_string().len() != 3);
			}
			if step % 25 == 0 {
				for e in s.iter() {
					acc = fold(acc, i64::from(e.java_hash()));
				}
				acc = fold(acc, s.len() as i64);
			}
		}
		acc
	}

	#[test]
	fn arena_map_matches_jdk_orders() {
		// JDK 25 checksums of the same operation sequences (MapOrder.java).
		assert_eq!(map_order_run(1, 0, 1), 1533913037554372655);
		assert_eq!(map_order_run(7, 4, 1), 7023890830795247804);
		assert_eq!(map_order_run(2, 64, 2), -8447296390451160008);
		assert_eq!(map_order_run(3, 0, 2), 370310239118384522);
		assert_eq!(map_order_run(4, 0, 3), 5019256219275036690);
		assert_eq!(map_order_run(5, 2, 3), -4365037386549837421);
		assert_eq!(set_order_run(6), 2622434053671427239);
		assert_eq!(set_order_run(8), -1019588623493806350);
	}

	#[test]
	fn hash_set_copy_constructor_order() {
		// JDK 25: new HashSet<>(List.of(100, 3, 17, 33, 1)) -> [17, 33, 1, 3, 100]
		let s = HashSet::from_collection(vec![100, 3, 17, 33, 1]);
		assert_eq!(s.iter().copied().collect::<Vec<i32>>(), vec![17, 33, 1, 3, 100]);
		// JDK 25: new HashSet<>(0, 13, ..., 377): capacity 64 (ceil(30 / 0.75) = 40 -> 64)
		let s = HashSet::from_collection((0..30).map(|i| i * 13).collect::<Vec<i32>>());
		assert_eq!(
			s.iter().copied().collect::<Vec<i32>>(),
			vec![
				0, 65, 130, 195, 260, 325, 13, 78, 143, 208, 273, 338, 26, 91, 156, 221, 286, 351, 39, 104, 169, 234, 299, 364,
				52, 117, 182, 247, 312, 377
			]
		);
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
			// Not Java: the new thread shares strings and objects with this one.
			crate::jarc::leave_single_threaded();
			let me = self.clone();
			let target = lock(&self.0.target).take();
			let spawned = std::thread::Builder::new().name(self.get_name().to_string()).stack_size(super::JAVA_THREAD_STACK).spawn(move || {
				crate::java::stack::enter_thread();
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
								// `System.err` is a `PrintStream`: a failed write (stderr closed) is
								// ignored. `eprintln!` panics instead, which the `catch_unwind` around
								// this turns into an abort of the whole process.
								{
									use std::io::Write as _;
									let _ = writeln!(std::io::stderr(), "{text}");
								}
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

#[cfg(test)]
#[path = "bitset_ref.rs"]
mod bitset_ref;

/// PORTING.md §32 D6: `BitSet` with inline one-word storage against the former boxed-words
/// implementation (`bitset_ref`, kept verbatim): random operation sequences on sets that cross
/// the one-word boundary give the same observable state (words, `wordsInUse`, `size()`, hash,
/// `toString`, exceptions) after every step.
#[cfg(test)]
mod d6_bitset_tests {
	use super::bitset_ref::BitSet as Old;
	use super::BitSet;
	use crate::java::exceptions::java_try;
	use crate::java::hash::JavaHash;

	fn caught<T>(f: impl FnOnce() -> T) -> Result<T, String> {
		let mut out = None;
		java_try(|| {
			out = Some(f());
			Ok(())
		})
		.map_err(|e| format!("{}: {}", e.class.name, e.get_message().map(|m| m.to_string()).unwrap_or_default()))?;
		Ok(out.unwrap())
	}

	fn same(n: &BitSet, o: &Old, ctx: &str) {
		assert_eq!(n.to_long_array(), o.to_long_array(), "{ctx}");
		assert_eq!(n.size(), o.size(), "{ctx}");
		assert_eq!(n.length(), o.length(), "{ctx}");
		assert_eq!(n.cardinality(), o.cardinality(), "{ctx}");
		assert_eq!(n.is_empty(), o.is_empty(), "{ctx}");
		assert_eq!(n.is_empty_kind(), o.is_empty_kind(), "{ctx}");
		assert_eq!(n.java_hash(), o.java_hash(), "{ctx}");
		assert_eq!(n.to_string(), o.to_string(), "{ctx}");
		assert_eq!(format!("{n:?}"), format!("{o:?}"), "{ctx}");
	}

	#[test]
	fn d6_bitset_layout() {
		assert_eq!(std::mem::size_of::<BitSet>(), 16);
		assert_eq!(std::mem::size_of::<Option<BitSet>>(), 16);
	}

	#[test]
	fn d6_bitset_matches_boxed_reference() {
		let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
		let mut rnd = |m: u64| {
			x ^= x << 13;
			x ^= x >> 7;
			x ^= x << 17;
			x % m
		};
		for round in 0..3000 {
			let kind = rnd(5);
			let cap = rnd(200) as i32;
			let (mut n, mut o) = match kind {
				0 => (BitSet::new(), Old::new()),
				1 => (BitSet::with_capacity(cap), Old::with_capacity(cap)),
				2 => (BitSet::new_empty_kind(), Old::new_empty_kind()),
				3 => {
					let longs: Vec<i64> = (0..rnd(4)).map(|_| if rnd(3) == 0 { 0 } else { rnd(u64::MAX) as i64 }).collect();
					(BitSet::value_of(&longs), Old::value_of(&longs))
				}
				_ => (BitSet::with_capacity(rnd(70) as i32), Old::with_capacity(rnd(70) as i32)),
			};
			if kind == 4 {
				// different capacities: rebuild both from the same capacity
				let c = rnd(130) as i32;
				n = BitSet::with_capacity(c);
				o = Old::with_capacity(c);
			}
			same(&n, &o, &format!("round {round} init"));
			for step in 0..40 {
				let lim = if rnd(4) == 0 { 300 } else { 70 };
				let a = rnd(lim) as i32 - if rnd(20) == 0 { 5 } else { 0 };
				let b = a + rnd(80) as i32 - if rnd(10) == 0 { 90 } else { 0 };
				let op = rnd(22);
				let ctx = format!("round {round} step {step} op {op} a {a} b {b}");
				macro_rules! both {
					($e:expr) => {{
						let rn = caught(|| {
							let s = &mut n;
							$e(s)
						});
						let ro = caught(|| {
							let s = &mut o;
							$e(s)
						});
						assert_eq!(rn, ro, "{ctx}");
					}};
				}
				match op {
					0 | 1 | 2 => both!(|s: &mut _| { set_int(s, a) }),
					3 => both!(|s: &mut _| { set_int_boolean(s, a, rnd_bool(a)) }),
					4 | 5 => both!(|s: &mut _| { set_int_int(s, a, b) }),
					6 => both!(|s: &mut _| { clear_int(s, a) }),
					7 => both!(|s: &mut _| { clear_int_int(s, a, b) }),
					8 => both!(|s: &mut _| { flip_int(s, a) }),
					9 => both!(|s: &mut _| { flip_int_int(s, a, b) }),
					10 => both!(|s: &mut _| { get_int(s, a) }),
					11 => {
						let rn = caught(|| n.get_int_int(a, b));
						let ro = caught(|| o.get_int_int(a, b));
						match (rn, ro) {
							(Ok(sn), Ok(so)) => same(&sn, &so, &ctx),
							(Err(en), Err(eo)) => assert_eq!(en, eo, "{ctx}"),
							_ => panic!("{ctx}: one threw"),
						}
					}
					12 => both!(|s: &mut _| { next_set_bit(s, a) }),
					13 => both!(|s: &mut _| { next_clear_bit(s, a) }),
					14 => both!(|s: &mut _| { previous_set_bit(s, a) }),
					15 => {
						let (cn, co) = (n.clone(), o.clone());
						same(&cn, &co, &ctx);
						assert_eq!(cn == n, co == o, "{ctx}");
					}
					16..=20 => {
						let longs: Vec<i64> = (0..rnd(4)).map(|_| rnd(u64::MAX) as i64 & if rnd(2) == 0 { 0xff } else { -1 }).collect();
						let (on, oo) = (BitSet::value_of(&longs), Old::value_of(&longs));
						assert_eq!(n.intersects(&on), o.intersects(&oo), "{ctx}");
						let rn = caught(|| match op {
							16 => n.and(&on),
							17 => n.or(&on),
							18 => n.xor(&on),
							19 => n.and_not(&on),
							_ => n.clear(),
						});
						let ro = caught(|| match op {
							16 => o.and(&oo),
							17 => o.or(&oo),
							18 => o.xor(&oo),
							19 => o.and_not(&oo),
							_ => o.clear(),
						});
						assert_eq!(rn, ro, "{ctx}");
					}
					_ => {
						assert_eq!(n.iter().collect::<Vec<_>>(), o.iter().collect::<Vec<_>>(), "{ctx}");
					}
				}
				same(&n, &o, &ctx);
			}
		}
	}

	fn rnd_bool(a: i32) -> bool {
		a % 3 != 0
	}

	// Same-named calls on both types (the closures in `both!` are generic over the receiver).
	trait Ops {
		fn set_int(&mut self, i: i32);
		fn set_int_boolean(&mut self, i: i32, v: bool);
		fn set_int_int(&mut self, a: i32, b: i32);
		fn clear_int(&mut self, i: i32);
		fn clear_int_int(&mut self, a: i32, b: i32);
		fn flip_int(&mut self, i: i32);
		fn flip_int_int(&mut self, a: i32, b: i32);
		fn get_int(&self, i: i32) -> bool;
		fn next_set_bit(&self, i: i32) -> i32;
		fn next_clear_bit(&self, i: i32) -> i32;
		fn previous_set_bit(&self, i: i32) -> i32;
	}
	macro_rules! ops_impl {
		($t:ty) => {
			impl Ops for $t {
				fn set_int(&mut self, i: i32) {
					<$t>::set_int(self, i)
				}
				fn set_int_boolean(&mut self, i: i32, v: bool) {
					<$t>::set_int_boolean(self, i, v)
				}
				fn set_int_int(&mut self, a: i32, b: i32) {
					<$t>::set_int_int(self, a, b)
				}
				fn clear_int(&mut self, i: i32) {
					<$t>::clear_int(self, i)
				}
				fn clear_int_int(&mut self, a: i32, b: i32) {
					<$t>::clear_int_int(self, a, b)
				}
				fn flip_int(&mut self, i: i32) {
					<$t>::flip_int(self, i)
				}
				fn flip_int_int(&mut self, a: i32, b: i32) {
					<$t>::flip_int_int(self, a, b)
				}
				fn get_int(&self, i: i32) -> bool {
					<$t>::get_int(self, i)
				}
				fn next_set_bit(&self, i: i32) -> i32 {
					<$t>::next_set_bit(self, i)
				}
				fn next_clear_bit(&self, i: i32) -> i32 {
					<$t>::next_clear_bit(self, i)
				}
				fn previous_set_bit(&self, i: i32) -> i32 {
					<$t>::previous_set_bit(self, i)
				}
			}
		};
	}
	ops_impl!(BitSet);
	ops_impl!(Old);
	fn set_int<T: Ops>(s: &mut T, i: i32) {
		s.set_int(i)
	}
	fn set_int_boolean<T: Ops>(s: &mut T, i: i32, v: bool) {
		s.set_int_boolean(i, v)
	}
	fn set_int_int<T: Ops>(s: &mut T, a: i32, b: i32) {
		s.set_int_int(a, b)
	}
	fn clear_int<T: Ops>(s: &mut T, i: i32) {
		s.clear_int(i)
	}
	fn clear_int_int<T: Ops>(s: &mut T, a: i32, b: i32) {
		s.clear_int_int(a, b)
	}
	fn flip_int<T: Ops>(s: &mut T, i: i32) {
		s.flip_int(i)
	}
	fn flip_int_int<T: Ops>(s: &mut T, a: i32, b: i32) {
		s.flip_int_int(a, b)
	}
	fn get_int<T: Ops>(s: &mut T, i: i32) -> bool {
		s.get_int(i)
	}
	fn next_set_bit<T: Ops>(s: &mut T, i: i32) -> i32 {
		s.next_set_bit(i)
	}
	fn next_clear_bit<T: Ops>(s: &mut T, i: i32) -> i32 {
		s.next_clear_bit(i)
	}
	fn previous_set_bit<T: Ops>(s: &mut T, i: i32) -> i32 {
		s.previous_set_bit(i)
	}
}
