// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/fixaccessmodifiers/VisibilityUtils.java

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_code_node::ICodeNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::ClassId;
use crate::jthrow;

/// Java `class VisibilityUtils` (package-private).
///
/// Value class (TYPES.tsv scope `value`, identity equality). The Java field `private final RootNode
/// root` is `/*&RootNode param*/` in OWNERSHIP.tsv: it is not stored; every member that read
/// `this.root` receives the root as a parameter instead.
///
/// `ICodeNode` values (`ClassNode`, `MethodNode`, `FieldNode`) are carried as `CodeNodeRef` (the
/// closed-sum enum of `ICodeNodeRef`, which `ICodeNode` extends); the `ICodeNode` trait members are
/// reached by dispatching on the variant.
pub(crate) struct VisibilityUtils;

impl VisibilityUtils {
	/// Java `VisibilityUtils(RootNode rootNode)`: `this.root = rootNode;`.
	pub(crate) fn new(_root_node: &RootNode) -> VisibilityUtils {
		// JAVA: this.root = rootNode; -- root is passed explicitly (OWNERSHIP.tsv `/*&RootNode param*/`)
		VisibilityUtils
	}

	/// Java `void checkVisibility(ICodeNode targetNode, ICodeNode callerNode,
	/// OnBadVisibilityCallback callback)`.
	///
	/// `root` is `&mut` because the callback (in `FixAccessModifiers`) changes access flags of the
	/// nodes while the visit is in progress.
	pub(crate) fn check_visibility(
		&self,
		root: &mut RootNode,
		target_node: CodeNodeRef,
		caller_node: CodeNodeRef,
		callback: &mut dyn OnBadVisibilityCallback,
	) {
		let target_cls: ClassId = match target_node {
			CodeNodeRef::Class(cls) => cls,
			_ => code_node_get_declaring_class(root, &target_node)
				.expect("NPE: targetNode.getDeclaringClass()"),
		};

		let caller_cls: ClassId = match caller_node {
			CodeNodeRef::Class(cls) => cls,
			_ => code_node_get_declaring_class(root, &caller_node)
				.expect("NPE: callerNode.getDeclaringClass()"),
		};

		if ClassNode::java_equals(root, target_cls, caller_cls) || in_same_top_class(root, target_cls, caller_cls) {
			return;
		}

		if in_same_pkg(root, target_cls, caller_cls) {
			visit_declaring_nodes(root, target_node, &mut |root: &mut RootNode, node: CodeNodeRef| {
				if code_node_get_access_flags(root, &node)
					.expect("NPE: node.getAccessFlags()")
					.is_private()
				{
					callback.on_bad_visibility(root, node, 0); // PACKAGE_PRIVATE
				}
			});
		} else {
			visit_declaring_nodes(root, target_node, &mut |root: &mut RootNode, node: CodeNodeRef| {
				let node_vis_flags: AccessInfo = code_node_get_access_flags(root, &node)
					.expect("NPE: node.getAccessFlags()")
					.get_visibility();
				if node_vis_flags.is_public() {
					return;
				}

				if node_vis_flags.is_private() || node_vis_flags.is_package_private() {
					let node_declaring_cls: Option<ClassId> = code_node_get_declaring_class(root, &node);
					let expected_vis_flag: i32 = if node_declaring_cls.is_some()
						&& self.is_super_type(root, caller_cls, node_declaring_cls.unwrap())
					{
						access_flags::PROTECTED
					} else {
						access_flags::PUBLIC
					};

					callback.on_bad_visibility(root, node, expected_vis_flag);
				} else if node_vis_flags.is_protected() {
					let node_declaring_cls: Option<ClassId> = code_node_get_declaring_class(root, &node);
					if node_declaring_cls.is_none() || !self.is_super_type(root, caller_cls, node_declaring_cls.unwrap()) {
						callback.on_bad_visibility(root, node, access_flags::PUBLIC);
					}
				} else {
					jthrow!(JADX_RUNTIME_EXCEPTION, "{} is not supported", node_vis_flags.to_jstring());
				}
			});
		}
	}

	/// Java `private boolean isSuperType(ClassNode cls, ClassNode superCls)`.
	fn is_super_type(&self, root: &RootNode, cls: ClassId, super_cls: ClassId) -> bool {
		// JAVA: root.getClsp().getSuperTypes(cls.getRawName()).stream().anyMatch(x -> x.equals(superCls.getRawName()))
		// is isImplements(cls.getRawName(), superCls.getRawName()).
		root.get_clsp().is_implements(&ClassNode::get_raw_name(root, cls), &ClassNode::get_raw_name(root, super_cls))
	}
}

/// Java `private static void visitDeclaringNodes(ICodeNode targetNode, Consumer<ICodeNode> action)`.
///
/// The action receives the root so it can mutate nodes (through the callback) between steps;
/// `currentNode.getDeclaringClass()` is read after the action, as in Java.
fn visit_declaring_nodes(
	root: &mut RootNode,
	target_node: CodeNodeRef,
	action: &mut dyn FnMut(&mut RootNode, CodeNodeRef),
) {
	let mut current_node: Option<CodeNodeRef> = Some(target_node);
	loop {
		let node = current_node.expect("NPE: currentNode");
		action(root, node.clone());
		current_node = code_node_get_declaring_class(root, &node).map(CodeNodeRef::Class);
		if current_node.is_none() {
			break;
		}
	}
}

/// Java `private static boolean inSamePkg(ClassNode cls1, ClassNode cls2)`.
fn in_same_pkg(root: &RootNode, cls1: ClassId, cls2: ClassId) -> bool {
	PackageNode::java_equals(
		root,
		ClassNode::get_package_node(root, cls1),
		ClassNode::get_package_node(root, cls2),
	)
}

/// Java `private static boolean inSameTopClass(ClassNode cls1, ClassNode cls2)`.
fn in_same_top_class(root: &RootNode, cls1: ClassId, cls2: ClassId) -> bool {
	ClassNode::java_equals(
		root,
		ClassNode::get_top_parent_class(root, cls1),
		ClassNode::get_top_parent_class(root, cls2),
	)
}

/// Java `ICodeNode.getDeclaringClass()` dispatched over the `ICodeNode` implementors.
fn code_node_get_declaring_class(root: &RootNode, node: &CodeNodeRef) -> Option<ClassId> {
	match node {
		CodeNodeRef::Class(id) => <ClassNode as ICodeNode>::get_declaring_class(root, *id),
		CodeNodeRef::Method(id) => <MethodNode as ICodeNode>::get_declaring_class(root, *id),
		CodeNodeRef::Field(id) => <FieldNode as ICodeNode>::get_declaring_class(root, *id),
		_ => panic!("ClassCastException: node is not an ICodeNode"),
	}
}

/// Java `ICodeNode.getAccessFlags()` dispatched over the `ICodeNode` implementors.
fn code_node_get_access_flags(root: &RootNode, node: &CodeNodeRef) -> Option<AccessInfo> {
	match node {
		CodeNodeRef::Class(id) => <ClassNode as ICodeNode>::get_access_flags(root, *id),
		CodeNodeRef::Method(id) => <MethodNode as ICodeNode>::get_access_flags(root, *id),
		CodeNodeRef::Field(id) => <FieldNode as ICodeNode>::get_access_flags(root, *id),
		_ => panic!("ClassCastException: node is not an ICodeNode"),
	}
}

/// Java `interface OnBadVisibilityCallback` (functional interface, implemented by a lambda in
/// `FixAccessModifiers`). The root is passed so the implementation can change access flags.
pub(crate) trait OnBadVisibilityCallback {
	fn on_bad_visibility(&mut self, root: &mut RootNode, node: CodeNodeRef, expected_vis_flag: i32);
}

impl<F: FnMut(&mut RootNode, CodeNodeRef, i32)> OnBadVisibilityCallback for F {
	fn on_bad_visibility(&mut self, root: &mut RootNode, node: CodeNodeRef, expected_vis_flag: i32) {
		self(root, node, expected_vis_flag)
	}
}
