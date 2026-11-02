//! Port of jadx-core/src/test/java/jadx/core/utils/PassMergeTest.java

use std::any::Any;

use jadx_core::api::impl_::passes::decompile_pass_wrapper::DecompilePassWrapper;
use jadx_core::api::plugins::pass::impl_::ordered_jadx_pass_info::OrderedJadxPassInfo;
use jadx_core::api::plugins::pass::impl_::simple_jadx_pass_info::SimpleJadxPassInfo;
use jadx_core::api::plugins::pass::jadx_pass::JadxPass;
use jadx_core::api::plugins::pass::jadx_pass_info::{self, JadxPassInfo};
use jadx_core::api::plugins::pass::types::jadx_decompile_pass::{self, JadxDecompilePass};
use jadx_core::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::dex::visitors::abstract_visitor;
use jadx_core::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use jadx_core::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use jadx_core::core::utils::pass_merge::PassMerge;
use jadx_core::ir::context::Ctx;
use jadx_core::ir::{ClassId, MethodId, Shared};
use jadx_core::java::exceptions::{java_try, JResult};
use jadx_core::java::object::JavaObject;
use jadx_core::java::JStr;

fn s(v: &str) -> JStr {
	JStr::from(v)
}

/// Java `mockVisitor(name)`: anonymous `AbstractVisitor` overriding only `getName()`.
struct MockVisitor {
	name: JStr,
}

impl JavaObject for MockVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.utils.PassMergeTest$1"
	}
}

impl IDexTreeVisitor for MockVisitor {
	fn get_name(&self) -> JStr {
		self.name.clone()
	}

	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		abstract_visitor::visit_method_node(cx, mth)
	}
}

fn mock_visitor(name: &str) -> Shared<dyn IDexTreeVisitor> {
	Shared::new(MockVisitor { name: s(name) }).upcast(|a| a as _)
}

/// Java `mockPass(JadxPassInfo info)`: anonymous `JadxDecompilePass` returning `info`.
struct MockPass {
	info: Shared<dyn JadxPassInfo>,
}

fn pass_as_any<'a>(_: &'a (dyn JadxPass + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast never calls as_any")
}

impl JadxPass for MockPass {
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		self.info.clone()
	}

	fn get_pass_type(&self) -> JadxPassType {
		jadx_decompile_pass::TYPE.clone()
	}

	fn as_decompile_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxDecompilePass>> {
		this.downcast::<MockPass>(pass_as_any).map(|p| p.upcast(|a| a as _))
	}
}

impl JadxDecompilePass for MockPass {
	fn init(&mut self, _root: &mut RootNode) {}

	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> bool {
		false
	}

	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) {}
}

/// Java `mockPass(String name)`: `mockPass(new SimpleJadxPassInfo(name))`.
fn mock_pass(name: &str) -> Shared<dyn JadxPass> {
	mock_pass_info(Shared::new(SimpleJadxPassInfo::new_string(s(name))).upcast(|a| a as _))
}

fn mock_pass_info(info: Shared<dyn JadxPassInfo>) -> Shared<dyn JadxPass> {
	Shared::new(MockPass { info }).upcast(|a| a as _)
}

/// Java `mockPass(mockInfo(name).after(..)...before(..))`: `after`/`before` are applied in the
/// given order to `new OrderedJadxPassInfo(name, name)`.
fn mock_ordered(name: &str, configure: impl FnOnce(&mut OrderedJadxPassInfo)) -> Shared<dyn JadxPass> {
	let mut info = mock_info(name);
	configure(&mut info);
	mock_pass_info(Shared::new(info).upcast(|a| a as _))
}

/// Java `mockInfo(name)`: `new OrderedJadxPassInfo(name, name)`.
fn mock_info(name: &str) -> OrderedJadxPassInfo {
	OrderedJadxPassInfo::new_string_string(s(name), s(name))
}

/// Java `check(visitorNames, passes, result)`.
fn check(visitor_names: &[&str], passes: &[Shared<dyn JadxPass>], result: &[&str]) {
	let mut visitors: Vec<Shared<dyn IDexTreeVisitor>> = visitor_names.iter().map(|n| mock_visitor(n)).collect();
	PassMerge::new(&mut visitors).merge(Some(passes), |p| {
		// JAVA: new DecompilePassWrapper((JadxDecompilePass) p)
		let pass = p
			.get_ref()
			.as_decompile_pass(&p)
			.unwrap_or_else(|| panic!("ClassCastException: (JadxDecompilePass) p"));
		Shared::new(DecompilePassWrapper::new(pass)).upcast(|a| a as _)
	});
	let result_visitors: Vec<String> = visitors.iter().map(|v| v.get_ref().get_name().to_string()).collect();
	let expected: Vec<String> = result.iter().map(|r| r.to_string()).collect();
	assert_eq!(result_visitors, expected);
}

const BASE: &[&str] = &["a", "b", "c"];

/// Java: jadx.core.utils.PassMergeTest#testSimple
#[test]
fn test_simple() {
	check(BASE, &[mock_pass("x")], &["a", "b", "c", "x"]);
	check(
		BASE,
		&[mock_ordered("x", |i| {
			i.after(jadx_pass_info::START.clone());
		})],
		&["x", "a", "b", "c"],
	);
	check(
		BASE,
		&[mock_ordered("x", |i| {
			i.before(jadx_pass_info::END.clone());
		})],
		&["a", "b", "c", "x"],
	);
}

/// Java: jadx.core.utils.PassMergeTest#testSingle
#[test]
fn test_single() {
	check(BASE, &[mock_ordered("x", |i| {
		i.after(s("a"));
	})], &["a", "x", "b", "c"]);
	check(BASE, &[mock_ordered("x", |i| {
		i.before(s("c"));
	})], &["a", "b", "x", "c"]);
	check(BASE, &[mock_ordered("x", |i| {
		i.before(s("a"));
	})], &["x", "a", "b", "c"]);
	check(BASE, &[mock_ordered("x", |i| {
		i.after(s("c"));
	})], &["a", "b", "c", "x"]);
}

/// Java: jadx.core.utils.PassMergeTest#testMulti
#[test]
fn test_multi() {
	let x = mock_ordered("x", |i| {
		i.after(s("a"));
	});
	let y = mock_ordered("y", |i| {
		i.after(s("a"));
	});
	let z = mock_ordered("z", |i| {
		i.before(s("b"));
	});
	check(BASE, &[x, y, z], &["a", "y", "x", "z", "b", "c"]);
}

/// Java: jadx.core.utils.PassMergeTest#testMultiWithDeps
#[test]
fn test_multi_with_deps() {
	let x = mock_ordered("x", |i| {
		i.after(s("a"));
	});
	let y = mock_ordered("y", |i| {
		i.after(s("x"));
	});
	let z = mock_ordered("z", |i| {
		i.before(s("b")).after(s("y"));
	});
	check(BASE, &[x, y, z], &["a", "x", "y", "z", "b", "c"]);
}

/// Java: jadx.core.utils.PassMergeTest#testMultiWithDeps2
#[test]
fn test_multi_with_deps2() {
	let x = mock_ordered("x", |i| {
		i.before(s("y"));
	});
	let y = mock_ordered("y", |i| {
		i.before(s("b"));
	});
	let z = mock_ordered("z", |i| {
		i.after(s("y"));
	});
	check(BASE, &[x, y, z], &["a", "x", "y", "z", "b", "c"]);
}

/// Java: jadx.core.utils.PassMergeTest#testMultiWithDeps3
#[test]
fn test_multi_with_deps3() {
	let x = mock_ordered("x", |_| {});
	let y = mock_ordered("y", |i| {
		i.after(s("x")).before(s("b"));
	});
	check(BASE, &[x, y], &["a", "x", "y", "b", "c"]);
}

/// Java: jadx.core.utils.PassMergeTest#testLoop
#[test]
fn test_loop() {
	let x = mock_ordered("x", |i| {
		i.before(s("y"));
	});
	let y = mock_ordered("y", |i| {
		i.before(s("x"));
	});
	// Java: catchThrowable(() -> check(base, asList(x, y), emptyList()))
	//       assertThat(thrown).isInstanceOf(JadxRuntimeException.class)
	match java_try(|| {
		check(BASE, &[x, y], &[]);
		Ok(())
	}) {
		Ok(()) => panic!("Expecting actual not to be null (no throwable caught)"),
		Err(e) => assert!(e.is_instance_of(&JADX_RUNTIME_EXCEPTION), "unexpected exception type: {e}"),
	}
}
