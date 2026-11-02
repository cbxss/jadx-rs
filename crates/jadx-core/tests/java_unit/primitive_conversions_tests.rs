//! Ported from jadx-core/src/test/java/jadx/core/dex/visitors/typeinference/PrimitiveConversionsTests.java

use std::sync::LazyLock;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::instructions::args::arg_type::{
	ArgType, BOOLEAN, BYTE, CHAR, DOUBLE, FLOAT, INT, LONG, SHORT, VOID,
};
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::dex::visitors::typeinference::type_compare::TypeCompare;
use jadx_core::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use jadx_core::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum::{CONFLICT, EQUAL, NARROW, WIDER};

/// Java `@BeforeAll before()`: `comparator = new TypeCompare(new RootNode(new JadxArgs()))`.
/// The port's `TypeCompare` takes `root` per call (OWNERSHIP.tsv `/*&RootNode param*/`).
struct Ctx {
	root: RootNode,
	comparator: TypeCompare,
}

// RootNode is not Sync, so build it per test (the Java @BeforeAll state is immutable here).
fn before() -> Ctx {
	let args = JadxArgs::new();
	#[allow(deprecated)]
	let root = RootNode::new_jadx_args(args);
	Ctx { root, comparator: TypeCompare::new() }
}

impl Ctx {
	fn compare_types(&self, first: &ArgType, second: &ArgType) -> TypeCompareEnum {
		self.comparator.compare_types_arg_type_arg_type(&self.root, first, second)
	}
}

fn provide_args_for_numeric_conversions_test() -> Vec<(&'static LazyLock<ArgType>, &'static LazyLock<ArgType>, TypeCompareEnum)> {
	vec![
		(&BYTE, &BYTE, EQUAL),
		(&BYTE, &SHORT, NARROW),
		(&BYTE, &CHAR, WIDER),
		(&BYTE, &INT, NARROW),
		(&BYTE, &LONG, NARROW),
		(&BYTE, &FLOAT, NARROW),
		(&BYTE, &DOUBLE, NARROW),
		(&SHORT, &BYTE, WIDER),
		(&SHORT, &SHORT, EQUAL),
		(&SHORT, &CHAR, WIDER),
		(&SHORT, &INT, NARROW),
		(&SHORT, &LONG, NARROW),
		(&SHORT, &FLOAT, NARROW),
		(&SHORT, &DOUBLE, NARROW),
		(&CHAR, &BYTE, WIDER),
		(&CHAR, &SHORT, WIDER),
		(&CHAR, &CHAR, EQUAL),
		(&CHAR, &INT, NARROW),
		(&CHAR, &LONG, NARROW),
		(&CHAR, &FLOAT, NARROW),
		(&CHAR, &DOUBLE, NARROW),
		(&INT, &BYTE, WIDER),
		(&INT, &SHORT, WIDER),
		(&INT, &CHAR, WIDER),
		(&INT, &INT, EQUAL),
		(&INT, &LONG, NARROW),
		(&INT, &FLOAT, NARROW),
		(&INT, &DOUBLE, NARROW),
		(&LONG, &BYTE, WIDER),
		(&LONG, &SHORT, WIDER),
		(&LONG, &CHAR, WIDER),
		(&LONG, &INT, WIDER),
		(&LONG, &LONG, EQUAL),
		(&LONG, &FLOAT, NARROW),
		(&LONG, &DOUBLE, NARROW),
		(&FLOAT, &BYTE, WIDER),
		(&FLOAT, &SHORT, WIDER),
		(&FLOAT, &CHAR, WIDER),
		(&FLOAT, &INT, WIDER),
		(&FLOAT, &LONG, WIDER),
		(&FLOAT, &FLOAT, EQUAL),
		(&FLOAT, &DOUBLE, NARROW),
		(&DOUBLE, &BYTE, WIDER),
		(&DOUBLE, &SHORT, WIDER),
		(&DOUBLE, &CHAR, WIDER),
		(&DOUBLE, &INT, WIDER),
		(&DOUBLE, &LONG, WIDER),
		(&DOUBLE, &FLOAT, WIDER),
		(&DOUBLE, &DOUBLE, EQUAL),
	]
}

fn provide_primitive_types_with_void() -> Vec<&'static LazyLock<ArgType>> {
	vec![&BYTE, &SHORT, &CHAR, &INT, &LONG, &FLOAT, &DOUBLE, &BOOLEAN, &VOID]
}

/// Java: jadx.core.dex.visitors.typeinference.PrimitiveConversionsTests#testNumericConversions
/// "Check conversion of numeric types" — one case per `{0} -> {1} (should be {2})`.
#[test]
fn test_numeric_conversions() {
	let ctx = before();
	let mut failures = Vec::new();
	for (first_type, second_type, expected_result) in provide_args_for_numeric_conversions_test() {
		let actual = ctx.compare_types(first_type, second_type);
		if actual != expected_result {
			failures.push(format!("{} -> {} (should be {:?}): got {:?}", **first_type, **second_type, expected_result, actual));
		}
	}
	assert!(failures.is_empty(), "failed cases:\n{}", failures.join("\n"));
}

/// Java: jadx.core.dex.visitors.typeinference.PrimitiveConversionsTests#testBooleanConversions
/// "Ensure that `boolean` is not convertible to other primitive types" — `{0} <-> boolean`.
#[test]
fn test_boolean_conversions() {
	let ctx = before();
	let mut failures = Vec::new();
	for ty in provide_primitive_types_with_void() {
		let expected_result = if **ty == *BOOLEAN { EQUAL } else { CONFLICT };
		let a = ctx.compare_types(ty, &BOOLEAN);
		if a != expected_result {
			failures.push(format!("{} -> boolean (should be {:?}): got {:?}", **ty, expected_result, a));
		}
		let b = ctx.compare_types(&BOOLEAN, ty);
		if b != expected_result {
			failures.push(format!("boolean -> {} (should be {:?}): got {:?}", **ty, expected_result, b));
		}
	}
	assert!(failures.is_empty(), "failed cases:\n{}", failures.join("\n"));
}

/// Java: jadx.core.dex.visitors.typeinference.PrimitiveConversionsTests#testVoidConversions
/// "Ensure that `void` is not convertible to other primitive types" — `{0} <-> void`.
#[test]
fn test_void_conversions() {
	let ctx = before();
	let mut failures = Vec::new();
	for ty in provide_primitive_types_with_void() {
		let expected_result = if **ty == *VOID { EQUAL } else { CONFLICT };
		let a = ctx.compare_types(ty, &VOID);
		if a != expected_result {
			failures.push(format!("{} -> void (should be {:?}): got {:?}", **ty, expected_result, a));
		}
		let b = ctx.compare_types(&VOID, ty);
		if b != expected_result {
			failures.push(format!("void -> {} (should be {:?}): got {:?}", **ty, expected_result, b));
		}
	}
	assert!(failures.is_empty(), "failed cases:\n{}", failures.join("\n"));
}
