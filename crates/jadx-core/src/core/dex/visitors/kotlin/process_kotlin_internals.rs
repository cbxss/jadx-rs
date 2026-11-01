// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/kotlin/ProcessKotlinInternals.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

use crate::api::jadx_args::UseKotlinMethodsForVarNames;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, ClassInfoId, InsnId, MethodId, MethodInfoId};
use crate::java::exceptions::{java_try, EXCEPTION};
use crate::java::util::HashSet;
use crate::java::{JavaHash, JList, JResult, JStr};

/// Java `@JadxVisitor(name = "ProcessKotlinInternals", desc = "Use variable names from Kotlin
/// intrinsic1 methods", runAfter = {InitCodeVariables.class, DebugInfoApplyVisitor.class},
/// runBefore = {CodeRenameVisitor.class})`. `runAfter`/`runBefore` have no Rust representation yet
/// (see `jadx_visitor.rs`), so only `name` and `desc` are carried. Java reads them only in
/// JadxVisitorsOrderTest; `jadx_visitor.rs` needs `run_after`/`run_before` before that test is ported.
pub fn jadx_visitor() -> JadxVisitor {
	JadxVisitor::new(
		JStr::from("ProcessKotlinInternals"),
		JStr::from("Use variable names from Kotlin intrinsic1 methods"),
	)
}

const KOTLIN_INTERNAL_PKG: &str = "kotlin.jvm.internal.";
const KOTLIN_INTRINSICS_CLS_SHORT_NAME: &str = "Intrinsics";
/// Java `KOTLIN_INTERNAL_PKG + KOTLIN_INTRINSICS_CLS_SHORT_NAME`.
const KOTLIN_INTRINSICS_CLS: &str = "kotlin.jvm.internal.Intrinsics";
const KOTLIN_VARNAME_SOURCE_MTH1: &str = "(Ljava/lang/Object;Ljava/lang/String;)V";
const KOTLIN_VARNAME_SOURCE_MTH2: &str = "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;)V";

/// Set key for `Set<MethodInfo>`: equality is the interned ID (matches Java `MethodInfo.equals`
/// since `InfoStorage` dedups by it); hash is Java's cached `MethodInfo.hashCode()`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct MethodInfoHashKey {
	id: MethodInfoId,
	hash: i32,
}

impl MethodInfoHashKey {
	fn new(root: &RootNode, id: MethodInfoId) -> MethodInfoHashKey {
		MethodInfoHashKey { id, hash: MethodInfo::java_hash(root, id) }
	}
}

impl JavaHash for MethodInfoHashKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Java `public class ProcessKotlinInternals extends AbstractVisitor`.
pub struct ProcessKotlinInternals {
	kotlin_intrinsics_cls: Option<ClassInfoId>,
	/// Java `Set<MethodInfo>` (a `HashSet`): lookup and `size()` only, never iterated.
	/// `MethodInfo` is interned (`InfoStorage`), so ID equality matches Java `equals`.
	/// OWNERSHIP.tsv: `Option<java_util::HashSet<MethodInfoId>>`; keyed by `MethodInfoHashKey`
	/// because `MethodInfo.hashCode()` needs the root arena (no `JavaHash for MethodInfoId`).
	kotlin_var_name_source_methods: Option<HashSet<MethodInfoHashKey>>,
	hide_insns: bool,
}

impl Default for ProcessKotlinInternals {
	fn default() -> Self {
		Self::new()
	}
}

impl ProcessKotlinInternals {
	/// Java implicit default constructor.
	pub fn new() -> ProcessKotlinInternals {
		ProcessKotlinInternals { kotlin_intrinsics_cls: None, kotlin_var_name_source_methods: None, hide_insns: false }
	}

	/// Java `AbstractVisitor.toString()`: `return getName();`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	pub fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let kotlin_cls = search_kotlin_intrinsics_class(root);
		if let Some(kotlin_cls) = kotlin_cls {
			self.kotlin_intrinsics_cls = Some(ClassNode::get_class_info(root, kotlin_cls));
			self.kotlin_var_name_source_methods = Some(self.collect_methods(root, kotlin_cls));
			tracing::debug!(
				"Kotlin Intrinsics class: {}, methods: {}",
				ClassNode::to_jstring(root, kotlin_cls),
				self.kotlin_var_name_source_methods.as_ref().expect("NPE: kotlinVarNameSourceMethods").len()
			);
		} else {
			self.kotlin_intrinsics_cls = None;
			tracing::debug!("Kotlin Intrinsics class not found");
		}
		self.hide_insns =
			root.get_args().get_use_kotlin_methods_for_var_names() == UseKotlinMethodsForVarNames::APPLY_AND_HIDE;
		Ok(())
	}

	pub fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		if self.kotlin_intrinsics_cls.is_none() {
			return false;
		}
		// JAVA: for-each over cls.getMethods(); processMth does not modify the list.
		let methods: Vec<MethodId> = ClassNode::get_methods(&*cx.root, cls).to_vec();
		for mth in methods {
			self.process_mth(&mut cx.for_mth(mth), mth);
		}
		true
	}

	fn process_mth(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(&*cx.root, mth)
			|| cx.root.arenas.methods[mth].contains_i_jadx_attr_type(&a_type::JADX_ERROR)
		{
			return;
		}
		// JAVA: for-each over mth.getBasicBlocks() / block.getInstructions(); processInvoke only
		// replaces insn arguments, never the block or instruction lists.
		let blocks: Vec<BlockId> =
			MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null").to_vec();
		for block in blocks {
			let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
			for insn in insns {
				if InsnNode::get_type(cx, insn) == InsnType::INVOKE {
					match java_try(|| {
						self.process_invoke(cx, mth, insn);
						Ok(())
					}) {
						Ok(()) => {}
						Err(e) if e.is_instance_of(&EXCEPTION) => {
							MethodNode::add_warn_comment_string_throwable(
								cx.root,
								mth,
								JStr::from("Failed to extract var names"),
								e,
							);
						}
						// not an Exception (an Error): propagate. `processMth` is void and the closure only
						// returns `Ok`, so a checked throwable cannot reach this arm.
						Err(e) => {
							let _: () = e.rethrow().expect("checked throwable escaped catch (Exception)");
						}
					}
				}
			}
		}
	}

	fn process_invoke(&self, cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) {
		let args_count = InsnNode::get_args_count(cx, insn);
		if args_count < 2 {
			return;
		}
		let invoke_mth: MethodInfoId = InvokeNode::get_call_mth(cx, insn);
		if !self
			.kotlin_var_name_source_methods
			.as_ref()
			.expect("NPE: kotlinVarNameSourceMethods is null")
			.contains(&MethodInfoHashKey::new(&*cx.root, invoke_mth))
		{
			return;
		}
		let first_arg: ArgId = InsnNode::get_arg(cx, insn, 0);
		if !InsnArg::is_register(cx, first_arg) {
			return;
		}
		let var_arg: ArgId = first_arg;
		let mut renamed = false;
		if args_count == 2 {
			let str = self.get_const_string(cx, mth, insn, 1);
			if let Some(str) = str {
				renamed = self.check_and_rename(cx, var_arg, &str);
			}
		} else if args_count == 3 {
			// TODO: use second arg for rename class
			let str = self.get_const_string(cx, mth, insn, 2);
			if let Some(str) = str {
				renamed = self.check_and_rename(cx, var_arg, &str);
			}
		}
		if renamed && self.hide_insns {
			cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
		}
	}

	fn check_and_rename(&self, cx: &mut Ctx<'_>, arg: ArgId, str: &JStr) -> bool {
		let name = self.trim_name(str);
		if name_mapper::is_valid_and_printable(&name) {
			let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: RegisterArg.sVar is null");
			let code_var = SSAVar::get_code_var(cx, s_var);
			CodeVar::set_name(cx, code_var, Some(name));
			return true;
		}
		false
	}

	fn get_const_string(&self, cx: &mut Ctx<'_>, _mth: MethodId, insn: InsnId, arg: i32) -> Option<JStr> {
		let str_arg: ArgId = InsnNode::get_arg(cx, insn, arg);
		if !InsnArg::is_insn_wrap(cx, str_arg) {
			return None;
		}
		let const_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, str_arg);
		let insn_type = InsnNode::get_type(cx, const_insn);
		if insn_type == InsnType::CONST_STR {
			return Some(ConstStringNode::get_string(cx, const_insn));
		}
		if insn_type == InsnType::SGET {
			// revert const field inline :(
			let field_info = match IndexInsnNode::get_index(cx, const_insn) {
				InsnIndex::Field(f) => *f,
				_ => panic!("ClassCastException: IndexInsnNode index is not a FieldInfo"),
			};
			// Java `mth.root()` is the same RootNode as `cx.root`.
			let field_node = cx.root.resolve_field(field_info);
			if let Some(field_node) = field_node {
				let const_value = cx.root.arenas.fields[field_node]
					.get::<EncodedValue>(&jadx_attr_type::CONSTANT_VALUE)
					.expect("NPE: FieldNode.get(CONSTANT_VALUE) is null");
				let str: JStr = match const_value.get().get_value() {
					// Java holds both ENCODED_STRING and ENCODED_TYPE values as java.lang.String, so the
					// `(String)` cast succeeds for either.
					EncodedVal::String(s) | EncodedVal::Type(s) => s.clone(),
					// NOTE: this todo runs inside processMth's `catch (Exception)` and would surface as a
					// "Failed to extract var names" warning instead of a visible failure. OWNERSHIP already
					// overrides `ConstStringNode.str` to `Option<JStr>` for this site; once
					// const_string_node.rs adopts it this arm becomes
					// `ConstStringNode::new(cx, None)` + replace_arg + `return None`.
					EncodedVal::Null => todo!(
						"ProcessKotlinInternals.java:166: (String) null constant value; const_string_node.rs has not adopted the OWNERSHIP override ConstStringNode.str: Option<JStr>"
					),
					_ => panic!("ClassCastException: constant value is not a java.lang.String"),
				};
				let const_str_insn = ConstStringNode::new(cx, str.clone());
				let new_arg = insn_arg::wrap_arg(cx, const_str_insn);
				InsnNode::replace_arg(cx, insn, str_arg, new_arg);
				return Some(str);
			}
		}
		None
	}

	fn trim_name(&self, str: &JStr) -> JStr {
		if str.starts_with(&JStr::from("$this$")) {
			return str.substring_from(6);
		}
		if str.starts_with(&JStr::from("$")) {
			return str.substring_from(1);
		}
		str.clone()
	}

	fn collect_methods(&self, root: &RootNode, kotlin_cls: ClassId) -> HashSet<MethodInfoHashKey> {
		let mut set: HashSet<MethodInfoHashKey> = HashSet::new();
		let mth1 = JStr::from(KOTLIN_VARNAME_SOURCE_MTH1);
		let mth2 = JStr::from(KOTLIN_VARNAME_SOURCE_MTH2);
		for &mth in ClassNode::get_methods(root, kotlin_cls) {
			if !MethodNode::get_access_flags(root, mth).is_static() {
				continue;
			}
			let short_id = MethodInfo::get_short_id(root, MethodNode::get_method_info(root, mth));
			if short_id.ends_with(&mth1) || short_id.ends_with(&mth2) {
				set.add(MethodInfoHashKey::new(root, MethodNode::get_method_info(root, mth)));
			}
		}
		set
	}
}

impl crate::java::JavaObject for ProcessKotlinInternals {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.kotlin.ProcessKotlinInternals"
	}
}

impl IDexTreeVisitor for ProcessKotlinInternals {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ProcessKotlinInternals")
	}

	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		ProcessKotlinInternals::init(self, root)
	}

	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		Ok(ProcessKotlinInternals::visit_class_node(self, cx, cls))
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		Ok(())
	}
}

/// `&mut RootNode`: Java `resolveClass(String)` interns a `ClassInfo` in `InfoStorage`.
fn search_kotlin_intrinsics_class(root: &mut RootNode) -> Option<ClassId> {
	let kotlin_cls = root.resolve_class_string(&JStr::from(KOTLIN_INTRINSICS_CLS));
	if let Some(kotlin_cls) = kotlin_cls {
		return Some(kotlin_cls);
	}
	let mut candidates: JList<ClassId> = JList::new();
	let root: &RootNode = &*root;
	for &cls in root.get_classes().iter() {
		if is_kotlin_intrinsics_class(root, cls) {
			candidates.add(cls);
		}
	}
	utils::get_one_list(Some(&candidates[..])).copied()
}

fn is_kotlin_intrinsics_class(root: &RootNode, cls: ClassId) -> bool {
	let cls_info: ClassInfoId = ClassNode::get_class_info(root, cls);
	if ClassInfo::get_alias_short_name(root, cls_info) == JStr::from(KOTLIN_INTRINSICS_CLS_SHORT_NAME)
		&& ClassInfo::get_alias_full_name(root, cls_info) == JStr::from(KOTLIN_INTRINSICS_CLS)
	{
		return true;
	}
	if !ClassInfo::get_full_name(root, cls_info).starts_with(&JStr::from(KOTLIN_INTERNAL_PKG)) {
		return false;
	}
	let methods = ClassNode::get_methods(root, cls);
	if methods.len() < 5 {
		return false;
	}
	let mth1 = JStr::from(KOTLIN_VARNAME_SOURCE_MTH1);
	let mut mth_count: i32 = 0;
	for &mth in methods {
		if MethodNode::get_access_flags(root, mth).is_static()
			&& MethodInfo::get_short_id(root, MethodNode::get_method_info(root, mth)).ends_with(&mth1)
		{
			mth_count = mth_count.wrapping_add(1);
		}
	}
	mth_count > 2
}
