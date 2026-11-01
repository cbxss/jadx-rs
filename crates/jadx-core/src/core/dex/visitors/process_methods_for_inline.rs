// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ProcessMethodsForInline.java

use crate::core::consts::DEBUG_USAGE;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::{JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "ProcessMethodsForInline", desc = "Mark methods for future inline",
/// runAfter = { UsageInfoVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { UsageInfoVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.usage.UsageInfoVisitor"),
	];
	JadxVisitor::new(JStr::from("ProcessMethodsForInline"), JStr::from("Mark methods for future inline"))
		.with_run_after(RUN_AFTER)
}

/// Java `public class ProcessMethodsForInline extends AbstractVisitor`.
///
/// Value class (TYPES.tsv scope `value`, identity equality). One field: `inlineMethods`.
pub struct ProcessMethodsForInline {
	/// Java `private boolean inlineMethods;` (default `false` until `init`).
	inline_methods: bool,
}

impl ProcessMethodsForInline {
	/// Implicit default constructor (`inlineMethods` keeps Java's default `false`).
	pub fn new() -> ProcessMethodsForInline {
		ProcessMethodsForInline { inline_methods: false }
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`
	/// (OVERLOADS.tsv: `visit_class_node`).
	pub fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		if !self.inline_methods {
			return Ok(false);
		}
		// Snapshot of the ID list: the loop body mutates flags and dependencies, never `cls.methods`.
		let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
		for mth in methods {
			if can_inline(cx.root, mth) {
				cx.root.arenas.methods[mth].add_a_flag(AFlag::METHOD_CANDIDATE_FOR_INLINE);
				fix_class_dependencies(cx.root, mth);
			}
		}
		Ok(true)
	}
}

/// Java `Object.getClass()` for `ProcessMethodsForInline`.
impl crate::java::JavaObject for ProcessMethodsForInline {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.ProcessMethodsForInline"
	}
}

impl IDexTreeVisitor for ProcessMethodsForInline {
	/// Java `@Override public String getName()`: `"ProcessMethodsForInline"`.
	fn get_name(&self) -> JStr {
		JStr::from("ProcessMethodsForInline")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		self.inline_methods = root.get_args().is_inline_methods();
		Ok(())
	}

	/// Java `visit(ClassNode)` override: delegates to the inherent method.
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		ProcessMethodsForInline::visit_class_node(self, cx, cls)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// Java `private static boolean canInline(MethodNode mth)`.
fn can_inline(root: &RootNode, mth: MethodId) -> bool {
	if MethodNode::is_no_code(root, mth) || root.arenas.methods[mth].contains_a_flag(AFlag::DONT_GENERATE) {
		return false;
	}
	let access_flags: AccessInfo = MethodNode::get_access_flags(root, mth);
	let is_synthetic: bool = access_flags.is_synthetic() || MethodNode::get_name(root, mth).contains(&JStr::from("$"));
	is_synthetic && can_inline_method(root, mth, &access_flags)
}

/// Java `private static boolean canInlineMethod(MethodNode mth, AccessInfo accessFlags)`.
fn can_inline_method(root: &RootNode, mth: MethodId, access_flags: &AccessInfo) -> bool {
	if access_flags.is_static() {
		return true;
	}
	MethodNode::is_constructor(root, mth) && root.get_args().is_inline_anonymous_classes()
}

/// Java `private static void fixClassDependencies(MethodNode mth)`.
fn fix_class_dependencies(root: &mut RootNode, mth: MethodId) {
	let parent_class: ClassId = MethodNode::get_top_parent_class(root, mth);
	// Snapshot of the use-in list: the loop body changes class dependencies, not `mth.useIn`.
	let use_in: Vec<MethodId> = MethodNode::get_use_in(root, mth).to_vec();
	for use_in_mth in use_in {
		// remove possible cross dependency
		// to force class with inline method to be processed before its usage
		let use_top_cls: ClassId = MethodNode::get_top_parent_class(root, use_in_mth);
		if use_top_cls != parent_class {
			ClassNode::remove_dependency(root, parent_class, use_top_cls);
			ClassNode::add_codegen_dep(root, use_top_cls, parent_class);
			if DEBUG_USAGE {
				let mut msg = JStrBuilder::new();
				msg.append_str("Remove dependency: ");
				msg.append(&ClassNode::to_jstring(root, use_top_cls));
				msg.append_str(" to inline ");
				msg.append(&MethodNode::to_jstring(root, mth));
				ClassNode::add_debug_comment(root, parent_class, msg.build());

				let mut msg = JStrBuilder::new();
				msg.append_str("Add dependency: ");
				msg.append(&ClassNode::to_jstring(root, parent_class));
				msg.append_str(" to inline ");
				msg.append(&MethodNode::to_jstring(root, mth));
				ClassNode::add_debug_comment(root, use_top_cls, msg.build());
			}
		}
	}
}
