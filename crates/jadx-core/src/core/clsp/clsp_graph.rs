// Ported from jadx-core/src/main/java/jadx/core/clsp/ClspGraph.java

use std::cell::RefCell;
use std::sync::Arc;

use crate::core::clsp::cls_set::{self, ClsSet};
use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_class_source::ClspClassSource;
use crate::core::clsp::simple_method_details::SimpleMethodDetails;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_method_details::MethodDetails;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::{AttrRef, ClassId, ClspClassId, ClspMethodId, MethodInfoId};
use crate::java::util::{FxHashMap, HashMap, HashSet};
use crate::java::{JResult, JStr};
use crate::jthrow;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(ClspGraph.class); -> tracing

/// Classes hierarchy graph with methods additional info
///
/// Value type (TYPES.tsv). Java's `root` field is `/*&RootNode param*/` (OWNERSHIP.tsv): methods
/// that read root data take `root`.
///
/// Java's `superTypesCache` (per-class ancestor sets) and `implementsCache` (per-name sorted
/// descendant lists) are the transitive closure of the parent relation, materialized for every
/// class. This port stores the relation itself once, as a graph built by `init_cache` over the final
/// `name_map` (`hierarchy`), and answers each query by walking it; see PORTING.md section 21.
pub struct ClspGraph {
	name_map: Option<HashMap<JStr, ClspClassId>>,
	hierarchy: Hierarchy,
	/// Not Java: the class set of the classpath file, which `ClspClass::load_methods` reads from.
	cls_set: Option<Arc<ClsSet>>,

	/// JAVA: `private final Set<String> missingClasses = new HashSet<>();`
	/// `RefCell`: Java mutates it from query methods (`getClspClass`, `getCommonAncestor`) that
	/// run while the graph lives inside `RootNode.clsp` and also read `root.arenas`; callers hold
	/// `root.get_clsp()` (shared) and pass `root` (shared) at the same time.
	/// Needs an overrides.tsv row (OWNERSHIP.tsv says plain `java_util::HashSet<JStr>`); mutation
	/// sites ClspGraph.java:146 (getCommonAncestor) and :235 (getClspClass).
	missing_classes: RefCell<HashSet<JStr>>,
}

/// Parent edge tag: `MISSING | id` is the unresolved parent name with missing-name id `id`
/// (Java: `getClspClass(parentType) == null`); an untagged edge is a node number.
const MISSING: u32 = 1 << 31;

/// The result of one `ClspGraph::lookup_cls`: the class's hierarchy node, `None` when the name
/// is not in `nameMap` (`isClsKnown` is false).
#[derive(Clone, Copy)]
pub struct ClsLookup(Option<u32>);

impl ClsLookup {
	/// No lookup made (the type is not an object type).
	pub const NONE: ClsLookup = ClsLookup(None);

	/// `nameMap.containsKey(clsName)`.
	pub fn is_known(self) -> bool {
		self.0.is_some()
	}
}
/// `cls_node` value of a class that is not in `name_map` (a classpath class shadowed by an app
/// class of the same name: `nameMap.put` replaced it).
const NO_NODE: u32 = u32::MAX;

/// The class hierarchy over `name_map`, in structure-of-arrays form indexed by node number.
/// Nodes are numbered in `String.compareTo` order of the class names (the order Java sorts the
/// class list in `fillImplementsCache`), so a descendant set iterated in ascending node order is
/// Java's `implementsCache` list.
#[derive(Default)]
struct Hierarchy {
	/// node -> class
	node_cls: Vec<ClspClassId>,
	/// `ClspClassId` index -> node, or `NO_NODE`
	cls_node: Vec<u32>,
	/// Parent edges of node `n`: `parent_edge[parent_start[n]..parent_start[n + 1]]`, parallel to
	/// `ClspClass.parents` (so an unresolved edge's name is `parents[i].get_object()`).
	parent_start: Vec<u32>,
	parent_edge: Vec<u32>,
	/// Inverse of the resolved parent edges: child nodes of node `n`.
	child_start: Vec<u32>,
	child_edge: Vec<u32>,
	/// Unresolved parent name -> missing-name id. Lookup only (never iterated). Java's
	/// `implementsCache` has these names as keys too.
	missing_ids: FxHashMap<JStr, u32>,
	/// Child nodes naming missing-name id `m` as a direct parent.
	missing_child_start: Vec<u32>,
	missing_child_edge: Vec<u32>,
	/// log2 of the table length Java's reused `tmpSet` had when `fillSuperTypesCache` reached the
	/// class (`HashMap.clear()` keeps the table, so it is the largest table any earlier class in
	/// `nameMap` iteration order needed). The copied ancestor set's bucket chains are filled in
	/// `tmpSet` iteration order, so `getSuperTypes` iteration order depends on it. Not a result
	/// cache: one byte of Java collection state per class, needed to reproduce that order.
	tmp_table_log2: Vec<u8>,
}

impl Hierarchy {
	#[inline]
	fn parents_of(&self, node: u32) -> &[u32] {
		let n = node as usize;
		&self.parent_edge[self.parent_start[n] as usize..self.parent_start[n + 1] as usize]
	}

	#[inline]
	fn children_of(&self, node: u32) -> &[u32] {
		let n = node as usize;
		&self.child_edge[self.child_start[n] as usize..self.child_start[n + 1] as usize]
	}

	#[inline]
	fn missing_children_of(&self, id: u32) -> &[u32] {
		let m = id as usize;
		&self.missing_child_edge[self.missing_child_start[m] as usize..self.missing_child_start[m + 1] as usize]
	}

	/// Java `addSuperTypes` over edges: inserts every edge reachable from `node` into `result`,
	/// recursing into a resolved parent only when it is new.
	fn collect_super(&self, node: u32, result: &mut EdgeSet) {
		for &e in self.parents_of(node) {
			if result.insert(e) && e & MISSING == 0 {
				self.collect_super(e, result);
			}
		}
	}

	/// `target` (an edge value) is in `getSuperTypes(node)`: depth-first over resolved parents,
	/// stopping at the first edge equal to `target`.
	fn reaches(&self, node: u32, target: u32, visited: &mut EdgeSet) -> bool {
		for &e in self.parents_of(node) {
			if e == target {
				return true;
			}
			if e & MISSING == 0 && visited.insert(e) && self.reaches(e, target, visited) {
				return true;
			}
		}
		false
	}

	/// Nodes whose ancestor set contains `start` (a node or a `MISSING | id` edge), as a bitset
	/// over node numbers: the classes Java's `fillImplementsCache` lists under that name.
	fn descendants(&self, start: u32) -> Vec<u64> {
		let mut reached: Vec<u64> = vec![0; self.node_cls.len().div_ceil(64)];
		let mut stack: Vec<u32> = Vec::new();
		let mut mark = |n: u32, stack: &mut Vec<u32>| {
			let (w, b) = ((n >> 6) as usize, 1u64 << (n & 63));
			if reached[w] & b == 0 {
				reached[w] |= b;
				stack.push(n);
			}
		};
		if start & MISSING == 0 {
			// `start` itself is not marked: it is its own descendant only through a cycle.
			for &c in self.children_of(start) {
				mark(c, &mut stack);
			}
		} else {
			for &c in self.missing_children_of(start & !MISSING) {
				mark(c, &mut stack);
			}
		}
		while let Some(n) = stack.pop() {
			for &c in self.children_of(n) {
				mark(c, &mut stack);
			}
		}
		reached
	}
}

/// A class of the hierarchy (its node number, in class name order).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClspNode(u32);

/// `getImplementations(clsName)` as a set of hierarchy nodes. Owned (no borrow of the graph), so a
/// caller holding `&mut Ctx` can walk it and look each node up through `root.get_clsp()`.
pub struct Implementations {
	bits: Vec<u64>,
}

impl Implementations {
	/// The nodes in Java's list order (class name order).
	pub fn nodes(&self) -> impl Iterator<Item = ClspNode> + '_ {
		iter_bits(&self.bits).map(ClspNode)
	}

	/// PORTING.md 31 b) C2(a): the nodes of this set that are also in `mask` (a bitset over node
	/// numbers), in the same ascending (class name) order as `nodes()`.
	pub fn nodes_masked<'a>(&'a self, mask: &'a [u64]) -> impl Iterator<Item = ClspNode> + 'a {
		self.bits.iter().zip(mask.iter()).enumerate().flat_map(|(w, (&a, &m))| {
			let mut word = a & m;
			std::iter::from_fn(move || {
				if word == 0 {
					return None;
				}
				let b = word.trailing_zeros();
				word &= word - 1;
				Some(ClspNode(((w as u32) << 6) | b))
			})
		})
	}
}

impl ClspNode {
	/// The node number (class name order).
	pub fn index(self) -> u32 {
		self.0
	}
}

/// Set bits of `bits`, ascending.
fn iter_bits(bits: &[u64]) -> impl Iterator<Item = u32> + '_ {
	bits.iter().enumerate().flat_map(|(w, &word)| {
		let mut word = word;
		std::iter::from_fn(move || {
			if word == 0 {
				return None;
			}
			let b = word.trailing_zeros();
			word &= word - 1;
			Some(((w as u32) << 6) | b)
		})
	})
}

/// Set of edge values for one walk up the hierarchy. Ancestor sets are small (at most 35 names on
/// the test APKs), so a linear scan over an inline array beats hashing or a bitset over all nodes;
/// it spills to the heap past `EDGE_SET_INLINE` entries.
const EDGE_SET_INLINE: usize = 48;

struct EdgeSet {
	inline: [u32; EDGE_SET_INLINE],
	len: usize,
	spill: Vec<u32>,
}

impl EdgeSet {
	fn new() -> EdgeSet {
		EdgeSet { inline: [0; EDGE_SET_INLINE], len: 0, spill: Vec::new() }
	}

	#[inline]
	fn contains(&self, e: u32) -> bool {
		self.inline[..self.len.min(EDGE_SET_INLINE)].contains(&e) || self.spill.contains(&e)
	}

	#[inline]
	fn insert(&mut self, e: u32) -> bool {
		if self.contains(e) {
			return false;
		}
		if self.len < EDGE_SET_INLINE {
			self.inline[self.len] = e;
		} else {
			self.spill.push(e);
		}
		self.len += 1;
		true
	}
}

impl ClspGraph {
	pub fn new() -> ClspGraph {
		// JAVA: this.root = rootNode; (root is a parameter of each method that needs it)
		ClspGraph {
			name_map: None,
			hierarchy: Hierarchy::default(),
			cls_set: None,
			missing_classes: RefCell::new(HashSet::new()),
		}
	}

	fn name_map(&self) -> &HashMap<JStr, ClspClassId> {
		self.name_map.as_ref().expect("NPE: ClspGraph.nameMap")
	}

	pub fn load_cls_set_file(&mut self, root: &mut RootNode) -> JResult<()> {
		let mut set: ClsSet = ClsSet::new(root);
		set.load_from_clst_file(root)?;
		self.add_classpath(root, &set);
		self.cls_set = Some(Arc::new(set));
		Ok(())
	}

	pub fn get_cls_set(&self) -> Option<Arc<ClsSet>> {
		self.cls_set.clone()
	}

	pub fn add_classpath(&mut self, root: &RootNode, set: &ClsSet) {
		if self.name_map.is_none() {
			let mut name_map: HashMap<JStr, ClspClassId> = HashMap::with_capacity(set.get_classes_count() as usize);
			set.add_to_map(root, &mut name_map);
			self.name_map = Some(name_map);
		} else {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Classpath already loaded");
		}
	}

	pub fn add_app(&mut self, root: &mut RootNode, classes: &[ClassId]) {
		if self.name_map.is_none() {
			self.name_map = Some(HashMap::with_capacity(classes.len()));
		}
		for &cls in classes {
			self.add_class(root, cls);
		}
	}

	/// JAVA: `initCache()` fills `superTypesCache` and `implementsCache`. Here: builds `hierarchy`
	/// in one pass over the final `name_map` (after `addClasspath` and `addApp`, so an app class
	/// that shadows a classpath class and a parent declared later both resolve to the final entry).
	pub fn init_cache(&mut self, root: &RootNode) {
		let name_map = self.name_map.as_ref().expect("NPE: ClspGraph.nameMap");
		let missing_classes = self.missing_classes.get_mut();
		let h = &mut self.hierarchy;
		let n = name_map.len();

		// JAVA (fillImplementsCache): new ArrayList<>(nameMap.keySet()); Collections.sort(classes);
		let mut sorted: Vec<(&JStr, ClspClassId)> = name_map.iter().map(|(k, &v)| (k, v)).collect();
		sorted.sort_by(|a, b| a.0.java_cmp(b.0));
		h.node_cls = sorted.iter().map(|e| e.1).collect();
		drop(sorted);
		h.cls_node = vec![NO_NODE; root.arenas.clsp_classes.len()];
		for (node, &cls) in h.node_cls.iter().enumerate() {
			h.cls_node[cls.0 as usize] = node as u32;
		}

		// Parent edges, parallel to ClspClass.parents.
		h.parent_start = Vec::with_capacity(n + 1);
		h.parent_start.push(0);
		h.parent_edge = Vec::with_capacity(n * 2);
		let mut child_count: Vec<u32> = vec![0; n];
		let mut missing_child_count: Vec<u32> = Vec::new();
		for &cls in &h.node_cls {
			// JAVA: if (parentType == null) continue; unreachable. Parents come either from
			// ClsSet.makeParentsArray (ClsSet.java:152; superClass plus the interfaces list, never a
			// null element) or from a .jcst file written by ClsSet.writeArgTypesArray over those same
			// arrays, so ClsSet.writeArgType never writes -1 inside a parents array and
			// ClsSet.readArgType (ClsSet.java:410) never yields a null element there. Hence
			// OWNERSHIP.tsv ClspClass.parents is Box<[ArgType]>.
			for parent_type in ClspClass::get_parents(root, cls).expect("NPE: ClspClass.parents") {
				let name: &JStr = parent_type.get_object_ref();
				let edge = match name_map.get(name) {
					Some(&parent_cls) => {
						let p = h.cls_node[parent_cls.0 as usize];
						child_count[p as usize] += 1;
						p
					}
					None => {
						// parent type is unknown. JAVA: getClspClass(parentType) records it in
						// missingClasses (fillSuperTypesCache visits every parent of every class).
						let next = h.missing_ids.len() as u32;
						let id = *h.missing_ids.entry(name.clone()).or_insert(next);
						if id == next {
							missing_child_count.push(0);
							missing_classes.add(name.clone());
						}
						missing_child_count[id as usize] += 1;
						MISSING | id
					}
				};
				h.parent_edge.push(edge);
			}
			h.parent_start.push(h.parent_edge.len() as u32);
		}

		// Inverse edges (counting sort; the children of a node in ascending node order).
		fn starts(counts: &[u32]) -> Vec<u32> {
			let mut start = Vec::with_capacity(counts.len() + 1);
			let mut sum = 0u32;
			start.push(0);
			for &c in counts {
				sum += c;
				start.push(sum);
			}
			start
		}
		h.child_start = starts(&child_count);
		h.missing_child_start = starts(&missing_child_count);
		h.child_edge = vec![0; h.child_start[n] as usize];
		h.missing_child_edge = vec![0; h.missing_child_start[missing_child_count.len()] as usize];
		let mut child_fill: Vec<u32> = h.child_start[..n].to_vec();
		let mut missing_fill: Vec<u32> = h.missing_child_start[..missing_child_count.len()].to_vec();
		for node in 0..n {
			for i in h.parent_start[node] as usize..h.parent_start[node + 1] as usize {
				let e = h.parent_edge[i];
				if e & MISSING == 0 {
					let f = &mut child_fill[e as usize];
					h.child_edge[*f as usize] = node as u32;
					*f += 1;
				} else {
					let f = &mut missing_fill[(e & !MISSING) as usize];
					h.missing_child_edge[*f as usize] = node as u32;
					*f += 1;
				}
			}
		}

		// JAVA (fillSuperTypesCache): one `tmpSet` reused, `tmpSet.clear()` per class in nameMap
		// iteration order. Run that loop on a real `HashSet` (same names, same insertion order) and
		// record its table length when each class is reached: `clear()` keeps the table, and the
		// set models every resize (load factor and the treeifyBin resize of a table under 64).
		let mut tmp_table_log2: Vec<u8> = vec![0; n];
		let mut tmp_set: HashSet<JStr> = HashSet::new();
		let name_map = self.name_map();
		for (_key, &cls) in name_map.iter() {
			let node = self.hierarchy.cls_node[cls.0 as usize];
			// a table not yet allocated is allocated with the default 16 by the first add
			let table = tmp_set.table_len().max(16);
			tmp_table_log2[node as usize] = table.trailing_zeros() as u8;
			tmp_set.clear();
			self.add_super_types(root, node, &mut tmp_set);
		}
		self.hierarchy.tmp_table_log2 = tmp_table_log2;
	}

	fn node_of(&self, cls_name: &JStr) -> Option<u32> {
		self.name_map().get(cls_name).map(|&cls| self.hierarchy.cls_node[cls.0 as usize])
	}

	/// The edge value of name `cls_name` in an ancestor set: its node, or its missing-name id.
	fn edge_of(&self, cls_name: &JStr) -> Option<u32> {
		match self.node_of(cls_name) {
			Some(node) => Some(node),
			None => self.hierarchy.missing_ids.get(cls_name).map(|&id| MISSING | id),
		}
	}

	/// `nameMap.get(clsName)` as its hierarchy node, with `clsName.hashCode()` supplied by the
	/// caller: the one name lookup `TypeCompare.compareObjectsNoPreCheck` needs per type for its
	/// `isInstanceOf` / `isClsKnown` tail (see `is_implements_looked_up`).
	pub fn lookup_cls(&self, cls_name: &JStr, cls_name_hash: i32) -> ClsLookup {
		ClsLookup(self.name_map().get_with_java_hash(cls_name_hash, cls_name).map(|&cls| self.hierarchy.cls_node[cls.0 as usize]))
	}

	/// `isImplements(clsName, implClsName)` from the two names' `lookup_cls` results (the same
	/// `node_of` / `edge_of` values `is_implements` computes from the names).
	pub fn is_implements_looked_up(&self, cls: ClsLookup, impl_cls: ClsLookup, impl_cls_name: &JStr) -> bool {
		let Some(node) = cls.0 else {
			return false; // JAVA: Collections.emptySet()
		};
		let target = match impl_cls.0 {
			Some(n) => n,
			None => match self.hierarchy.missing_ids.get(impl_cls_name) {
				Some(&id) => MISSING | id,
				None => return false, // neither a class nor an unresolved parent name
			},
		};
		self.hierarchy.reaches(node, target, &mut EdgeSet::new())
	}

	pub fn is_cls_known(&self, full_name: &JStr) -> bool {
		self.name_map().contains_key(full_name)
	}

	pub fn get_cls_details(&self, type_: &ArgType) -> Option<ClspClassId> {
		self.name_map().get(&type_.get_object()).copied()
	}

	/// JAVA: `root.getClsp().getMethodDetails(methodInfo)`. Takes the whole `root`, because the
	/// methods of a classpath class may have to be loaded.
	pub fn get_method_details(root: &mut RootNode, method_info: MethodInfoId) -> Option<MethodDetails> {
		let decl_class = MethodInfo::get_decl_class(root, method_info);
		let cls = match root.get_clsp().name_map().get(&ClassInfo::get_raw_name(root, decl_class)).copied() {
			Some(cls) => cls,
			None => return None,
		};
		let clsp_method = ClspGraph::get_method_from_class(root, cls, method_info);
		if let Some(clsp_method) = clsp_method {
			return Some(MethodDetails::Clsp(clsp_method));
		}
		// deep search
		let parents: Vec<ArgType> =
			ClspClass::get_parents(root, cls).expect("NPE: ClspClass.parents").to_vec();
		for parent in &parents {
			let clsp_parent = root.get_clsp().get_clsp_class(parent);
			if let Some(clsp_parent) = clsp_parent {
				let method_from_parent = ClspGraph::get_method_from_class(root, clsp_parent, method_info);
				if let Some(method_from_parent) = method_from_parent {
					return Some(MethodDetails::Clsp(method_from_parent));
				}
			}
		}
		// unknown method
		Some(MethodDetails::Simple(AttrRef::new(SimpleMethodDetails::new(method_info))))
	}

	fn get_method_from_class(root: &mut RootNode, cls: ClspClassId, method_info: MethodInfoId) -> Option<ClspMethodId> {
		ClspClass::load_methods(root, cls);
		ClspClass::get_methods_map(root, cls).get(&MethodInfo::get_short_id(root, method_info)).copied()
	}

	fn add_class(&mut self, root: &mut RootNode, cls: ClassId) {
		let cls_info = ClassNode::get_class_info(root, cls);
		let cls_type: ArgType = ClassInfo::get_type(root, cls_info).clone();
		let raw_name: JStr = cls_type.get_object();
		let acc_flags = ClassNode::get_access_flags(root, cls).raw_value();
		let clsp_class: ClspClassId =
			root.arenas.clsp_classes.alloc(ClspClass::new(cls_type, -1, acc_flags, ClspClassSource::APP));
		let parents = cls_set::make_parents_array(root, cls);
		ClspClass::set_parents(root, clsp_class, Some(parents));
		self.name_map.as_mut().expect("NPE: ClspGraph.nameMap").insert(raw_name, clsp_class);
	}

	/// @return {@code clsName} instanceof {@code implClsName}
	///
	/// JAVA: `getSuperTypes(clsName).contains(implClsName)`.
	pub fn is_implements(&self, cls_name: &JStr, impl_cls_name: &JStr) -> bool {
		let Some(node) = self.node_of(cls_name) else {
			return false; // JAVA: Collections.emptySet()
		};
		let Some(target) = self.edge_of(impl_cls_name) else {
			return false; // neither a class nor an unresolved parent name: in no ancestor set
		};
		self.hierarchy.reaches(node, target, &mut EdgeSet::new())
	}

	/// JAVA: `implementsCache.get(clsName)`, or `Collections.emptyList()`: the classes (sorted by
	/// name) whose ancestor set contains `clsName`.
	pub fn get_implementations(&self, root: &RootNode, cls_name: &JStr) -> Vec<JStr> {
		self.get_implementation_nodes(cls_name)
			.nodes()
			.map(|n| ClspClass::get_name(root, self.hierarchy.node_cls[n.0 as usize]))
			.collect()
	}

	/// `getImplementations(clsName)` as an owned node set, iterated in the same (class name)
	/// order. TypeSearch.getNarrowTypes maps the list through `ArgType::object`; with this it maps
	/// one node at a time (`get_node_type`) and can stop where its candidate loop stops.
	pub fn get_implementation_nodes(&self, cls_name: &JStr) -> Implementations {
		match self.edge_of(cls_name) {
			None => Implementations { bits: Vec::new() },
			Some(start) => Implementations { bits: self.hierarchy.descendants(start) },
		}
	}

	/// PORTING.md 31 b) C2(a): the hierarchy node of class `cls_name` (`nameMap.get(clsName)`),
	/// `None` when the class is not known (`isClsKnown` false).
	pub fn cls_node_of(&self, cls_name: &JStr) -> Option<ClspNode> {
		self.node_of(cls_name).map(ClspNode)
	}

	/// PORTING.md 31 b) C2(a): `getImplementations(clsName).contains(node's class)`, without
	/// building the set: `descendants(start)` holds exactly the nodes that reach `start` over one or
	/// more parent edges, which is what `reaches` tests.
	pub fn implementations_contain(&self, cls_name: &JStr, node: ClspNode) -> bool {
		match self.edge_of(cls_name) {
			None => false,
			Some(start) => self.hierarchy.reaches(node.0, start, &mut EdgeSet::new()),
		}
	}

	/// PORTING.md 31 b) C2(a): `isImplements(node's class, b's class)` for every node, as a bitset
	/// over node numbers (`getImplementations(b)` of a known class `b`).
	pub fn descendant_bits(&self, b: ClspNode) -> Vec<u64> {
		self.hierarchy.descendants(b.0)
	}

	/// PORTING.md 31 b) C2(a): the known classes in `getSuperTypes(b)` (the resolved ancestors of
	/// `b`, i.e. the nodes `n` with `isImplements(b, n)`), in no particular order.
	pub fn ancestor_nodes(&self, b: ClspNode) -> Vec<ClspNode> {
		let mut anc = EdgeSet::new();
		self.hierarchy.collect_super(b.0, &mut anc);
		let inline = &anc.inline[..anc.len.min(EDGE_SET_INLINE)];
		inline.iter().chain(anc.spill.iter()).filter(|&&e| e & MISSING == 0).map(|&e| ClspNode(e)).collect()
	}

	/// Number of hierarchy nodes (bitset width for `descendant_bits` masks).
	pub fn node_count(&self) -> usize {
		self.hierarchy.node_cls.len()
	}

	/// The class type of `node`: `ArgType.object(cls.getName())`, which equals it by value
	/// (ClassInfo and ClsSet build class types with `ArgType.object`).
	pub fn get_node_type(&self, root: &RootNode, node: ClspNode) -> ArgType {
		ClspClass::get_cls_type(root, self.hierarchy.node_cls[node.0 as usize])
	}

	pub fn get_common_ancestor(&self, root: &RootNode, cls_name: &JStr, impl_cls_name: &JStr) -> Option<JStr> {
		if *cls_name == *impl_cls_name {
			return Some(cls_name.clone());
		}
		let cls = match self.name_map().get(impl_cls_name).copied() {
			Some(cls) => cls,
			None => {
				self.missing_classes.borrow_mut().add(cls_name.clone());
				return None;
			}
		};
		if self.is_implements(cls_name, impl_cls_name) {
			return Some(impl_cls_name.clone());
		}
		// JAVA: Set<String> anc = getSuperTypes(clsName);
		let mut anc = EdgeSet::new();
		if let Some(node) = self.node_of(cls_name) {
			self.hierarchy.collect_super(node, &mut anc);
		}
		self.search_common_parent(root, &anc, cls)
	}

	/// `anc.contains(p.getObject())` is `anc.contains(edge)`: a resolved name is in the ancestor
	/// set iff its node was reached, an unresolved one iff that name was met.
	fn search_common_parent(&self, root: &RootNode, anc: &EdgeSet, cls: ClspClassId) -> Option<JStr> {
		let parents = ClspClass::get_parents(root, cls).expect("NPE: ClspClass.parents");
		let edges = self.hierarchy.parents_of(self.hierarchy.cls_node[cls.0 as usize]);
		for (p, &e) in parents.iter().zip(edges) {
			if anc.contains(e) {
				return Some(p.get_object());
			}
			// JAVA: ClspClass nCls = getClspClass(p); an unresolved p is already in missingClasses
			// (init_cache).
			if e & MISSING == 0 {
				let r = self.search_common_parent(root, anc, self.hierarchy.node_cls[e as usize]);
				if r.is_some() {
					return r;
				}
			}
		}
		None
	}

	/// JAVA: `superTypesCache.get(clsName)`, or `Collections.emptySet()`. Built per call exactly as
	/// `fillSuperTypesCache` built it (same `tmpSet` table length, same insertion order, same
	/// 0 / 1 / copy-constructor result), so the iteration order is Java's.
	pub fn get_super_types(&self, root: &RootNode, cls_name: &JStr) -> HashSet<JStr> {
		let Some(node) = self.node_of(cls_name) else {
			return HashSet::new();
		};
		let mut tmp_set: HashSet<JStr> = HashSet::with_capacity(1usize << self.hierarchy.tmp_table_log2[node as usize]);
		self.add_super_types(root, node, &mut tmp_set);
		match tmp_set.len() {
			// JAVA: Collections.emptySet(); Collections.singleton(supCls) / OBJECT_SINGLE_SET. A
			// single element iterates alone whatever the table.
			0 | 1 => tmp_set,
			size => {
				// JAVA: new HashSet<>(tmpSet) -> JDK 19+ (reference JDK 25):
				// HashMap.newHashMap(Math.max(c.size(), 12)), i.e. capacity
				// (int) Math.ceil(max(size, 12) / 0.75), filled in tmpSet iteration order.
				let cap = ((std::cmp::max(size, 12) as f64) / 0.75f64).ceil() as usize;
				let mut copy: HashSet<JStr> = HashSet::with_capacity(cap);
				for s in tmp_set.iter() {
					copy.add(s.clone());
				}
				copy
			}
		}
	}

	fn add_super_types(&self, root: &RootNode, node: u32, result: &mut HashSet<JStr>) {
		let parents =
			ClspClass::get_parents(root, self.hierarchy.node_cls[node as usize]).expect("NPE: ClspClass.parents");
		for (parent_type, &e) in parents.iter().zip(self.hierarchy.parents_of(node)) {
			if e & MISSING == 0 {
				// JAVA: result.add(parentCls.getName()); the parent class's name_map key is
				// parentType.getObject().
				let is_new = result.add(parent_type.get_object());
				if is_new {
					self.add_super_types(root, e, result);
				}
			} else {
				// parent type is unknown
				result.add(parent_type.get_object());
			}
		}
	}

	fn get_clsp_class(&self, cls_type: &ArgType) -> Option<ClspClassId> {
		let clsp_class = self.name_map().get(&cls_type.get_object()).copied();
		if clsp_class.is_none() {
			self.missing_classes.borrow_mut().add(cls_type.get_object());
		}
		clsp_class
	}

	pub fn print_missing_classes(&self) {
		let missing_classes = self.missing_classes.borrow();
		let count = missing_classes.len() as i32;
		if count == 0 {
			return;
		}
		tracing::warn!("Found {} references to unknown classes", count);
		if tracing::enabled!(tracing::Level::DEBUG) {
			let mut cls_names: Vec<JStr> = missing_classes.iter().cloned().collect();
			cls_names.sort_by(|a, b| a.java_cmp(b));
			for cls in &cls_names {
				tracing::debug!("  {}", cls);
			}
		}
	}
}

#[cfg(test)]
#[allow(deprecated)] // RootNode::new_jadx_args, as in the class_node tests
mod tests {
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::instructions::args::arg_type;

	fn s(v: &str) -> JStr {
		JStr::from(v)
	}

	/// `addClass`-like: a new ClspClass put into `name_map` (replacing an entry of the same name).
	fn add(root: &mut RootNode, g: &mut ClspGraph, name: &str, parents: &[&str]) -> ClspClassId {
		let cls = root.arenas.clsp_classes.alloc(ClspClass::new(arg_type::object(&s(name)), -1, 0, ClspClassSource::APP));
		let ps: Box<[ArgType]> = parents.iter().map(|p| arg_type::object(&s(p))).collect();
		ClspClass::set_parents(root, cls, Some(ps));
		g.name_map.get_or_insert_with(HashMap::new).insert(s(name), cls);
		cls
	}

	fn java_add_super_types(root: &RootNode, g: &ClspGraph, cls: ClspClassId, result: &mut HashSet<JStr>) {
		for parent_type in ClspClass::get_parents(root, cls).unwrap() {
			match g.name_map().get(parent_type.get_object_ref()).copied() {
				Some(parent_cls) => {
					if result.add(ClspClass::get_name(root, parent_cls)) {
						java_add_super_types(root, g, parent_cls, result);
					}
				}
				None => {
					result.add(parent_type.get_object());
				}
			}
		}
	}

	/// Java `fillSuperTypesCache` + `fillImplementsCache`, verbatim (one reused `tmpSet`): the
	/// reference for iteration-order checks.
	fn java_caches(root: &RootNode, g: &ClspGraph) -> (HashMap<JStr, HashSet<JStr>>, HashMap<JStr, Vec<JStr>>) {
		let name_map = g.name_map();
		let mut super_types: HashMap<JStr, HashSet<JStr>> = HashMap::with_capacity(name_map.len());
		let mut tmp_set: HashSet<JStr> = HashSet::new();
		for (_k, &cls) in name_map.iter() {
			tmp_set.clear();
			java_add_super_types(root, g, cls, &mut tmp_set);
			let result = match tmp_set.len() {
				0 => HashSet::new(),
				1 => {
					let mut one = HashSet::new();
					one.add(tmp_set.iter().next().unwrap().clone());
					one
				}
				n => {
					let mut copy = HashSet::with_capacity(((std::cmp::max(n, 12) as f64) / 0.75).ceil() as usize);
					for e in tmp_set.iter() {
						copy.add(e.clone());
					}
					copy
				}
			};
			super_types.insert(ClspClass::get_name(root, cls), result);
		}
		let mut implementations: HashMap<JStr, Vec<JStr>> = HashMap::new();
		let mut classes: Vec<JStr> = name_map.keys().cloned().collect();
		classes.sort_by(|a, b| a.java_cmp(b));
		for cls in &classes {
			for st in super_types.get(cls).unwrap().iter() {
				implementations.compute_if_absent(st.clone(), |_v| Vec::new()).push(cls.clone());
			}
		}
		(super_types, implementations)
	}

	fn super_list(root: &RootNode, g: &ClspGraph, name: &str) -> Vec<JStr> {
		g.get_super_types(root, &s(name)).iter().cloned().collect()
	}

	/// Every query against the verbatim Java caches, including iteration order.
	fn check_against_java(root: &RootNode, g: &ClspGraph) {
		let (super_types, implementations) = java_caches(root, g);
		let names: Vec<JStr> = g.name_map().keys().cloned().collect();
		for name in &names {
			let java: Vec<JStr> = super_types.get(name).unwrap().iter().cloned().collect();
			let port: Vec<JStr> = g.get_super_types(root, name).iter().cloned().collect();
			assert_eq!(java, port, "getSuperTypes({name}) order");
			let missing = s("no.such.Cls");
			for other in names.iter().chain(implementations.keys()).chain(std::iter::once(&missing)) {
				assert_eq!(g.is_implements(name, other), java.contains(other), "isImplements({name}, {other})");
				// PORTING.md 30 K3: the looked-up form agrees with the name form, both ways round
				for (a, b) in [(name, other), (other, name)] {
					let la = g.lookup_cls(a, a.java_hash());
					let lb = g.lookup_cls(b, b.java_hash());
					assert_eq!(g.is_implements_looked_up(la, lb, b), g.is_implements(a, b), "lookedUp({a}, {b})");
					assert_eq!(la.is_known(), g.is_cls_known(a), "isClsKnown({a})");
				}
			}
		}
		for (name, list) in implementations.iter() {
			assert_eq!(*list, g.get_implementations(root, name), "getImplementations({name})");
			let types: Vec<ArgType> = g.get_implementation_nodes(name).nodes().map(|n| g.get_node_type(root, n)).collect();
			let java_types: Vec<ArgType> = list.iter().map(|n| arg_type::object(n)).collect();
			assert_eq!(types, java_types, "getImplementations({name}).map(ArgType::object)");
		}
		assert!(g.get_implementations(root, &s("no.such.Cls")).is_empty());
		assert!(g.get_super_types(root, &s("no.such.Cls")).is_empty());
	}

	#[test]
	fn app_class_shadows_classpath_class() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let mut g = ClspGraph::new();
		add(&mut root, &mut g, "java.lang.Object", &[]);
		add(&mut root, &mut g, "a.Iface", &["java.lang.Object"]);
		add(&mut root, &mut g, "a.Base", &["java.lang.Object"]); // classpath version
		add(&mut root, &mut g, "a.Child", &["a.Base"]);
		add(&mut root, &mut g, "a.Base", &["java.lang.Object", "a.Iface"]); // app version replaces it
		g.init_cache(&root);
		assert!(g.is_implements(&s("a.Base"), &s("a.Iface")));
		assert!(g.is_implements(&s("a.Child"), &s("a.Iface")));
		assert_eq!(g.get_implementations(&root, &s("a.Iface")), vec![s("a.Base"), s("a.Child")]);
		assert_eq!(g.get_common_ancestor(&root, &s("a.Child"), &s("a.Iface")), Some(s("a.Iface")));
		check_against_java(&root, &g);
	}

	#[test]
	fn parent_declared_later_resolves() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let mut g = ClspGraph::new();
		add(&mut root, &mut g, "java.lang.Object", &[]);
		add(&mut root, &mut g, "z.A", &["z.B"]);
		add(&mut root, &mut g, "z.B", &["java.lang.Object"]);
		g.init_cache(&root);
		assert!(g.is_implements(&s("z.A"), &s("z.B")));
		assert!(g.missing_classes.borrow().is_empty());
		let mut sup = super_list(&root, &g, "z.A");
		sup.sort_by(|a, b| a.java_cmp(b));
		assert_eq!(sup, vec![s("java.lang.Object"), s("z.B")]);
		check_against_java(&root, &g);
	}

	#[test]
	fn unresolved_parent_is_implemented() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let mut g = ClspGraph::new();
		add(&mut root, &mut g, "java.lang.Object", &[]);
		add(&mut root, &mut g, "m.C", &["java.lang.Object", "x.Unknown"]);
		add(&mut root, &mut g, "m.D", &["m.C"]);
		add(&mut root, &mut g, "m.E", &["y.Gone"]);
		g.init_cache(&root);
		assert!(g.is_implements(&s("m.C"), &s("x.Unknown")));
		assert!(g.is_implements(&s("m.D"), &s("x.Unknown")));
		assert!(!g.is_implements(&s("m.E"), &s("x.Unknown")));
		assert!(!g.is_implements(&s("m.C"), &s("x.Other")));
		assert_eq!(g.get_implementations(&root, &s("x.Unknown")), vec![s("m.C"), s("m.D")]);
		assert!(g.missing_classes.borrow().contains(&s("x.Unknown")));
		assert!(g.missing_classes.borrow().contains(&s("y.Gone")));
		assert_eq!(g.get_common_ancestor(&root, &s("m.E"), &s("m.D")), None);
		check_against_java(&root, &g);
	}

	#[test]
	fn cycle_is_its_own_ancestor() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let mut g = ClspGraph::new();
		add(&mut root, &mut g, "c.X", &["c.Y"]);
		add(&mut root, &mut g, "c.Y", &["c.X"]);
		add(&mut root, &mut g, "c.S", &["c.S"]);
		g.init_cache(&root);
		assert!(g.is_implements(&s("c.X"), &s("c.X")));
		assert!(g.is_implements(&s("c.S"), &s("c.S")));
		check_against_java(&root, &g);
	}

	/// Many classes with many interfaces: the reused `tmpSet` grows past 16 buckets, so later
	/// ancestor sets copy colliding names in the grown table's order.
	#[test]
	fn super_types_order_matches_java() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let mut g = ClspGraph::new();
		add(&mut root, &mut g, "java.lang.Object", &[]);
		let ifaces: Vec<String> = (0..60).map(|i| format!("p.I{i}")).collect();
		for (i, name) in ifaces.iter().enumerate() {
			let parent = if i % 7 == 0 || i == 0 { "java.lang.Object".to_string() } else { ifaces[i - 1].clone() };
			add(&mut root, &mut g, name, &[&parent]);
		}
		let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
		let mut next = move || {
			seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
			(seed >> 33) as usize
		};
		for j in 0..400 {
			let count = 1 + next() % if j % 50 == 0 { 40 } else { 6 };
			let mut parents: Vec<String> = vec![if j > 0 && next() % 3 == 0 { format!("q.C{}", next() % j) } else { "java.lang.Object".into() }];
			for _ in 0..count {
				parents.push(if next() % 9 == 0 { format!("u.Missing{}", next() % 5) } else { ifaces[next() % ifaces.len()].clone() });
			}
			let refs: Vec<&str> = parents.iter().map(|p| p.as_str()).collect();
			add(&mut root, &mut g, &format!("q.C{j}"), &refs);
		}
		g.init_cache(&root);
		check_against_java(&root, &g);
	}

	/// `HashMap.hash` bucket of `name` in a table of `len` buckets.
	fn bucket(name: &str, len: usize) -> usize {
		let h = s(name).java_hash() as u32;
		((h ^ (h >> 16)) as usize) & (len - 1)
	}

	/// One class with 9 (unresolved) parents in one bucket of the 16-bucket `tmpSet`: Java's
	/// treeifyBin resizes the table to 32 though the size (9) is under the load-factor threshold
	/// (12). A class reached later copies two ancestors that share a 16-table bucket but not a
	/// 32-table bucket, so its `getSuperTypes` order depends on that resize.
	#[test]
	fn treeify_resize_of_tmp_set_is_modelled() {
		// names in bucket 3 of a 16 table, split by the 32-table bucket (3 or 19)
		let names = |b32: usize| (0..).map(|i| format!("t.N{i}")).filter(move |n| bucket(n, 32) == b32);
		let colliders: Vec<String> = names(3).take(9).collect();
		let p1 = names(19).next().unwrap(); // 16: [p1, p2]; 32: [p2, p1]
		let p2 = names(3).nth(20).unwrap();
		// the collider class is reached before `z` in nameMap order (both in a 16-bucket nameMap)
		let all = (0..).map(|i| format!("c.K{i}"));
		let cls_c = all.clone().find(|n| bucket(n, 16) == 1).unwrap();
		let cls_z = all.clone().find(|n| bucket(n, 16) == 9).unwrap();
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let mut g = ClspGraph::new();
		let refs: Vec<&str> = colliders.iter().map(|c| c.as_str()).collect();
		add(&mut root, &mut g, &cls_c, &refs);
		add(&mut root, &mut g, &cls_z, &[&p1, &p2]);
		g.init_cache(&root);
		let node_z = g.node_of(&s(&cls_z)).unwrap();
		assert_eq!(g.hierarchy.tmp_table_log2[node_z as usize], 5, "treeifyBin resize 16 -> 32");
		assert_eq!(super_list(&root, &g, &cls_z), vec![s(&p2), s(&p1)]);
		check_against_java(&root, &g);
	}
}
