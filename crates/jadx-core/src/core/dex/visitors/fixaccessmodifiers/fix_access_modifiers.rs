// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/fixaccessmodifiers/FixAccessModifiers.java

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_inline_attr::MethodInlineAttr;
use crate::core::dex::attributes::nodes::method_override_attr::MethodOverrideAttr;
use crate::core::dex::info::access_info::{AFType, AccessInfo};
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::fixaccessmodifiers::visibility_utils::VisibilityUtils;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, MethodId};
use crate::java::util::HashSet;
use crate::java::{JResult, JStr, JStrBuilder, JavaHash};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "FixAccessModifiers",
/// 		desc = "Change class and method access modifiers if needed",
/// 		runAfter = ModVisitor.class
/// )
/// public class FixAccessModifiers extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality).
pub struct FixAccessModifiers {
	/// Java `private VisibilityUtils visibilityUtils;` (OWNERSHIP.tsv `Option<VisibilityUtils>`:
	/// null until `init`).
	visibility_utils: Option<VisibilityUtils>,

	/// Java `private boolean respectAccessModifiers;`
	respect_access_modifiers: bool,
}

impl Default for FixAccessModifiers {
	fn default() -> Self {
		FixAccessModifiers::new()
	}
}

impl FixAccessModifiers {
	/// Implicit default constructor.
	pub fn new() -> FixAccessModifiers {
		FixAccessModifiers {
			visibility_utils: None,
			respect_access_modifiers: false,
		}
	}

	/// Java `@Override public void init(RootNode root)`.
	pub fn init(&mut self, root: &mut RootNode) {
		self.visibility_utils = Some(VisibilityUtils::new(root));
		self.respect_access_modifiers = root.get_args().is_respect_bytecode_acc_modifiers();
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`
	/// (OVERLOADS.tsv: `visit_class_node`).
	pub fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		if self.respect_access_modifiers {
			return Ok(true);
		}

		self.fix_class_visibility(cx.root, cls);
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if self.respect_access_modifiers || cx.root.arenas.methods[mth].contains_a_flag(AFlag::DONT_GENERATE) {
			return;
		}

		self.fix_method_visibility(cx.root, mth);
	}

	/// Java `private void fixClassVisibility(ClassNode cls)`.
	fn fix_class_visibility(&self, root: &mut RootNode, cls: ClassId) {
		let access_flags: AccessInfo = ClassNode::get_access_flags(root, cls);
		if ClassNode::is_top_class(root, cls) && access_flags.is_public() {
			return;
		}

		if ClassNode::is_top_class(root, cls) && (access_flags.is_private() || access_flags.is_protected()) {
			change_visibility(root, CodeNodeRef::Class(cls), access_flags::PUBLIC);
			return;
		}

		let visibility_utils = self.visibility_utils.as_ref().expect("NPE: visibilityUtils");

		// The callback changes access flags only, never the `useIn` list: a snapshot is equivalent.
		let use_in: Vec<ClassId> = ClassNode::get_use_in(root, cls).to_vec();
		for use_cls in use_in {
			visibility_utils.check_visibility(
				root,
				CodeNodeRef::Class(cls),
				CodeNodeRef::Class(use_cls),
				&mut |root: &mut RootNode, node: CodeNodeRef, vis_flag: i32| {
					change_visibility(root, node, vis_flag);
				},
			);
		}

		// Same as above: `useInMth` is not modified by the loop body.
		let use_in_mth: Vec<MethodId> = ClassNode::get_use_in_mth(root, cls).to_vec();
		for use_mth in use_in_mth {
			let inline_attr: Option<AttrRef<MethodInlineAttr>> =
				root.arenas.methods[use_mth].get::<MethodInlineAttr>(&a_type::METHOD_INLINE);
			let is_inline: bool = inline_attr.is_some() && !inline_attr.as_ref().unwrap().get_ref().not_needed();
			let is_candidate_for_inline: bool =
				root.arenas.methods[use_mth].contains_a_flag(AFlag::METHOD_CANDIDATE_FOR_INLINE);

			if is_inline || is_candidate_for_inline {
				// Java `Collectors.toSet()` -> `HashSet<ClassNode>` keyed by ClassNode.equals/hashCode
				// (both delegate to ClassInfo, i.e. its type); iterated in Java's HashSet order.
				let mut used_in_clss: HashSet<ClassNodeKey> = HashSet::new();
				let use_mth_use_in: Vec<MethodId> = MethodNode::get_use_in(root, use_mth).to_vec();
				for m in use_mth_use_in {
					let parent = MethodNode::get_parent_class(root, m);
					used_in_clss.add(ClassNodeKey::new(root, parent));
				}
				let used_in_clss: Vec<ClassId> = used_in_clss.iter().map(|k| k.cls).collect();

				for use_cls in used_in_clss {
					visibility_utils.check_visibility(
						root,
						CodeNodeRef::Class(cls),
						CodeNodeRef::Class(use_cls),
						&mut |root: &mut RootNode, node: CodeNodeRef, vis_flag: i32| {
							change_visibility(root, node, vis_flag);
						},
					);
				}
			}
		}
	}

	/// Java `private void fixMethodVisibility(MethodNode mth)`.
	fn fix_method_visibility(&self, root: &mut RootNode, mth: MethodId) {
		let access_flags: AccessInfo = MethodNode::get_access_flags(root, mth);
		let override_attr: Option<AttrRef<MethodOverrideAttr>> =
			root.arenas.methods[mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
		if override_attr.is_some() && !override_attr.as_ref().unwrap().get().get_override_list().is_empty() {
			// visibility can't be weaker
			let parent_md: MethodDetails = override_attr.as_ref().unwrap().get().get_override_list()[0].clone();
			let parent_acc_info: AccessInfo =
				AccessInfo::new(i_method_details::get_raw_access_flags(root, &parent_md), AFType::METHOD);
			if access_flags.is_visibility_weaker_than(&parent_acc_info) {
				change_visibility(root, CodeNodeRef::Method(mth), parent_acc_info.get_visibility().raw_value());
			}
		}

		let visibility_utils = self.visibility_utils.as_ref().expect("NPE: visibilityUtils");
		// The callback changes access flags only, never the `useIn` list: a snapshot is equivalent.
		let use_in: Vec<MethodId> = MethodNode::get_use_in(root, mth).to_vec();
		for use_mth in use_in {
			visibility_utils.check_visibility(
				root,
				CodeNodeRef::Method(mth),
				CodeNodeRef::Method(use_mth),
				&mut |root: &mut RootNode, node: CodeNodeRef, vis_flag: i32| {
					change_visibility(root, node, vis_flag);
				},
			);
		}
	}
}

/// Java `public static void changeVisibility(NotificationAttrNode node, int newVisFlag)`.
///
/// `NotificationAttrNode` implementors are `ClassNode`, `FieldNode` and `MethodNode` (TYPES.tsv);
/// the node is carried as `CodeNodeRef` and the cast `(NotificationAttrNode) node` is the match.
pub fn change_visibility(root: &mut RootNode, node: CodeNodeRef, new_vis_flag: i32) {
	let access_flags: AccessInfo = match node {
		CodeNodeRef::Class(id) => ClassNode::get_access_flags(root, id),
		CodeNodeRef::Method(id) => MethodNode::get_access_flags(root, id),
		CodeNodeRef::Field(id) => FieldNode::get_access_flags(root, id),
		_ => panic!("ClassCastException: node is not a NotificationAttrNode"),
	};
	let new_acc_flags: AccessInfo = access_flags.change_visibility(new_vis_flag);
	// Java `newAccFlags != accessFlags`: reference identity. PORTING.md 31 a M5: `AccessInfo` is a
	// value now; `changeVisibility` returned `this` exactly when `change_visibility_returns_this`.
	if !access_flags.change_visibility_returns_this(new_vis_flag) {
		let mut msg = JStrBuilder::new();
		msg.append_str("Access modifiers changed from: ");
		msg.append(&access_flags.visibility_name());
		let comment: JStr = msg.build();
		match node {
			CodeNodeRef::Class(id) => {
				ClassNode::set_access_flags(root, id, new_acc_flags);
				root.arenas.classes[id].notification_attr_node.add_info_comment(comment);
			}
			CodeNodeRef::Method(id) => {
				MethodNode::set_access_flags(root, id, new_acc_flags);
				root.arenas.methods[id].notification_attr_node.add_info_comment(comment);
			}
			CodeNodeRef::Field(id) => {
				FieldNode::set_access_flags(root, id, new_acc_flags);
				root.arenas.fields[id].notification_attr_node.add_info_comment(comment);
			}
			_ => panic!("ClassCastException: node is not a NotificationAttrNode"),
		}
	}
}

impl crate::java::JavaObject for FixAccessModifiers {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.fixaccessmodifiers.FixAccessModifiers"
	}
}

impl IDexTreeVisitor for FixAccessModifiers {
	/// Inherited `AbstractVisitor.getName()`: `getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("FixAccessModifiers")
	}

	/// Java `init(RootNode)` override (declared without `throws`).
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		FixAccessModifiers::init(self, root);
		Ok(())
	}

	/// Java `visit(ClassNode)` override: delegates to the inherent method.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		FixAccessModifiers::visit_class_node(self, cx, cls)
	}

	/// Java `visit(MethodNode)` override (declared without `throws`).
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		FixAccessModifiers::visit_method_node(self, cx, mth);
		Ok(())
	}
}

/// Java `ClassNode.equals`/`hashCode` as a `HashSet` key: both delegate to `ClassInfo`, whose
/// `equals`/`hashCode` read only its (immutable) `type`. `cls` is the first-inserted node, which a
/// Java `HashSet` keeps; it does not take part in equality.
struct ClassNodeKey {
	type_: ArgType,
	cls: ClassId,
}

impl ClassNodeKey {
	fn new(root: &RootNode, cls: ClassId) -> ClassNodeKey {
		ClassNodeKey {
			type_: ClassInfo::get_type(root, ClassNode::get_class_info(root, cls)).clone(),
			cls,
		}
	}
}

impl PartialEq for ClassNodeKey {
	fn eq(&self, other: &Self) -> bool {
		self.type_ == other.type_
	}
}

impl Eq for ClassNodeKey {}

impl JavaHash for ClassNodeKey {
	fn java_hash(&self) -> i32 {
		self.type_.java_hash()
	}
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { ModVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ModVisitor"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("FixAccessModifiers"), JStr::from("Change class and method access modifiers if needed"))
		.with_run_after(RUN_AFTER)
}
