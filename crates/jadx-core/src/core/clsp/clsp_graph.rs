// Ported from jadx-core/src/main/java/jadx/core/clsp/ClspGraph.java

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::LazyLock;

use crate::core::clsp::cls_set::{self, ClsSet};
use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_class_source::ClspClassSource;
use crate::core::clsp::simple_method_details::SimpleMethodDetails;
use crate::core::consts;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_method_details::MethodDetails;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::{AttrRef, ClassId, ClspClassId, ClspMethodId, MethodInfoId};
use crate::java::util::{HashMap, HashSet};
use crate::java::{JResult, JStr};
use crate::jthrow;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(ClspGraph.class); -> tracing

/// Classes hierarchy graph with methods additional info
///
/// Value type (TYPES.tsv). Java's `root` field is `/*&RootNode param*/` (OWNERSHIP.tsv): methods
/// that read root data take `root`.
pub struct ClspGraph {
	name_map: Option<HashMap<JStr, ClspClassId>>,
	super_types_cache: Option<HashMap<JStr, HashSet<JStr>>>,
	implements_cache: Option<HashMap<JStr, Vec<JStr>>>,

	/// JAVA: `private final Set<String> missingClasses = new HashSet<>();`
	/// `RefCell`: Java mutates it from query methods (`getClspClass`, `getCommonAncestor`) that
	/// run while the graph lives inside `RootNode.clsp` and also read `root.arenas`; callers hold
	/// `root.get_clsp()` (shared) and pass `root` (shared) at the same time.
	/// Needs an overrides.tsv row (OWNERSHIP.tsv says plain `java_util::HashSet<JStr>`); mutation
	/// sites ClspGraph.java:146 (getCommonAncestor) and :235 (getClspClass).
	missing_classes: RefCell<HashSet<JStr>>,

	/// PERF (not in Java): `getImplementations(cls).stream().map(ArgType::object)` memoized per
	/// class name for `TypeSearch.getNarrowTypes`. `ArgType::object` is a pure function of the
	/// name and `ArgType` equality/hash are by value, so sharing the instances is unobservable.
	/// Same order as the `implements_cache` list. Lookup-only (never iterated).
	implementation_types_cache: RefCell<std::collections::HashMap<JStr, Arc<[ArgType]>>>,
}

/// `Collections.emptySet()` returned by `getSuperTypes` for unknown classes.
static EMPTY_SET: LazyLock<HashSet<JStr>> = LazyLock::new(HashSet::new);

/// JAVA: `private static final Set<String> OBJECT_SINGLE_SET = Collections.singleton(Consts.CLASS_OBJECT);`
/// Stored by value in the cache (clone); identity of the set is never observed.
static OBJECT_SINGLE_SET: LazyLock<HashSet<JStr>> = LazyLock::new(|| singleton(JStr::from(consts::CLASS_OBJECT)));

/// `Collections.singleton(e)`.
fn singleton(e: JStr) -> HashSet<JStr> {
	let mut set = HashSet::new();
	set.add(e);
	set
}

impl ClspGraph {
	pub fn new() -> ClspGraph {
		// JAVA: this.root = rootNode; (root is a parameter of each method that needs it)
		ClspGraph {
			name_map: None,
			super_types_cache: None,
			implements_cache: None,
			missing_classes: RefCell::new(HashSet::new()),
			implementation_types_cache: RefCell::new(std::collections::HashMap::new()),
		}
	}

	fn name_map(&self) -> &HashMap<JStr, ClspClassId> {
		self.name_map.as_ref().expect("NPE: ClspGraph.nameMap")
	}

	pub fn load_cls_set_file(&mut self, root: &mut RootNode) -> JResult<()> {
		let mut set: ClsSet = ClsSet::new(root);
		set.load_from_clst_file(root)?;
		self.add_classpath(root, &set);
		Ok(())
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

	pub fn init_cache(&mut self, root: &RootNode) {
		self.fill_super_types_cache(root);
		self.fill_implements_cache();
	}

	pub fn is_cls_known(&self, full_name: &JStr) -> bool {
		self.name_map().contains_key(full_name)
	}

	pub fn get_cls_details(&self, type_: &ArgType) -> Option<ClspClassId> {
		self.name_map().get(&type_.get_object()).copied()
	}

	pub fn get_method_details(&self, root: &RootNode, method_info: MethodInfoId) -> Option<MethodDetails> {
		let decl_class = MethodInfo::get_decl_class(root, method_info);
		let cls = match self.name_map().get(&ClassInfo::get_raw_name(root, decl_class)).copied() {
			Some(cls) => cls,
			None => return None,
		};
		let clsp_method = self.get_method_from_class(root, cls, method_info);
		if let Some(clsp_method) = clsp_method {
			return Some(MethodDetails::Clsp(clsp_method));
		}
		// deep search
		let parents: Vec<ArgType> =
			ClspClass::get_parents(root, cls).expect("NPE: ClspClass.parents").to_vec();
		for parent in &parents {
			let clsp_parent = self.get_clsp_class(parent);
			if let Some(clsp_parent) = clsp_parent {
				let method_from_parent = self.get_method_from_class(root, clsp_parent, method_info);
				if let Some(method_from_parent) = method_from_parent {
					return Some(MethodDetails::Clsp(method_from_parent));
				}
			}
		}
		// unknown method
		Some(MethodDetails::Simple(AttrRef::new(SimpleMethodDetails::new(method_info))))
	}

	fn get_method_from_class(&self, root: &RootNode, cls: ClspClassId, method_info: MethodInfoId) -> Option<ClspMethodId> {
		ClspClass::get_methods_map(root, cls).get(&MethodInfo::get_short_id(root, method_info)).copied()
	}

	fn add_class(&mut self, root: &mut RootNode, cls: ClassId) {
		let cls_info = ClassNode::get_class_info(root, cls);
		let cls_type: ArgType = ClassInfo::get_type(root, cls_info);
		let raw_name: JStr = cls_type.get_object();
		let acc_flags = ClassNode::get_access_flags(root, cls).raw_value();
		let clsp_class: ClspClassId =
			root.arenas.clsp_classes.alloc(ClspClass::new(cls_type, -1, acc_flags, ClspClassSource::APP));
		let parents = cls_set::make_parents_array(root, cls);
		ClspClass::set_parents(root, clsp_class, Some(parents));
		self.name_map.as_mut().expect("NPE: ClspGraph.nameMap").insert(raw_name, clsp_class);
	}

	/// @return {@code clsName} instanceof {@code implClsName}
	pub fn is_implements(&self, cls_name: &JStr, impl_cls_name: &JStr) -> bool {
		let anc = self.get_super_types(cls_name);
		anc.contains(impl_cls_name)
	}

	pub fn get_implementations(&self, cls_name: &JStr) -> &[JStr] {
		let list = self.implements_cache.as_ref().expect("NPE: ClspGraph.implementsCache").get(cls_name);
		match list {
			None => &[],
			Some(list) => list,
		}
	}

	/// `getImplementations(clsName)` mapped through `ArgType.object` (memoized, see
	/// `implementation_types_cache`).
	pub fn get_implementation_types(&self, cls_name: &JStr) -> Arc<[ArgType]> {
		if let Some(types) = self.implementation_types_cache.borrow().get(cls_name) {
			return types.clone();
		}
		let types: Arc<[ArgType]> =
			self.get_implementations(cls_name).iter().map(|s| crate::core::dex::instructions::args::arg_type::object(s)).collect();
		self.implementation_types_cache.borrow_mut().insert(cls_name.clone(), types.clone());
		types
	}

	fn fill_implements_cache(&mut self) {
		let name_map = self.name_map();
		let mut map: HashMap<JStr, Vec<JStr>> = HashMap::with_capacity(name_map.len());
		let mut classes: Vec<JStr> = name_map.keys().cloned().collect();
		classes.sort_by(|a, b| a.java_cmp(b));
		for cls in &classes {
			for st in self.get_super_types(cls).iter() {
				map.compute_if_absent(st.clone(), |_v| Vec::new()).push(cls.clone());
			}
		}
		self.implements_cache = Some(map);
		self.implementation_types_cache.get_mut().clear();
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
		let anc = self.get_super_types(cls_name);
		self.search_common_parent(root, anc, cls)
	}

	fn search_common_parent(&self, root: &RootNode, anc: &HashSet<JStr>, cls: ClspClassId) -> Option<JStr> {
		for p in ClspClass::get_parents(root, cls).expect("NPE: ClspClass.parents") {
			let name: JStr = p.get_object();
			if anc.contains(&name) {
				return Some(name);
			}
			let n_cls = self.get_clsp_class(p);
			if let Some(n_cls) = n_cls {
				let r = self.search_common_parent(root, anc, n_cls);
				if r.is_some() {
					return r;
				}
			}
		}
		None
	}

	pub fn get_super_types(&self, cls_name: &JStr) -> &HashSet<JStr> {
		let result = self.super_types_cache.as_ref().expect("NPE: ClspGraph.superTypesCache").get(cls_name);
		match result {
			None => &EMPTY_SET,
			Some(result) => result,
		}
	}

	fn fill_super_types_cache(&mut self, root: &RootNode) {
		let name_map = self.name_map();
		let mut map: HashMap<JStr, HashSet<JStr>> = HashMap::with_capacity(name_map.len());
		let mut tmp_set: HashSet<JStr> = HashSet::new();
		for (_key, &cls) in name_map.iter() {
			tmp_set.clear();
			self.add_super_types(root, cls, &mut tmp_set);
			let result: HashSet<JStr>;
			let size = tmp_set.len() as i32;
			match size {
				0 => {
					// JAVA: Collections.emptySet()
					result = HashSet::new();
				}
				1 => {
					let sup_cls: JStr = tmp_set.iter().next().expect("NoSuchElementException").clone();
					if sup_cls == consts::CLASS_OBJECT {
						result = OBJECT_SINGLE_SET.clone();
					} else {
						result = singleton(sup_cls);
					}
				}
				_ => {
					// JAVA: new HashSet<>(tmpSet) -> JDK 19+ (reference JDK 25):
					// HashMap.newHashMap(Math.max(c.size(), 12)), i.e. capacity
					// (int) Math.ceil(max(size, 12) / 0.75). Inline until crate::java::util::HashSet
					// gains the copy constructor (`from_collection`); same capacity formula and
					// insertion order as Java.
					let cap = ((std::cmp::max(tmp_set.len(), 12) as f64) / 0.75f64).ceil() as usize;
					let mut copy: HashSet<JStr> = HashSet::with_capacity(cap);
					for s in tmp_set.iter() {
						copy.add(s.clone());
					}
					result = copy;
				}
			}
			map.insert(ClspClass::get_name(root, cls), result);
		}
		self.super_types_cache = Some(map);
	}

	fn add_super_types(&self, root: &RootNode, cls: ClspClassId, result: &mut HashSet<JStr>) {
		for parent_type in ClspClass::get_parents(root, cls).expect("NPE: ClspClass.parents") {
			// JAVA: if (parentType == null) continue; unreachable. Parents come either from
			// ClsSet.makeParentsArray (ClsSet.java:152; superClass plus the interfaces list, never a
			// null element) or from a .jcst file written by ClsSet.writeArgTypesArray over those same
			// arrays, so ClsSet.writeArgType never writes -1 inside a parents array and
			// ClsSet.readArgType (ClsSet.java:410) never yields a null element there. Hence
			// OWNERSHIP.tsv ClspClass.parents is Box<[ArgType]>.
			let parent_cls = self.get_clsp_class(parent_type);
			if let Some(parent_cls) = parent_cls {
				let is_new = result.add(ClspClass::get_name(root, parent_cls));
				if is_new {
					self.add_super_types(root, parent_cls, result);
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
