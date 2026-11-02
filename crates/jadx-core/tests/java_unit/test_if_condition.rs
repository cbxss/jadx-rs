//! Port of jadx-core/src/test/java/jadx/tests/functional/TestIfCondition.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::instructions::args::arg_type::INT;
use jadx_core::core::dex::instructions::args::insn_arg::{self, InsnArg};
use jadx_core::core::dex::instructions::args::literal_arg;
use jadx_core::core::dex::instructions::if_node::IfNode;
use jadx_core::core::dex::instructions::if_op::IfOp;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::dex::regions::conditions::compare::Compare;
use jadx_core::core::dex::regions::conditions::if_condition::{self, merge, not, simplify, IfCondition, Mode};
use jadx_core::ir::arena::Arena;
use jadx_core::ir::context::{Ctx, MethodBody, Unit};
use jadx_core::ir::{ArgId, ClassId, CondId, Epoch, MethodId, UnitId};
use jadx_core::java::util::LinkedHashMap;

/// Java objects of these tests live on the heap with no owning method; here they need a method
/// body arena, so each test runs in a standalone body of a dummy method.
#[allow(deprecated)]
fn with_cx(f: impl FnOnce(&mut Ctx<'_>)) {
	let mut root = RootNode::new_jadx_args(JadxArgs::new());
	let mth = MethodId(0);
	let mut bodies = LinkedHashMap::default();
	bodies.insert(mth, Some(Box::new(MethodBody::new(Epoch(0)))));
	let mut unit = Unit {
		id: UnitId(0),
		top: ClassId(0),
		bodies,
		code_vars: Arena::new(),
		retired: Default::default(),
	};
	let mut cx = Ctx::new(&mut root, &mut unit, Some(mth));
	f(&mut cx);
}

/// AssertJ `assertThat(IfCondition).isEqualTo(expected)`: `actual.equals(expected)`.
fn assert_cond_eq(cx: &Ctx<'_>, actual: CondId, expected: CondId) {
	assert!(
		IfCondition::java_equals(cx, actual, expected),
		"expected: {} but was: {}",
		IfCondition::to_jstring(cx, expected),
		IfCondition::to_jstring(cx, actual)
	);
}

/// AssertJ `assertThat(InsnArg).isEqualTo(expected)`: `actual.equals(expected)`.
fn assert_arg_eq(cx: &Ctx<'_>, actual: ArgId, expected: ArgId) {
	assert!(
		InsnArg::java_equals(cx, actual, expected),
		"expected: {} but was: {}",
		InsnArg::to_jstring(cx, expected),
		InsnArg::to_jstring(cx, actual)
	);
}

fn make_condition(cx: &mut Ctx<'_>, op: IfOp, a: ArgId, b: ArgId) -> CondId {
	let insn = IfNode::new_if_op_int_insn_arg_insn_arg(cx, op, -1, a, b);
	if_condition::from_if_node(cx, insn)
}

fn make_simple_condition(cx: &mut Ctx<'_>) -> CondId {
	let a = mock_arg(cx);
	let b = literal_arg::lit_true(cx);
	make_condition(cx, IfOp::EQ, a, b)
}

fn make_neg_condition(cx: &mut Ctx<'_>) -> CondId {
	let a = mock_arg(cx);
	let b = literal_arg::lit_true(cx);
	make_condition(cx, IfOp::NE, a, b)
}

fn mock_arg(cx: &mut Ctx<'_>) -> ArgId {
	insn_arg::reg_int_arg_type(cx, 0, Some(INT.clone()))
}

/// Java: jadx.tests.functional.TestIfCondition#testNormalize
#[test]
fn test_normalize() {
	with_cx(|cx| {
		// 'a != false' => 'a == true'
		let a = mock_arg(cx);
		let lit_false = literal_arg::lit_false(cx);
		let c = make_condition(cx, IfOp::NE, a, lit_false);
		let simp = simplify(cx, c);

		assert_eq!(IfCondition::get_mode(cx, simp), Mode::COMPARE);
		let compare = IfCondition::get_compare(cx, simp).expect("compare");
		let compare_a = Compare::get_a(cx, compare);
		assert_arg_eq(cx, compare_a, a);
		let compare_b = Compare::get_b(cx, compare);
		let lit_true = literal_arg::lit_true(cx);
		assert_arg_eq(cx, compare_b, lit_true);
	});
}

/// Java: jadx.tests.functional.TestIfCondition#testMerge
#[test]
fn test_merge() {
	with_cx(|cx| {
		let a = make_simple_condition(cx);
		let b = make_simple_condition(cx);
		let c = merge(cx, Mode::OR, a, b);

		assert_eq!(IfCondition::get_mode(cx, c), Mode::OR);
		assert_cond_eq(cx, IfCondition::first(cx, c), a);
		assert_cond_eq(cx, IfCondition::second(cx, c), b);
	});
}

/// Java: jadx.tests.functional.TestIfCondition#testSimplifyNot
#[test]
fn test_simplify_not() {
	with_cx(|cx| {
		// !(!a) => a
		let s = make_simple_condition(cx);
		let n = not(cx, s);
		let a = not(cx, n);
		let simp = simplify(cx, a);
		assert_cond_eq(cx, simp, a);
	});
}

/// Java: jadx.tests.functional.TestIfCondition#testSimplifyNot2
#[test]
fn test_simplify_not2() {
	with_cx(|cx| {
		// !(!a) => a
		let n = make_neg_condition(cx);
		let a = not(cx, n);
		let simp = simplify(cx, a);
		assert_cond_eq(cx, simp, a);
	});
}

/// Java: jadx.tests.functional.TestIfCondition#testSimplify
#[test]
fn test_simplify() {
	with_cx(|cx| {
		// '!(!a || !b)' => 'a && b'
		let a = make_simple_condition(cx);
		let b = make_simple_condition(cx);
		let not_a = not(cx, a);
		let not_b = not(cx, b);
		let or = merge(cx, Mode::OR, not_a, not_b);
		let c = not(cx, or);
		let simp = simplify(cx, c);

		assert_eq!(IfCondition::get_mode(cx, simp), Mode::AND);
		assert_cond_eq(cx, IfCondition::first(cx, simp), a);
		assert_cond_eq(cx, IfCondition::second(cx, simp), b);
	});
}

/// Java: jadx.tests.functional.TestIfCondition#testSimplify2
#[test]
fn test_simplify2() {
	with_cx(|cx| {
		// '(!a || !b) && !c' => '!((a && b) || c)'
		let a = make_simple_condition(cx);
		let b = make_simple_condition(cx);
		let c = make_simple_condition(cx);
		let not_a = not(cx, a);
		let not_b = not(cx, b);
		let or = merge(cx, Mode::OR, not_a, not_b);
		let not_c = not(cx, c);
		let cond = merge(cx, Mode::AND, or, not_c);
		let simp = simplify(cx, cond);

		assert_eq!(IfCondition::get_mode(cx, simp), Mode::NOT);
		let f = IfCondition::first(cx, simp);
		assert_eq!(IfCondition::get_mode(cx, f), Mode::OR);
		let ff = IfCondition::first(cx, f);
		assert_eq!(IfCondition::get_mode(cx, ff), Mode::AND);
		assert_cond_eq(cx, IfCondition::first(cx, ff), a);
		assert_cond_eq(cx, IfCondition::second(cx, ff), b);
		assert_cond_eq(cx, IfCondition::second(cx, f), c);
	});
}
