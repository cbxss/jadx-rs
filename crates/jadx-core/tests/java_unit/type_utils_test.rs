//! Port of jadx-core/src/test/java/jadx/core/dex/nodes/utils/TypeUtilsTest.java

use jadx_core::java::util::HashMap;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::instructions::args::arg_type::{self, ArgType, EXCEPTION, STRING};
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::dex::nodes::utils::type_utils::TypeUtils;
use jadx_core::java::JStr;

/// Java fixture: `TypeUtils typeUtils` built in `@BeforeEach init()`.
/// (Rust `TypeUtils` holds no root: OWNERSHIP.tsv passes `root` per call; the RootNode is
/// still built to mirror `new TypeUtils(new RootNode(new JadxArgs()))`.)
struct Fixture {
	_root: RootNode,
	type_utils: TypeUtils,
}

/// Java `@BeforeEach init()`.
fn init() -> Fixture {
	let root = RootNode::new_jadx_args(JadxArgs::new());
	Fixture { _root: root, type_utils: TypeUtils::new() }
}

fn generic_type(name: &str) -> ArgType {
	arg_type::generic_type_string(&JStr::from(name))
}

fn object(name: &str) -> ArgType {
	arg_type::object(&JStr::from(name))
}

/// Java `ArgType.generic(ArgType obj, ArgType... generics)`
fn generic(obj: &ArgType, generics: &[ArgType]) -> ArgType {
	arg_type::generic_arg_type_arg_type_varargs(obj, generics)
}

fn array(t: &ArgType) -> ArgType {
	arg_type::array_arg_type(t)
}

fn outer_generic(outer: &ArgType, inner: &ArgType) -> ArgType {
	arg_type::outer_generic(outer, inner)
}

fn fmt_map(map: &HashMap<ArgType, ArgType>) -> String {
	let entries: Vec<String> = map.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
	format!("{{{}}}", entries.join(", "))
}

impl Fixture {
	fn replace_type_var(&self, type_var: &ArgType, type_map: &HashMap<ArgType, ArgType>, expected: &ArgType) {
		let result_type = self.type_utils.replace_type_variables_using_map(type_var, type_map);
		// AssertJ `assertThat(resultType).isEqualTo(expected)`: null result != non-null expected.
		assert_eq!(
			result_type.as_ref(),
			Some(expected),
			"Replace {} using map {}",
			type_var,
			fmt_map(type_map)
		);
	}
}

/// Java: jadx.core.dex.nodes.utils.TypeUtilsTest#replaceTypeVariablesUsingMap
#[test]
fn replace_type_variables_using_map() {
	let f = init();
	let type_var = generic_type("T");
	let list_cls = object("java.util.List");
	// Java `Collections.singletonMap(typeVar, STRING)`
	let mut type_map: HashMap<ArgType, ArgType> = HashMap::new();
	type_map.insert(type_var.clone(), STRING.clone());

	f.replace_type_var(&type_var, &type_map, &STRING);
	f.replace_type_var(
		&generic(&list_cls, &[type_var.clone()]),
		&type_map,
		&generic(&list_cls, &[STRING.clone()]),
	);
	f.replace_type_var(&array(&type_var), &type_map, &array(&STRING));
}

/// Java: jadx.core.dex.nodes.utils.TypeUtilsTest#replaceTypeVariablesUsingMap2
#[test]
fn replace_type_variables_using_map2() {
	let f = init();
	let k_var = generic_type("K");
	let v_var = generic_type("V");
	let map_cls = object("java.util.Map");
	let entry_cls = object("Entry");
	let typed_map = generic(&map_cls, &[k_var.clone(), v_var.clone()]);
	let typed_entry = generic(&entry_cls, &[k_var.clone(), v_var.clone()]);

	let mut type_map: HashMap<ArgType, ArgType> = HashMap::new();
	type_map.insert(k_var.clone(), STRING.clone());
	type_map.insert(v_var.clone(), EXCEPTION.clone());

	// Java passes the (nullable) results straight into outerGeneric, which would NPE on null.
	let replaced_map = f
		.type_utils
		.replace_type_variables_using_map(&typed_map, &type_map)
		.expect("NPE: replacedMap");
	let replaced_entry = f
		.type_utils
		.replace_type_variables_using_map(&typed_entry, &type_map)
		.expect("NPE: replacedEntry");

	f.replace_type_var(
		&outer_generic(&typed_map, &entry_cls),
		&type_map,
		&outer_generic(&replaced_map, &entry_cls),
	);
	f.replace_type_var(
		&outer_generic(&typed_map, &typed_entry),
		&type_map,
		&outer_generic(&replaced_map, &replaced_entry),
	);
}
