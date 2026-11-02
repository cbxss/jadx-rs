// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/LoopRegionVisitor.java

//! Java:
//! ```java
//! @JadxVisitor(
//! 		name = "LoopRegionVisitor",
//! 		desc = "Convert 'while' loops to 'for' loops (indexed or for-each)",
//! 		runBefore = ProcessVariables.class
//! )
//! public class LoopRegionVisitor extends AbstractVisitor implements IRegionVisitor
//! ```
//!
//! Value class without fields (TYPES.tsv scope `value`, identity equality). Java statics are free
//! functions; they all touch the method body, so they take `cx` first (PORTING.md calling
//! convention). `LoopRegion` / `IRegion` are `RegionId` (subclass named by `AbstractRegionKind`),
//! insns are `InsnId`, args are `ArgId`, SSA vars are `SsaVarId`, `IfCondition` is `CondId`,
//! `Compare` is `CompareId`. `LoopType` is a value struct with `kind: LoopTypeKind`; the subclass
//! constructors `ForLoop::new` / `ForEachLoop::new` return the `LoopType` base.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound};
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::compare::Compare;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::regions::loops::for_each_loop::ForEachLoop;
use crate::core::dex::regions::loops::for_loop::ForLoop;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::loops::loop_type::{LoopType, LoopTypeKind};
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::regions::if_region_visitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_overflow_exception::JADX_OVERFLOW_EXCEPTION;
use crate::core::utils::insn_remover;
use crate::core::utils::insn_utils;
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, CondId, InsnId, MethodId, RegionId, SsaVarId};
use crate::java::exceptions::{java_try, throw, STACK_OVERFLOW_ERROR};
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};
use crate::jthrow;

// Java `private static final Logger LOG = LoggerFactory.getLogger(LoopRegionVisitor.class);`
// -> `tracing` macros (PORTING.md: log.warn/debug -> tracing::warn!/debug!).

/// Java `public class LoopRegionVisitor extends AbstractVisitor implements IRegionVisitor`.
pub struct LoopRegionVisitor;

impl LoopRegionVisitor {
	/// Implicit default constructor.
	pub fn new() -> LoopRegionVisitor {
		LoopRegionVisitor
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	/// The Java override declares no checked exception; the trait impl wraps it in `Ok`.
	/// `&self` (rule 13e); the class has no fields, so traversing with a fresh unit instance as the
	/// `&mut IRegionVisitor` is identical to Java passing `this`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut LoopRegionVisitor);
		if_region_visitor::process_if_requested(cx, mth);
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("LoopRegionVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for LoopRegionVisitor {
	fn default() -> Self {
		LoopRegionVisitor::new()
	}
}

/// Java `Object.getClass()` for `LoopRegionVisitor`.
impl crate::java::JavaObject for LoopRegionVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.regions.LoopRegionVisitor"
	}
}

impl IDexTreeVisitor for LoopRegionVisitor {
	fn get_name(&self) -> JStr {
		LoopRegionVisitor::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		LoopRegionVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}
}

impl IRegionVisitor for LoopRegionVisitor {
	/// Java `@Override public void processBlock(MethodNode mth, IBlock container)`: empty.
	fn process_block(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _container: BlockRef) {}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
			if process_loop_region(cx, mth, region) {
				// optimize `if` block after instructions remove
				cx.root.arenas.methods[mth].add_a_flag(AFlag::REQUEST_IF_REGION_OPTIMIZE);
			}
		}
		true
	}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`: empty.
	fn leave_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {}
}

/// Java `private static boolean processLoopRegion(MethodNode mth, LoopRegion loopRegion)`.
fn process_loop_region(cx: &mut Ctx<'_>, mth: MethodId, loop_region: RegionId) -> bool {
	if LoopRegion::is_condition_at_end(cx, loop_region) {
		return false;
	}
	let condition: Option<CondId> = ConditionRegion::get_condition(cx, loop_region);
	let condition: CondId = match condition {
		None => return false,
		Some(c) => c,
	};
	if check_for_indexed_loop(cx, mth, loop_region, condition) {
		return true;
	}
	check_iterable_for_each(cx, mth, loop_region, condition)
}

/// Java `private static boolean checkForIndexedLoop(MethodNode mth, LoopRegion loopRegion,
/// IfCondition condition)`.
///
/// Check for indexed loop.
fn check_for_indexed_loop(cx: &mut Ctx<'_>, mth: MethodId, loop_region: RegionId, condition: CondId) -> bool {
	let loop_end_block: BlockId = LoopInfo::get_end(cx, LoopRegion::get_info(cx, loop_region));
	let skipped: BlockId = block_utils::skip_synthetic_predecessor(cx, loop_end_block);
	let incr_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(skipped)));
	let incr_insn: InsnId = match incr_insn {
		None => return false,
		Some(i) => i,
	};
	let incr_arg: Option<ArgId> = InsnNode::get_result(cx, incr_insn);
	let incr_arg: ArgId = match incr_arg {
		None => return false,
		Some(a) => a,
	};
	let incr_s_var: SsaVarId = match RegisterArg::get_s_var(cx, incr_arg) {
		None => return false,
		Some(v) => v,
	};
	if !SSAVar::is_used_in_phi(cx, incr_s_var) {
		return false;
	}
	let phi_insn_list: Vec<InsnId> = SSAVar::get_used_in_phi(cx, incr_s_var).to_vec();
	if phi_insn_list.len() != 1 {
		return false;
	}
	let phi_insn: InsnId = phi_insn_list[0];
	if InsnNode::get_args_count(cx, phi_insn) != 2
		|| !InsnNode::contains_var(cx, phi_insn, incr_arg)
		|| SSAVar::get_use_count(cx, RegisterArg::get_s_var(cx, incr_arg).expect("NPE: incrArg.getSVar()")) != 1
	{
		return false;
	}
	let arg: ArgId = InsnNode::get_result(cx, phi_insn).expect("NPE: phiInsn.getResult()");
	let cond_args: JList<ArgId> = IfCondition::get_register_args(cx, condition);
	// Java `condArgs.contains(arg)`: `arg.equals(element)` for each element.
	let contains_arg: bool = cond_args.iter().any(|&e| InsnArg::java_equals(cx, arg, e));
	if !contains_arg || SSAVar::is_used_in_phi(cx, RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()")) {
		return false;
	}
	let init_arg: ArgId = PhiInsn::get_arg(cx, phi_insn, 0);
	let init_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, init_arg);
	let init_insn: InsnId = match init_insn {
		None => return false,
		Some(i) => i,
	};
	if cx.body().insns[init_insn].contains_a_flag(AFlag::DONT_GENERATE)
		|| SSAVar::get_use_count(cx, RegisterArg::get_s_var(cx, init_arg).expect("NPE: initArg.getSVar()")) != 1
	{
		return false;
	}
	if !used_only_in_loop(cx, mth, loop_region, arg) {
		return false;
	}
	// can't make loop if argument from increment instruction is assign in loop
	let mut args: JList<ArgId> = JList::new();
	InsnNode::get_register_args(cx, incr_insn, &mut args);
	for i_arg in args.iter().copied().collect::<Vec<ArgId>>() {
		// Java: try { .. } catch (StackOverflowError error) { throw new JadxOverflowException(..); }
		// `assign_only_in_loop` raises StackOverflowError when it detects the cyclic phi recursion
		// that overflows the JVM stack on every run (see its doc).
		match java_try(|| Ok(assign_only_in_loop(cx, mth, loop_region, i_arg))) {
			Ok(true) => return false,
			Ok(false) => {}
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) => {
				jthrow!(JADX_OVERFLOW_EXCEPTION, "LoopRegionVisitor.assignOnlyInLoop endless recursion")
			}
			Err(e) => throw(e),
		}
	}

	// all checks passed
	cx.body_mut().insns[init_insn].add_a_flag(AFlag::DONT_GENERATE);
	cx.body_mut().insns[incr_insn].add_a_flag(AFlag::DONT_GENERATE);

	let arr_for_each: Option<LoopType> = check_array_for_each(cx, mth, loop_region, init_insn, incr_insn, condition);
	let loop_type: LoopType = match arr_for_each {
		Some(t) => t,
		None => ForLoop::new(init_insn, incr_insn),
	};
	LoopRegion::set_type(cx, loop_region, loop_type);
	true
}

/// Java `private static LoopType checkArrayForEach(MethodNode mth, LoopRegion loopRegion,
/// InsnNode initInsn, InsnNode incrInsn, IfCondition condition)`.
fn check_array_for_each(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	loop_region: RegionId,
	init_insn: InsnId,
	incr_insn: InsnId,
	condition: CondId,
) -> Option<LoopType> {
	if !matches!(cx.body().insns[incr_insn].kind, InsnNodeKind::ArithNode(..)) {
		return None;
	}
	let arith_node: InsnId = incr_insn;
	if ArithNode::get_op(cx, arith_node) != ArithOp::ADD {
		return None;
	}
	let lit: ArgId = InsnNode::get_arg(cx, incr_insn, 1);
	if !InsnArg::is_literal(cx, lit) || LiteralArg::get_literal(cx, lit) != 1 {
		return None;
	}
	if InsnNode::get_type(cx, init_insn) != InsnType::CONST
		|| !InsnArg::is_literal(cx, InsnNode::get_arg(cx, init_insn, 0))
		|| LiteralArg::get_literal(cx, InsnNode::get_arg(cx, init_insn, 0)) != 0
	{
		return None;
	}

	let mut cond_arg: ArgId = InsnNode::get_arg(cx, incr_insn, 0);
	if !InsnArg::is_register(cx, cond_arg) {
		return None;
	}
	let s_var: SsaVarId = RegisterArg::get_s_var(cx, cond_arg).expect("NPE: condArg.getSVar()");
	let args: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
	if args.len() != 3 {
		return None;
	}
	cond_arg = match insn_utils::get_reg_from_insn(cx, &args, InsnType::IF) {
		None => return None,
		Some(a) => a,
	};
	let arr_index: ArgId = match insn_utils::get_reg_from_insn(cx, &args, InsnType::AGET) {
		None => return None,
		Some(a) => a,
	};
	let arr_get_insn: InsnId = match InsnArg::get_parent_insn(cx, arr_index) {
		None => return None,
		Some(i) => i,
	};
	if InsnNode::contains_wrapped_insn(cx, arr_get_insn) {
		return None;
	}
	if !IfCondition::is_compare(cx, condition) {
		return None;
	}
	let compare = IfCondition::get_compare(cx, condition).expect("NPE: condition.getCompare()");
	if Compare::get_op(cx, compare) != IfOp::LT || Compare::get_a(cx, compare) != cond_arg {
		return None;
	}
	let len: Option<InsnId>;
	let b_cond_arg: ArgId = Compare::get_b(cx, compare);
	if InsnArg::is_insn_wrap(cx, b_cond_arg) {
		len = Some(InsnWrapArg::get_wrap_insn(cx, b_cond_arg));
	} else if InsnArg::is_register(cx, b_cond_arg) {
		len = RegisterArg::get_assign_insn(cx, b_cond_arg);
	} else {
		return None;
	}
	let len: InsnId = match len {
		Some(l) if InsnNode::get_type(cx, l) == InsnType::ARRAY_LENGTH => l,
		_ => return None,
	};
	let array_arg: ArgId = InsnNode::get_arg(cx, len, 0);
	let arr_get_arg0: ArgId = InsnNode::get_arg(cx, arr_get_insn, 0);
	if !InsnArg::java_equals(cx, array_arg, arr_get_arg0) {
		return None;
	}
	let mut iter_var: Option<ArgId> = InsnNode::get_result(cx, arr_get_insn);
	if let Some(iv) = iter_var {
		if !used_only_in_loop(cx, mth, loop_region, iv) {
			return None;
		}
	} else {
		if !cx.body().insns[arr_get_insn].contains_a_flag(AFlag::WRAPPED) {
			return None;
		}
		// create new variable and replace wrapped insn
		let wrap_arg: Option<ArgId> = block_utils::search_wrapped_insn_parent(cx, mth, arr_get_insn);
		let wrap_arg: ArgId = match wrap_arg {
			Some(w) if InsnArg::get_parent_insn(cx, w).is_some() => w,
			_ => {
				let mut msg = JStrBuilder::new();
				msg.append_str("checkArrayForEach: Wrapped insn not found: ");
				msg.append(&InsnNode::to_jstring(cx, arr_get_insn));
				MethodNode::add_warn_comment_string(cx.root, mth, msg.build());
				return None;
			}
		};
		let wrap_type: ArgType = InsnArg::get_type(cx, wrap_arg).expect("NPE: wrapArg.getType()");
		let new_var: ArgId = MethodNode::make_synthetic_reg_arg_arg_type(cx, mth, wrap_type);
		iter_var = Some(new_var);
		let parent_insn: InsnId = InsnArg::get_parent_insn(cx, wrap_arg).expect("NPE: wrapArg.getParentInsn()");
		let dup: ArgId = RegisterArg::duplicate(cx, new_var);
		InsnNode::replace_arg(cx, parent_insn, wrap_arg, dup);
		InsnNode::rebind_args(cx, parent_insn);
	}
	let iter_var: ArgId = iter_var.expect("iterVar set on both branches");

	// array for each loop confirmed
	let incr_result: ArgId = InsnNode::get_result(cx, incr_insn).expect("NPE: incrInsn.getResult()");
	cx.body_mut().args[incr_result].add_a_flag(AFlag::DONT_GENERATE);
	cx.body_mut().args[cond_arg].add_a_flag(AFlag::DONT_GENERATE);
	cx.body_mut().args[b_cond_arg].add_a_flag(AFlag::DONT_GENERATE);
	cx.body_mut().insns[arr_get_insn].add_a_flag(AFlag::DONT_GENERATE);
	let compare_insn: InsnId = Compare::get_insn(cx, compare);
	cx.body_mut().insns[compare_insn].add_a_flag(AFlag::DONT_GENERATE);

	let len_arg0: ArgId = InsnNode::get_arg(cx, len, 0);
	let for_each_loop: LoopType = ForEachLoop::new(cx, iter_var, len_arg0);
	// Java calls `injectFakeInsns` on the statically typed local `ForEachLoop`; the subclass
	// constructor returns the `LoopType` base, so the kind is always ForEachLoop here.
	match &for_each_loop.kind {
		LoopTypeKind::ForEachLoop(f) => f.inject_fake_insns(cx, loop_region),
		_ => unreachable!("ForEachLoop::new returns a ForEachLoop kind"),
	}
	if insn_utils::dont_generate_if_not_used(cx, len) {
		insn_remover::remove_method_node_insn_node(cx, mth, Some(len));
	}
	code_shrink_visitor::shrink_method(cx, mth);
	Some(for_each_loop)
}

/// Java `private static boolean checkIterableForEach(MethodNode mth, LoopRegion loopRegion,
/// IfCondition condition)`.
fn check_iterable_for_each(cx: &mut Ctx<'_>, mth: MethodId, loop_region: RegionId, condition: CondId) -> bool {
	let cond_args: JList<ArgId> = IfCondition::get_register_args(cx, condition);
	if cond_args.len() != 1 {
		return false;
	}
	let iterator_arg: ArgId = cond_args[0];
	let s_var: Option<SsaVarId> = RegisterArg::get_s_var(cx, iterator_arg);
	let s_var: SsaVarId = match s_var {
		Some(v) if !SSAVar::is_used_in_phi(cx, v) => v,
		_ => return false,
	};
	// Java keeps a live reference to `sVar.getUseList()`; reads below re-fetch it from the SSAVar.
	let it_use_list_size: usize = SSAVar::get_use_list(cx, s_var).len();
	let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, iterator_arg);
	if it_use_list_size != 2 {
		return false;
	}
	if !check_invoke(cx, assign_insn, None, "iterator()Ljava/util/Iterator;") {
		return false;
	}
	let assign_insn: InsnId = assign_insn.expect("checkInvoke returned true for a non-null insn");
	let iterable_arg: ArgId = InsnNode::get_arg(cx, assign_insn, 0);
	let use0: ArgId = SSAVar::get_use_list(cx, s_var)[0];
	let use1: ArgId = SSAVar::get_use_list(cx, s_var)[1];
	let has_next_call: Option<InsnId> = InsnArg::get_parent_insn(cx, use0);
	let next_call: Option<InsnId> = InsnArg::get_parent_insn(cx, use1);
	if !check_invoke(cx, has_next_call, Some("java.util.Iterator"), "hasNext()Z")
		|| !check_invoke(cx, next_call, Some("java.util.Iterator"), "next()Ljava/lang/Object;")
	{
		return false;
	}
	let next_call: InsnId = next_call.expect("checkInvoke returned true for a non-null insn");
	let mut to_skip: JList<InsnId> = JList::new();
	let iter_var: ArgId;
	if cx.body().insns[next_call].contains_a_flag(AFlag::WRAPPED) {
		let wrap_arg: Option<ArgId> = block_utils::search_wrapped_insn_parent(cx, mth, next_call);
		let wrap_parent: Option<InsnId> = wrap_arg.and_then(|w| InsnArg::get_parent_insn(cx, w));
		if let (Some(wrap_arg), Some(parent_insn)) = (wrap_arg, wrap_parent) {
			let block: Option<BlockId> = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(parent_insn));
			let block: BlockId = match block {
				None => return false,
				Some(b) => b,
			};
			if !region_utils::is_region_contains_block(cx, Container::AbstractRegion(loop_region), block) {
				return false;
			}
			if InsnNode::get_type(cx, parent_insn) == InsnType::CHECK_CAST {
				let iv: Option<ArgId> = InsnNode::get_result(cx, parent_insn);
				let iv: ArgId = match iv {
					Some(iv) if fix_iterable_type(cx, mth, iterable_arg, iv) => iv,
					_ => return false,
				};
				iter_var = iv;
				let cast_arg: Option<ArgId> = block_utils::search_wrapped_insn_parent(cx, mth, parent_insn);
				let cast_parent: Option<InsnId> = cast_arg.and_then(|c| InsnArg::get_parent_insn(cx, c));
				if let (Some(cast_arg), Some(cast_parent)) = (cast_arg, cast_parent) {
					InsnNode::replace_arg(cx, cast_parent, cast_arg, iter_var);
				} else {
					// cast not inlined
					to_skip.add(parent_insn);
				}
			} else {
				let iv: Option<ArgId> = InsnNode::get_result(cx, next_call);
				iter_var = match iv {
					None => return false,
					Some(iv) => iv,
				};
				cx.body_mut().args[iter_var].remove_a_flag(AFlag::REMOVE); // restore variable from inlined insn
				cx.body_mut().insns[next_call].add_a_flag(AFlag::DONT_GENERATE);
				if !fix_iterable_type(cx, mth, iterable_arg, iter_var) {
					return false;
				}
				InsnNode::replace_arg(cx, parent_insn, wrap_arg, iter_var);
			}
		} else {
			tracing::warn!(
				" checkIterableForEach: Wrapped insn not found: {}, mth: {}",
				InsnNode::to_jstring(cx, next_call),
				MethodNode::to_jstring(&*cx.root, mth)
			);
			return false;
		}
	} else {
		let iv: Option<ArgId> = InsnNode::get_result(cx, next_call);
		iter_var = match iv {
			None => return false,
			Some(iv) => iv,
		};
		if !used_only_in_loop(cx, mth, loop_region, iter_var) {
			return false;
		}
		if !assign_only_in_loop(cx, mth, loop_region, iter_var) {
			return false;
		}
		to_skip.add(next_call);
	}

	cx.body_mut().insns[assign_insn].add_a_flag(AFlag::DONT_GENERATE);
	let assign_result: ArgId = InsnNode::get_result(cx, assign_insn).expect("NPE: assignInsn.getResult()");
	cx.body_mut().args[assign_result].add_a_flag(AFlag::DONT_GENERATE);

	for insn_node in to_skip.iter().copied().collect::<Vec<InsnId>>() {
		InsnNode::set_result(cx, insn_node, None);
		cx.body_mut().insns[insn_node].add_a_flag(AFlag::DONT_GENERATE);
	}
	let it_use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
	for it_arg in it_use_list {
		cx.body_mut().args[it_arg].add_a_flag(AFlag::DONT_GENERATE);
	}
	let for_each_loop: LoopType = ForEachLoop::new(cx, iter_var, iterable_arg);
	// Java: `injectFakeInsns` on the statically typed local `ForEachLoop` (see checkArrayForEach).
	match &for_each_loop.kind {
		LoopTypeKind::ForEachLoop(f) => f.inject_fake_insns(cx, loop_region),
		_ => unreachable!("ForEachLoop::new returns a ForEachLoop kind"),
	}
	LoopRegion::set_type(cx, loop_region, for_each_loop);
	true
}

/// Java `private static boolean fixIterableType(MethodNode mth, InsnArg iterableArg,
/// RegisterArg iterVar)`.
fn fix_iterable_type(cx: &mut Ctx<'_>, mth: MethodId, iterable_arg: ArgId, iter_var: ArgId) -> bool {
	let iterable_type: ArgType = InsnArg::get_type(cx, iterable_arg).expect("NPE: iterableArg.getType()");
	let var_type: ArgType = RegisterArg::get_type(cx, iter_var);
	if iterable_type.is_generic() {
		let generic_types: Option<JList<ArgType>> = iterable_type.get_generic_types().cloned();
		let generic_types: JList<ArgType> = match generic_types {
			Some(g) if g.len() == 1 => g,
			_ => return false,
		};
		let g_type: ArgType = generic_types[0].clone();
		if g_type == var_type {
			return true;
		}
		if g_type.is_generic_type() {
			RegisterArg::set_type(cx, iter_var, g_type);
			return true;
		}
		if arg_type::is_instance_of(&*cx.root, &g_type, &var_type) {
			return true;
		}
		let wildcard_type: Option<ArgType> = g_type.get_wildcard_type();
		if let Some(wildcard_type) = wildcard_type {
			if g_type.get_wildcard_bound() == Some(WildcardBound::EXTENDS)
				&& arg_type::is_instance_of(&*cx.root, &wildcard_type, &var_type)
			{
				return true;
			}
		}
		tracing::warn!(
			"Generic type differs: '{}' and '{}' in {}",
			g_type,
			var_type,
			MethodNode::to_jstring(&*cx.root, mth)
		);
		return false;
	}
	if !InsnArg::is_register(cx, iterable_arg) || !iterable_type.is_object() {
		return true;
	}
	let generic_type: ArgType = arg_type::generic_string_arg_type(&iterable_type.get_object(), &var_type);
	if InsnArg::is_register(cx, iterable_arg) {
		let immutable_type: Option<ArgType> = RegisterArg::get_immutable_type(cx, iterable_arg);
		if let Some(immutable_type) = immutable_type {
			if immutable_type != generic_type {
				// can't change type
				// allow to iterate over not generified collection only for Object vars
				return var_type == *arg_type::OBJECT;
			}
		}
	}
	InsnArg::set_type(cx, iterable_arg, Some(generic_type));
	true
}

/// Java `private static boolean checkInvoke(InsnNode insn, String declClsFullName, String mthId)`.
///
/// Check if instruction is a interface invoke with corresponding parameters.
fn check_invoke(cx: &Ctx<'_>, insn: Option<InsnId>, decl_cls_full_name: Option<&str>, mth_id: &str) -> bool {
	let insn: InsnId = match insn {
		None => return false,
		Some(i) => i,
	};
	if InsnNode::get_type(cx, insn) == InsnType::INVOKE {
		let inv: InsnId = insn;
		let call_mth = InvokeNode::get_call_mth(cx, inv);
		let invoke_type: InvokeType = InvokeNode::get_invoke_type(cx, inv);
		if (invoke_type == InvokeType::INTERFACE || invoke_type == InvokeType::VIRTUAL)
			&& MethodInfo::get_short_id(&*cx.root, call_mth) == JStr::from(mth_id)
		{
			let decl_cls_full_name: &str = match decl_cls_full_name {
				None => return true,
				Some(n) => n,
			};
			let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth);
			return ClassInfo::get_full_name(&*cx.root, decl_class) == JStr::from(decl_cls_full_name);
		}
	}
	false
}

/// Java `private static boolean assignOnlyInLoop(MethodNode mth, LoopRegion loopRegion,
/// RegisterArg arg)`.
///
/// Java recurses through phi args with no visited set. The function is pure (reads only; the
/// `arg_in_loop` debug log aside), so re-entering a phi that is already on the current recursion
/// path repeats the same calls forever: Java always ends in `StackOverflowError` there, whatever
/// the JVM stack size. The port tracks the phis on the path and throws `StackOverflowError` at that
/// point (no message, like the JVM); the `check_for_indexed_loop` call site turns it into
/// `JadxOverflowException` as Java does, the `check_iterable_for_each` site lets it propagate.
/// Finite but very deep chains still follow the `-Xss` divergence (DIVERGENCES.md).
fn assign_only_in_loop(cx: &mut Ctx<'_>, mth: MethodId, loop_region: RegionId, arg: ArgId) -> bool {
	let mut phi_path: Vec<InsnId> = Vec::new();
	assign_only_in_loop_path(cx, mth, loop_region, arg, &mut phi_path)
}

/// Body of `assignOnlyInLoop`; `phi_path` holds the phi insns on the current recursion path.
fn assign_only_in_loop_path(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	loop_region: RegionId,
	arg: ArgId,
	phi_path: &mut Vec<InsnId>,
) -> bool {
	let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, arg);
	let assign_insn: InsnId = match assign_insn {
		None => return true,
		Some(i) => i,
	};
	let assign_result: ArgId = InsnNode::get_result(cx, assign_insn).expect("NPE: assignInsn.getResult()");
	if !arg_in_loop(cx, mth, loop_region, assign_result) {
		return false;
	}
	if matches!(cx.body().insns[assign_insn].kind, InsnNodeKind::PhiInsn(..)) {
		let phi_insn: InsnId = assign_insn;
		if phi_path.contains(&phi_insn) {
			// endless recursion: Java overflows the stack here on every run
			throw(JavaThrowable::without_message(&STACK_OVERFLOW_ERROR));
		}
		phi_path.push(phi_insn);
		let phi_args: Vec<ArgId> = InsnNode::get_arguments(cx, phi_insn).to_vec();
		for phi_arg in phi_args {
			// Java `(RegisterArg) phiArg`
			if !matches!(cx.body().args[phi_arg].kind, InsnArgKind::RegisterArg(..)) {
				panic!("ClassCastException: {} cannot be cast to RegisterArg", cx.body().args[phi_arg].kind.simple_name());
			}
			if !assign_only_in_loop_path(cx, mth, loop_region, phi_arg, phi_path) {
				phi_path.pop();
				return false;
			}
		}
		phi_path.pop();
	}
	true
}

/// Java `private static boolean usedOnlyInLoop(MethodNode mth, LoopRegion loopRegion,
/// RegisterArg arg)`.
fn used_only_in_loop(cx: &mut Ctx<'_>, mth: MethodId, loop_region: RegionId, arg: ArgId) -> bool {
	let s_var: SsaVarId = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
	for use_arg in use_list {
		if !arg_in_loop(cx, mth, loop_region, use_arg) {
			return false;
		}
	}
	true
}

/// Java `private static boolean argInLoop(MethodNode mth, LoopRegion loopRegion, RegisterArg arg)`.
fn arg_in_loop(cx: &mut Ctx<'_>, mth: MethodId, loop_region: RegionId, arg: ArgId) -> bool {
	let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
	let parent_insn: InsnId = match parent_insn {
		None => return false,
		Some(p) => p,
	};
	let block: Option<BlockId> = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(parent_insn));
	let block: BlockId = match block {
		None => {
			tracing::debug!(
				" LoopRegionVisitor: instruction not found: {}, mth: {}",
				InsnNode::to_jstring(cx, parent_insn),
				MethodNode::to_jstring(&*cx.root, mth)
			);
			return false;
		}
		Some(b) => b,
	};
	region_utils::is_region_contains_block(cx, Container::AbstractRegion(loop_region), block)
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runBefore = { ProcessVariables.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.regions.variables.ProcessVariables"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("LoopRegionVisitor"), JStr::from("Convert 'while' loops to 'for' loops (indexed or for-each)"))
		.with_run_before(RUN_BEFORE)
}
