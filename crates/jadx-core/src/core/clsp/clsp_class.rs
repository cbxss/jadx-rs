// Ported from jadx-core/src/main/java/jadx/core/clsp/ClspClass.java

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::core::clsp::clsp_class_source::ClspClassSource;
use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClspClassId, ClspMethodId};
use crate::java::util::HashMap;
use crate::java::{JList, JStr};

/// Class node in classpath graph.
///
/// Root-scope arena object, addressed by `ClspClassId` (TYPES.tsv); stored in
/// `root.arenas.clsp_classes`.
type MethodsByName = std::collections::HashMap<JStr, Vec<ClspMethodId>, crate::java::util::FxBuildHasher>;

pub struct ClspClass {
	cls_type: ArgType,
	id: i32,
	acc_flags: i32,
	parents: Option<Box<[ArgType]>>,
	/// JAVA: initialized to `Collections.emptyMap()` (immutable); Java never mutates it before
	/// `setMethodsMap` replaces it.
	methods_map: HashMap<JStr, ClspMethodId>,
	/// Not Java: the values of `methods_map` by method name, in the order of the map's values.
	/// Built on first use, dropped by `set_methods_map`.
	methods_by_name: std::cell::OnceCell<Box<MethodsByName>>,
	/// JAVA: initialized to `Collections.emptyList()`.
	type_parameters: Vec<ArgType>,

	source: ClspClassSource,
}

impl ClspClass {
	pub fn new(cls_type: ArgType, id: i32, acc_flags: i32, source: ClspClassSource) -> ClspClass {
		ClspClass {
			cls_type,
			id,
			acc_flags,
			parents: None,
			methods_map: HashMap::new(),
			methods_by_name: std::cell::OnceCell::new(),
			type_parameters: Vec::new(),
			source,
		}
	}

	pub fn get_name(root: &RootNode, this: ClspClassId) -> JStr {
		root.arenas.clsp_classes[this].cls_type.get_object()
	}

	pub fn get_cls_type(root: &RootNode, this: ClspClassId) -> ArgType {
		root.arenas.clsp_classes[this].cls_type.clone()
	}

	pub fn get_id(root: &RootNode, this: ClspClassId) -> i32 {
		root.arenas.clsp_classes[this].id
	}

	pub fn get_acc_flags(root: &RootNode, this: ClspClassId) -> i32 {
		root.arenas.clsp_classes[this].acc_flags
	}

	pub fn is_interface(root: &RootNode, this: ClspClassId) -> bool {
		access_flags::has_flag(root.arenas.clsp_classes[this].acc_flags, access_flags::INTERFACE)
	}

	pub fn has_acc_flag(root: &RootNode, this: ClspClassId, flags: i32) -> bool {
		access_flags::has_flag(root.arenas.clsp_classes[this].acc_flags, flags)
	}

	pub fn get_parents(root: &RootNode, this: ClspClassId) -> Option<&[ArgType]> {
		root.arenas.clsp_classes[this].parents.as_deref()
	}

	pub fn set_parents(root: &mut RootNode, this: ClspClassId, parents: Option<Box<[ArgType]>>) {
		root.arenas.clsp_classes[this].parents = parents;
	}

	pub fn get_methods_map(root: &RootNode, this: ClspClassId) -> &HashMap<JStr, ClspMethodId> {
		&root.arenas.clsp_classes[this].methods_map
	}

	/// Not Java: the methods of `get_methods_map(..).values()` named `name`, in the same order
	/// (a method's name never changes).
	pub fn methods_named<'r>(root: &'r RootNode, this: ClspClassId, name: &JStr) -> &'r [ClspMethodId] {
		let cls = &root.arenas.clsp_classes[this];
		let index = cls.methods_by_name.get_or_init(|| {
			let mut index = MethodsByName::default();
			for &m in cls.methods_map.values() {
				if let Some(n) = MethodInfo::get_name_nullable(root, ClspMethod::get_method_info(root, m)) {
					index.entry(n.clone()).or_default().push(m);
				}
			}
			Box::new(index)
		});
		index.get(name).map_or(&[], |v| &v[..])
	}

	pub fn get_sorted_methods_list(root: &RootNode, this: ClspClassId) -> JList<ClspMethodId> {
		let methods_map = &root.arenas.clsp_classes[this].methods_map;
		let mut list: JList<ClspMethodId> = JList::with_capacity(methods_map.len());
		list.add_all(methods_map.values().copied());
		// Collections.sort: stable, natural order (ClspMethod.compareTo)
		list.sort_by(|a, b| ClspMethod::compare_to(root, *a, *b));
		list
	}

	pub fn set_methods_map(root: &mut RootNode, this: ClspClassId, methods_map: HashMap<JStr, ClspMethodId>) {
		// JAVA: Objects.requireNonNull(methodsMap) — non-null by type
		root.arenas.clsp_classes[this].methods_map = methods_map;
		root.arenas.clsp_classes[this].methods_by_name = std::cell::OnceCell::new();
	}

	pub fn set_methods(root: &mut RootNode, this: ClspClassId, methods: &[ClspMethodId]) {
		let mut map: HashMap<JStr, ClspMethodId> = HashMap::with_capacity(methods.len());
		for &mth in methods {
			let mth_info = ClspMethod::get_method_info(root, mth);
			map.insert(MethodInfo::get_short_id(root, mth_info).clone(), mth);
		}
		ClspClass::set_methods_map(root, this, map);
	}

	pub fn get_type_parameters(root: &RootNode, this: ClspClassId) -> &[ArgType] {
		&root.arenas.clsp_classes[this].type_parameters
	}

	pub fn set_type_parameters(root: &mut RootNode, this: ClspClassId, type_parameters: Vec<ArgType>) {
		root.arenas.clsp_classes[this].type_parameters = type_parameters;
	}

	pub fn get_source(root: &RootNode, this: ClspClassId) -> ClspClassSource {
		root.arenas.clsp_classes[this].source
	}

	/// Java `hashCode()`.
	pub fn java_hash(root: &RootNode, this: ClspClassId) -> i32 {
		root.arenas.clsp_classes[this].cls_type.java_hash()
	}

	/// Java `equals(Object o)`. Callers pass a `ClspClass`; the `getClass() != o.getClass()` check
	/// is carried by the type.
	pub fn java_equals(root: &RootNode, this: ClspClassId, o: ClspClassId) -> bool {
		if this == o {
			return true;
		}
		// JAVA: o == null || getClass() != o.getClass() -> false; unreachable for a ClspClassId argument
		let n_class = o;
		root.arenas.clsp_classes[this].cls_type == root.arenas.clsp_classes[n_class].cls_type
	}

	/// Java `toString()`.
	pub fn to_jstring(root: &RootNode, this: ClspClassId) -> JStr {
		root.arenas.clsp_classes[this].cls_type.to_jstring()
	}
}
