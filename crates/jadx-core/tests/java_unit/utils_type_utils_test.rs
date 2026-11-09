//! Port of jadx-core/src/test/java/jadx/core/utils/TypeUtilsTest.java
//! (module name prefixed `utils_` to avoid clashing with `type_utils_test`, which ports
//! jadx.core.dex.nodes.utils.TypeUtilsTest).

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound, OBJECT};
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::java::JStr;

/// Java `@BeforeAll init()`: `root = new RootNode(new JadxArgs()); root.initClassPath();`
/// (built per test: the root is mutated by `resolveClass` interning).
#[allow(deprecated)]
fn init() -> RootNode {
	let mut root = RootNode::new_jadx_args(JadxArgs::new());
	root.init_class_path();
	root
}

/// Java: jadx.core.utils.TypeUtilsTest#testReplaceGenericsWithWildcards
#[test]
fn test_replace_generics_with_wildcards() {
	let mut root = init();
	// `TypeUtils` is a stateless Copy handle (root passed per call, OWNERSHIP.tsv).
	let type_utils = *root.get_type_utils();

	// check classpath graph
	// PORTING.md 31 b) C2(c): `getClassGenerics` returns the borrowed list.
	let class_generics: Vec<ArgType> =
		type_utils.get_class_generics(&mut root, &arg_type::object(&JStr::from("java.util.ArrayList"))).to_vec();
	assert_eq!(class_generics.len(), 1, "classGenerics: {:?}", class_generics.iter().map(|t| t.to_string()).collect::<Vec<_>>());
	let generic_info = &class_generics[0];
	assert_eq!(generic_info.get_object(), JStr::from("E"));
	assert_eq!(generic_info.get_extend_types().len(), 0);

	// prepare input
	let instance_type = arg_type::generic_string_arg_type_varargs(&JStr::from("java.util.ArrayList"), &[OBJECT.clone()]);

	let generic = arg_type::generic_string_arg_type_varargs(
		&JStr::from("java.util.List"),
		&[arg_type::wildcard_arg_type_wildcard_bound(
			&arg_type::generic_type_string(&JStr::from("E")),
			WildcardBound::SUPER,
		)],
	);

	// replace
	let result = type_utils.replace_class_generics_arg_type_arg_type(&mut root, &instance_type, &generic);

	let expected = arg_type::generic_string_arg_type_varargs(
		&JStr::from("java.util.List"),
		&[arg_type::wildcard_arg_type_wildcard_bound(&OBJECT, WildcardBound::SUPER)],
	);
	// AssertJ `assertThat(result).isEqualTo(expected)`: null result != non-null expected.
	assert_eq!(result.as_ref(), Some(&expected), "result: {:?}", result.as_ref().map(|t| t.to_string()));
}
