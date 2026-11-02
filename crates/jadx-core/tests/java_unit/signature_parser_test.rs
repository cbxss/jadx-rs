//! Port of jadx-core/src/test/java/jadx/tests/functional/SignatureParserTest.java

use jadx_core::core::dex::instructions::args::arg_type::{
	array_arg_type as array, generic_string_arg_type, generic_string_arg_type_varargs, generic_type_string as generic_type,
	generic_type_string_list, object as object_jstr, outer_generic, wildcard, wildcard_arg_type_wildcard_bound, ArgType,
	WildcardBound, INT, OBJECT,
};
use jadx_core::core::dex::nodes::parser::signature_parser::SignatureParser;
use jadx_core::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use jadx_core::java::exceptions::java_try;
use jadx_core::java::{JList, JStr};

fn s(v: &str) -> JStr {
	JStr::from(v)
}

/// `ArgType.object(String)`
fn object(v: &str) -> ArgType {
	object_jstr(&s(v))
}

/// `ArgType.genericType(String)`
fn gtype(v: &str) -> ArgType {
	generic_type(&s(v))
}

/// `ArgType.generic(String, ArgType)`
fn generic1(obj: &str, g: ArgType) -> ArgType {
	generic_string_arg_type(&s(obj), &g)
}

/// `ArgType.generic(String, ArgType...)`
fn generic(obj: &str, gs: &[ArgType]) -> ArgType {
	generic_string_arg_type_varargs(&s(obj), gs)
}

fn parser(sig: &str) -> SignatureParser {
	SignatureParser::new(s(sig))
}

fn check_type(str_: &str, type_: Option<ArgType>) {
	assert_eq!(parser(str_).consume_type(), type_, "checkType({str_:?})");
}

/// AssertJ `assertThatExceptionOfType(JadxRuntimeException.class).isThrownBy(..)`
fn assert_throws_jadx_runtime_exception<T>(body: impl FnOnce() -> T) {
	match java_try(|| Ok(body())) {
		Ok(_) => panic!("Expecting code to raise a throwable (JadxRuntimeException)"),
		Err(e) => assert!(e.is_instance_of(&JADX_RUNTIME_EXCEPTION), "unexpected exception type: {e}"),
	}
}

/// Java: jadx.tests.functional.SignatureParserTest#testSimpleTypes
#[test]
fn test_simple_types() {
	check_type("", None);
	check_type("I", Some(INT.clone()));
	check_type("[I", Some(array(&INT)));
	check_type("Ljava/lang/Object;", Some(OBJECT.clone()));
	check_type("[Ljava/lang/Object;", Some(array(&OBJECT)));
	check_type("[[I", Some(array(&array(&INT))));
}

/// Java: jadx.tests.functional.SignatureParserTest#testGenerics
#[test]
fn test_generics() {
	check_type("TD;", Some(gtype("D")));
	check_type("La<TV;Lb;>;", Some(generic("La;", &[gtype("V"), object("b")])));
	check_type("La<Lb<Lc;>;>;", Some(generic1("La;", generic1("Lb;", object("Lc;")))));
	check_type("La/b/C<Ld/E<Lf/G;>;>;", Some(generic1("La/b/C;", generic1("Ld/E;", object("Lf/G;")))));
	check_type("La<TD;>.c;", Some(outer_generic(&generic1("La;", gtype("D")), &object("c"))));
	check_type("La<TD;>.c/d;", Some(outer_generic(&generic1("La;", gtype("D")), &object("c.d"))));
	check_type(
		"La<Lb;>.c<TV;>;",
		Some(outer_generic(&generic1("La;", object("Lb;")), &generic1("c", gtype("V")))),
	);
}

/// Java: jadx.tests.functional.SignatureParserTest#testInnerGeneric
#[test]
fn test_inner_generic() {
	let signature = "La<TV;>.LinkedHashIterator<Lb$c<Ls;TV;>;>;";
	let object_str = parser(signature).consume_type().unwrap().get_object();
	assert_eq!(object_str, "a$LinkedHashIterator");
}

/// Java: jadx.tests.functional.SignatureParserTest#testNestedInnerGeneric
#[test]
fn test_nested_inner_generic() {
	let signature = "La<TV;>.I.X;";
	let result = parser(signature).consume_type().unwrap();
	assert_eq!(result.get_object(), "a$I$X");
	// nested 'outerGeneric' objects
	let obj = generic1("La;", gtype("V"));
	assert_eq!(result, outer_generic(&outer_generic(&obj, &object("I")), &object("X")));
}

/// Java: jadx.tests.functional.SignatureParserTest#testNestedInnerGeneric2
#[test]
fn test_nested_inner_generic2() {
	// full name in inner class
	let signature = "Lsome/long/pkg/ba<Lsome/pkg/s;>.some/long/pkg/bb<Lsome/pkg/p;Lsome/pkg/n;>;";
	let result = parser(signature).consume_type().unwrap();
	println!("{result}");
	assert_eq!(result.get_object(), "some.long.pkg.ba$some.long.pkg.bb");
	let base_obj = generic1("Lsome/long/pkg/ba;", object("Lsome/pkg/s;"));
	let inner_obj = generic("Lsome/long/pkg/bb;", &[object("Lsome/pkg/p;"), object("Lsome/pkg/n;")]);
	let obj = outer_generic(&base_obj, &inner_obj);
	assert_eq!(result, obj);
}

fn check_wildcards(w: &str, types: &[ArgType]) {
	let parsed_type = parser(&format!("La<{w}>;")).consume_type();
	let expected_type = generic("La;", types);
	assert_eq!(parsed_type, Some(expected_type), "checkWildcards({w:?})");
}

/// Java: jadx.tests.functional.SignatureParserTest#testWildcards
#[test]
fn test_wildcards() {
	check_wildcards("*", &[wildcard()]);
	check_wildcards("+Lb;", &[wildcard_arg_type_wildcard_bound(&object("b"), WildcardBound::EXTENDS)]);
	check_wildcards("-Lb;", &[wildcard_arg_type_wildcard_bound(&object("b"), WildcardBound::SUPER)]);
	check_wildcards("+TV;", &[wildcard_arg_type_wildcard_bound(&gtype("V"), WildcardBound::EXTENDS)]);
	check_wildcards("-TV;", &[wildcard_arg_type_wildcard_bound(&gtype("V"), WildcardBound::SUPER)]);

	check_wildcards("**", &[wildcard(), wildcard()]);
	check_wildcards("*Lb;", &[wildcard(), object("b")]);
	check_wildcards("*TV;", &[wildcard(), gtype("V")]);
	check_wildcards("TV;*", &[gtype("V"), wildcard()]);
	check_wildcards("Lb;*", &[object("b"), wildcard()]);

	check_wildcards("***", &[wildcard(), wildcard(), wildcard()]);
	check_wildcards("*Lb;*", &[wildcard(), object("b"), wildcard()]);
}

fn check_generics(g: &str, objs: &[(&str, JList<ArgType>)]) {
	let generics_list = parser(g).consume_generic_type_parameters();
	let mut expected_list: JList<ArgType> = JList::new();
	for (type_var, list) in objs {
		expected_list.add(generic_type_string_list(&s(type_var), list.clone()));
	}
	assert_eq!(generics_list, expected_list, "checkGenerics({g:?})");
}

/// Java: jadx.tests.functional.SignatureParserTest#testGenericMap
#[test]
fn test_generic_map() {
	check_generics("", &[]);
	check_generics("<T:Ljava/lang/Object;>", &[("T", JList::empty_list())]);
	check_generics(
		"<K:Ljava/lang/Object;LongType:Ljava/lang/Object;>",
		&[("K", JList::empty_list()), ("LongType", JList::empty_list())],
	);
	check_generics(
		"<ResultT:Ljava/lang/Exception;:Ljava/lang/Object;>",
		&[("ResultT", JList::singleton_list(object("java.lang.Exception")))],
	);
}

/// Java: jadx.tests.functional.SignatureParserTest#testMethodArgs
#[test]
fn test_method_args() {
	let arg_types = parser("(Ljava/util/List<*>;)V").consume_method_args(1);

	assert_eq!(arg_types.len(), 1);
	assert_eq!(arg_types[0], generic1("Ljava/util/List;", wildcard()));
}

/// Java: jadx.tests.functional.SignatureParserTest#testMethodArgs2
#[test]
fn test_method_args2() {
	let arg_types = parser("(La/b/C<TT;>.d/E;)V").consume_method_args(1);

	assert_eq!(arg_types.len(), 1);
	let arg_type = &arg_types[0];
	assert_eq!(arg_type.get_object().index_of_char(b'/' as u16), -1);
	assert_eq!(*arg_type, outer_generic(&generic1("La/b/C;", gtype("T")), &object("d.E")));
}

/// Java: jadx.tests.functional.SignatureParserTest#testBadGenericMap
#[test]
fn test_bad_generic_map() {
	assert_throws_jadx_runtime_exception(|| parser("<A:Ljava/lang/Object;B").consume_generic_type_parameters());
}

/// Java: jadx.tests.functional.SignatureParserTest#testBadArgs
#[test]
fn test_bad_args() {
	assert_throws_jadx_runtime_exception(|| parser("(TCONTENT)Lpkg/Cls;").consume_method_args(1));
}
