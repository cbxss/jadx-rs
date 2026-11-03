// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/AnonymousClassVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::field_replace_attr::{self, FieldReplaceAttr};
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::{RegisterArg, RegisterArgKey};
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::i_usage_info_node::IUsageInfoNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, BodyRef, ClassId, FieldId, FieldInfoId, InsnId, MethodId, MethodInfoId, SsaVarId};
use crate::java::util::LinkedHashMap;
use crate::java::{JList, JResult, JStr, JavaHash};

/// Java annotation on the class:
/// `@JadxVisitor(name = "AnonymousClassVisitor", desc = "Prepare anonymous class for inline",
/// runBefore = { ModVisitor.class, CodeShrinkVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { ModVisitor.class, CodeShrinkVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ModVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
	];
	JadxVisitor::new(JStr::from("AnonymousClassVisitor"), JStr::from("Prepare anonymous class for inline"))
		.with_run_before(RUN_BEFORE)
}

/// Java `public class AnonymousClassVisitor extends AbstractVisitor` (stateless; TYPES.tsv scope
/// `value`, identity equality: no `PartialEq`).
pub struct AnonymousClassVisitor;

crate::java_object!(AnonymousClassVisitor, "jadx.core.dex.visitors.AnonymousClassVisitor");

impl AnonymousClassVisitor {
	/// Implicit default constructor.
	pub fn new() -> AnonymousClassVisitor {
		AnonymousClassVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`
	/// (OVERLOADS.tsv: `visit_class_node`).
	pub fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		if cx.root.arenas.classes[cls].contains_i_jadx_attr_type(&a_type::ANONYMOUS_CLASS) {
			// The loop breaks right after the only call that mutates anything, and the class's
			// method list itself is never modified here: iterating a snapshot is equivalent.
			let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
			for mth in methods {
				if cx.root.arenas.methods[mth].contains_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR) {
					let mut mcx = cx.for_mth(mth);
					process_anonymous_constructor(&mut mcx, mth);
					break;
				}
			}
		}
		Ok(true)
	}
}

impl Default for AnonymousClassVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for AnonymousClassVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("AnonymousClassVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Java `visit(ClassNode)`: delegates to the inherent override above.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		AnonymousClassVisitor::visit_class_node(self, cx, cls)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// Java `Map<InsnArg, FieldNode>` built as a `LinkedHashMap` keyed by `RegisterArg.equals` /
/// `hashCode` (every key is a `RegisterArg` from `mth.getArgRegs()`). The value keeps the
/// first-inserted key instance (Java `put` keeps the original key object) and the field.
type ArgsMap = LinkedHashMap<ArgsMapKey, (ArgId, Option<FieldId>)>;

/// `RegisterArgKey` with Rust `Hash` (from Java `hashCode`, i.e. `regNum`), as required by the
/// `LinkedHashMap` shim. Consistent with the derived `Eq` (equal keys have equal regNum).
#[derive(Clone, Copy, PartialEq, Eq)]
struct ArgsMapKey(RegisterArgKey);

impl std::hash::Hash for ArgsMapKey {
	fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
		state.write_i32(self.0.java_hash());
	}
}

/// Java `private static void processAnonymousConstructor(MethodNode mth)`.
fn process_anonymous_constructor(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut used_insns: JList<InsnId> = JList::new();
	let args_map: ArgsMap = get_args_to_fields_mapping(cx, mth, &mut used_insns);
	if args_map.is_empty() {
		cx.root.arenas.methods[mth].add_a_flag(AFlag::NO_SKIP_ARGS);
	} else {
		for (_key, &(arg, field)) in args_map.iter() {
			let field: FieldId = match field {
				None => continue,
				Some(f) => f,
			};
			// Java keeps the InsnArg object alive in the attribute: pin its body.
			let epoch = cx.pin_body(mth);
			let attr: AttrRef<FieldReplaceAttr> =
				AttrRef::new(FieldReplaceAttr::new_insn_arg(BodyRef { mth, epoch, id: arg }));
			field_replace_attr::release_replaced(cx, field);
			cx.root.arenas.fields[field].add_attr_i_jadx_attribute(attr.upcast(|a| a as _));
			cx.root.arenas.fields[field].add_a_flag(AFlag::DONT_GENERATE);
			if InsnArg::is_register(cx, arg) {
				cx.body_mut().args[arg].typed.attr_node.add_a_flag(AFlag::SKIP_ARG);
				// Java `(RegisterArg) arg`: the key is always a RegisterArg (checked by isRegister).
				SkipMethodArgsAttr::skip_arg_method_node_register_arg(cx, mth, arg);
			}
		}
	}
	for used_insn in used_insns.iter().copied() {
		cx.body_mut().insns[used_insn].add_a_flag(AFlag::DONT_GENERATE);
	}
}

/// Java `private static Map<InsnArg, FieldNode> getArgsToFieldsMapping(MethodNode mth, List<InsnNode> usedInsns)`.
fn get_args_to_fields_mapping(cx: &mut Ctx<'_>, mth: MethodId, used_insns: &mut JList<InsnId>) -> ArgsMap {
	let call_mth: MethodInfoId = MethodNode::get_method_info(cx.root, mth);
	let cls: ClassId = MethodNode::get_parent_class(cx.root, mth);
	// Java holds the live list; it is not modified below, so a snapshot is equivalent.
	let arg_list: Vec<ArgId> = MethodNode::get_arg_regs(cx, mth).to_vec();
	let use_in_mth: MethodId = <MethodNode as IUsageInfoNode>::get_use_in(cx.root, mth)[0];
	let outer_cls: ClassId = MethodNode::get_parent_class(cx.root, use_in_mth);
	let mut start_arg: i32 = 0;
	if MethodInfo::get_args_count(cx.root, call_mth) != 0 && {
		let outer_cls_info = ClassNode::get_class_info(cx.root, outer_cls);
		let outer_type: ArgType = ClassInfo::get_type(cx.root, outer_cls_info).clone();
		MethodInfo::get_arguments_types(cx.root, call_mth)[0] == outer_type
	} {
		start_arg = 1;
	}
	let mut map: ArgsMap = LinkedHashMap::default();
	let args_count: i32 = arg_list.len() as i32;
	let mut i: i32 = start_arg;
	while i < args_count {
		let arg: ArgId = arg_list[i as usize];
		let use_insn: InsnId = match get_parent_insn_skip_move(cx, arg) {
			None => return LinkedHashMap::default(),
			Some(insn) => insn,
		};
		match InsnNode::get_type(cx, use_insn) {
			InsnType::IPUT => {
				// Java `(FieldInfo) ((IndexInsnNode) useInsn).getIndex()`
				if !matches!(cx.body().insns[use_insn].kind, InsnNodeKind::IndexInsnNode(..)) {
					panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
				}
				let field_info: FieldInfoId = match IndexInsnNode::get_index(cx, use_insn) {
					InsnIndex::Field(fi) => *fi,
					_ => panic!("ClassCastException: index cannot be cast to FieldInfo"),
				};
				let field_node: Option<FieldId> = ClassNode::search_field(cx.root, cls, field_info);
				match field_node {
					None => return LinkedHashMap::default(),
					Some(f) if !FieldNode::get_access_flags(cx.root, f).is_synthetic() => {
						return LinkedHashMap::default();
					}
					Some(_) => {}
				}
				// Java `map.put(arg, fieldNode)`: replaces the value, keeps the original key.
				let key = ArgsMapKey(RegisterArgKey::of(cx, arg));
				map.entry(key).and_modify(|v| v.1 = field_node).or_insert((arg, field_node));
				used_insns.add(use_insn);
			}

			InsnType::CONSTRUCTOR => {
				// Java `(ConstructorInsn) useInsn`
				if !matches!(cx.body().insns[use_insn].kind, InsnNodeKind::ConstructorInsn(..)) {
					panic!("ClassCastException: InsnNode cannot be cast to ConstructorInsn");
				}
				let super_constr: InsnId = use_insn;
				if !ConstructorInsn::is_super(cx, super_constr) {
					return LinkedHashMap::default();
				}
				used_insns.add(use_insn);
			}

			_ => return LinkedHashMap::default(),
		}
		i += 1;
	}
	map
}

/// Java `private static InsnNode getParentInsnSkipMove(RegisterArg arg)`.
fn get_parent_insn_skip_move(cx: &Ctx<'_>, arg: ArgId) -> Option<InsnId> {
	let s_var: SsaVarId = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
	if SSAVar::get_use_count(cx, s_var) != 1 {
		return None;
	}
	let use_arg: ArgId = SSAVar::get_use_list(cx, s_var)[0];
	let parent_insn: InsnId = match InsnArg::get_parent_insn(cx, use_arg) {
		None => return None,
		Some(p) => p,
	};
	if InsnNode::get_type(cx, parent_insn) == InsnType::MOVE {
		return get_parent_insn_skip_move(cx, InsnNode::get_result(cx, parent_insn).expect("NPE: parentInsn.getResult()"));
	}
	Some(parent_insn)
}
