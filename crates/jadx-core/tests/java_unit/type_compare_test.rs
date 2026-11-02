//! Port of jadx-core/src/test/java/jadx/core/dex/visitors/typeinference/TypeCompareTest.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::instructions::args::arg_type::{
	self, ArgType, WildcardBound, BYTE, CHAR, CLASS, EXCEPTION, INT, NARROW, NARROW_INTEGRAL, OBJECT, STRING,
	THROWABLE, UNKNOWN, UNKNOWN_ARRAY, UNKNOWN_OBJECT,
};
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::dex::visitors::typeinference::type_compare::TypeCompare;
use jadx_core::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use jadx_core::java::JStr;

/// Java fixture: `RootNode root` + `TypeCompare compare` built in `@BeforeEach init()`.
/// (Rust `TypeCompare` takes `root` per call, OWNERSHIP.tsv `TypeCompare.root /*&RootNode param*/`.)
struct Fixture {
	root: RootNode,
	compare: TypeCompare,
}

/// Java `@BeforeEach init()`.
#[allow(deprecated)]
fn init() -> Fixture {
	let args = JadxArgs::new();
	let mut root = RootNode::new_jadx_args(args);
	root.load_classes(&[]);
	root.init_class_path();
	let compare = TypeCompare::new();
	Fixture { root, compare }
}

impl Fixture {
	fn first_is_narrow(&self, first: &ArgType, second: &ArgType) {
		self.check(first, second, TypeCompareEnum::NARROW);
	}

	fn check(&self, first: &ArgType, second: &ArgType, expected_result: TypeCompareEnum) {
		assert_eq!(
			self.compare.compare_types_arg_type_arg_type(&self.root, first, second),
			expected_result,
			"Compare '{}' and '{}'",
			first,
			second
		);
		assert_eq!(
			self.compare.compare_types_arg_type_arg_type(&self.root, second, first),
			expected_result.invert(),
			"Compare '{}' and '{}'",
			second,
			first
		);
	}
}

fn s(v: &str) -> JStr {
	JStr::from(v)
}

fn object(name: &str) -> ArgType {
	arg_type::object(&s(name))
}

fn array(t: &ArgType) -> ArgType {
	arg_type::array_arg_type(t)
}

fn generic_type(name: &str) -> ArgType {
	arg_type::generic_type_string(&s(name))
}

/// Java `ArgType.generic(ArgType obj, ArgType... generics)`
fn generic(obj: &ArgType, generics: &[ArgType]) -> ArgType {
	arg_type::generic_arg_type_arg_type_varargs(obj, generics)
}

/// Java `ArgType.generic(String obj, ArgType... generics)`
fn generic_str(obj: &JStr, generics: &[ArgType]) -> ArgType {
	arg_type::generic_string_arg_type_varargs(obj, generics)
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareTypes
#[test]
fn compare_types() {
	let f = init();
	f.check(&INT, &UNKNOWN_OBJECT, TypeCompareEnum::CONFLICT);
	f.check(&INT, &OBJECT, TypeCompareEnum::CONFLICT);

	f.first_is_narrow(&INT, &UNKNOWN);
	f.first_is_narrow(&CHAR, &NARROW_INTEGRAL);

	f.first_is_narrow(&array(&UNKNOWN), &UNKNOWN);
	f.first_is_narrow(&array(&UNKNOWN), &NARROW);
	f.first_is_narrow(&array(&CHAR), &UNKNOWN_OBJECT);
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareArrays
#[test]
fn compare_arrays() {
	let f = init();
	f.first_is_narrow(&array(&CHAR), &OBJECT);
	f.first_is_narrow(&array(&CHAR), &array(&UNKNOWN));

	f.first_is_narrow(&array(&OBJECT), &OBJECT);
	f.first_is_narrow(&array(&OBJECT), &array(&UNKNOWN_OBJECT));
	f.first_is_narrow(&array(&STRING), &array(&UNKNOWN_OBJECT));
	f.first_is_narrow(&array(&STRING), &array(&OBJECT));

	f.first_is_narrow(&UNKNOWN_ARRAY, &OBJECT);

	f.first_is_narrow(&array(&BYTE), &OBJECT);
	f.first_is_narrow(&array(&array(&BYTE)), &array(&OBJECT));

	f.check(&array(&OBJECT), &array(&INT), TypeCompareEnum::CONFLICT);

	let integer_type = object("java.lang.Integer");
	f.check(&array(&OBJECT), &array(&integer_type), TypeCompareEnum::WIDER);
	f.check(&array(&INT), &array(&integer_type), TypeCompareEnum::CONFLICT);
	f.check(&array(&INT), &array(&INT), TypeCompareEnum::EQUAL);

	let wild_class = generic(&CLASS, &[arg_type::wildcard()]);
	f.check(&array(&wild_class), &array(&CLASS), TypeCompareEnum::NARROW_BY_GENERIC);
	f.check(&array(&CLASS), &array(&wild_class), TypeCompareEnum::WIDER_BY_GENERIC);
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareGenerics
#[test]
fn compare_generics() {
	let f = init();
	let map_cls = object("java.util.Map");
	let set_cls = object("java.util.Set");

	let key_type = generic_type("K");
	let value_type = generic_type("V");
	let map_generic = generic_str(&map_cls.get_object(), &[key_type, value_type.clone()]);

	f.check(&map_cls, &map_generic, TypeCompareEnum::WIDER_BY_GENERIC);
	f.check(&map_cls, &set_cls, TypeCompareEnum::CONFLICT);

	let set_generic = generic_str(&set_cls.get_object(), &[value_type]);
	let set_wildcard = generic_str(&set_cls.get_object(), &[arg_type::wildcard()]);

	f.check(&set_wildcard, &set_generic, TypeCompareEnum::CONFLICT);
	f.check(&set_wildcard, &set_cls, TypeCompareEnum::NARROW_BY_GENERIC);
	// TODO implement compare for wildcard with bounds
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareWildCards
#[test]
fn compare_wild_cards() {
	let f = init();
	let cls_wildcard = generic_str(&CLASS.get_object(), &[arg_type::wildcard()]);
	f.check(&cls_wildcard, &CLASS, TypeCompareEnum::NARROW_BY_GENERIC);

	let cls_extended_wildcard = generic_str(
		&CLASS.get_object(),
		&[arg_type::wildcard_arg_type_wildcard_bound(&STRING, WildcardBound::EXTENDS)],
	);
	f.check(&cls_wildcard, &cls_extended_wildcard, TypeCompareEnum::WIDER);

	let list_wildcard = generic_str(
		&CLASS.get_object(),
		&[arg_type::wildcard_arg_type_wildcard_bound(&object("java.util.List"), WildcardBound::EXTENDS)],
	);
	let coll_wildcard = generic_str(
		&CLASS.get_object(),
		&[arg_type::wildcard_arg_type_wildcard_bound(&object("java.util.Collection"), WildcardBound::EXTENDS)],
	);
	f.check(&list_wildcard, &coll_wildcard, TypeCompareEnum::NARROW);

	let coll_super_wildcard = generic_str(
		&CLASS.get_object(),
		&[arg_type::wildcard_arg_type_wildcard_bound(&object("java.util.Collection"), WildcardBound::SUPER)],
	);
	f.check(&coll_super_wildcard, &list_wildcard, TypeCompareEnum::CONFLICT);
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareGenericWildCards
#[test]
fn compare_generic_wild_cards() {
	let f = init();
	// 'java.util.List<T>' and 'java.util.List<? extends T>'
	let list_cls = object("java.util.List");
	let generic_type_t = generic_type("T");
	let generic_list = generic(&list_cls, &[generic_type_t.clone()]);
	let generic_extended_list =
		generic(&list_cls, &[arg_type::wildcard_arg_type_wildcard_bound(&generic_type_t, WildcardBound::EXTENDS)]);
	f.check(&generic_list, &generic_extended_list, TypeCompareEnum::CONFLICT_BY_GENERIC);
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareGenericTypes
#[test]
fn compare_generic_types() {
	let f = init();
	let v_type = generic_type("V");
	f.check(&v_type, &OBJECT, TypeCompareEnum::NARROW);
	f.check(&v_type, &STRING, TypeCompareEnum::CONFLICT);

	let r_type = generic_type("R");
	f.check(&v_type, &r_type, TypeCompareEnum::CONFLICT);
	f.check(&v_type, &v_type, TypeCompareEnum::EQUAL);

	let t_type = generic_type("T");
	let t_string_type = arg_type::generic_type_string_arg_type(&s("T"), &STRING);

	f.check(&t_string_type, &STRING, TypeCompareEnum::NARROW);
	f.check(&t_string_type, &OBJECT, TypeCompareEnum::NARROW);
	f.check(&t_string_type, &t_type, TypeCompareEnum::NARROW);

	let t_obj_type = arg_type::generic_type_string_arg_type(&s("T"), &OBJECT);

	f.check(&t_obj_type, &OBJECT, TypeCompareEnum::NARROW);
	f.check(&t_obj_type, &t_type, TypeCompareEnum::EQUAL);

	f.check(&t_string_type, &t_obj_type, TypeCompareEnum::NARROW);
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareGenericTypes2
#[test]
fn compare_generic_types2() {
	let f = init();
	let npe_type = object("java.lang.NullPointerException");

	// check clsp graph
	f.check(&npe_type, &THROWABLE, TypeCompareEnum::NARROW);
	f.check(&npe_type, &EXCEPTION, TypeCompareEnum::NARROW);
	f.check(&EXCEPTION, &THROWABLE, TypeCompareEnum::NARROW);

	let type_var = arg_type::generic_type_string_arg_type(&s("T"), &EXCEPTION); // T extends Exception

	// target checks
	f.check(&THROWABLE, &type_var, TypeCompareEnum::WIDER);
	f.check(&EXCEPTION, &type_var, TypeCompareEnum::WIDER);
	f.check(&npe_type, &type_var, TypeCompareEnum::NARROW);
}

/// Java: jadx.core.dex.visitors.typeinference.TypeCompareTest#compareOuterGenerics
#[test]
fn compare_outer_generics() {
	let f = init();
	let hash_map_type = object("java.util.HashMap");
	let inner_entry_set_type = object("EntrySet");
	let first_instance =
		arg_type::outer_generic(&generic(&hash_map_type, &[STRING.clone(), STRING.clone()]), &inner_entry_set_type);
	let second_instance =
		arg_type::outer_generic(&generic(&hash_map_type, &[OBJECT.clone(), OBJECT.clone()]), &inner_entry_set_type);

	f.check(&first_instance, &second_instance, TypeCompareEnum::NARROW);
}
