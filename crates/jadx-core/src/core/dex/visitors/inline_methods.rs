// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/InlineMethods.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_inline_attr::MethodInlineAttr;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_method_details::MethodDetails;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::mark_methods_for_inline;
use crate::core::process_class::ProcessClass;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::{block_utils, insn_remover, list_utils};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, FieldId, FieldInfoId, InsnId, InsnTree, MethodId, MethodInfoId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::lang::{aget, aset};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "InlineMethods", desc = "Inline methods (previously marked in
/// MarkMethodsForInline)", runAfter = TypeInferenceVisitor.class, runBefore = ModVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { TypeInferenceVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	// JAVA: runBefore = { ModVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ModVisitor"),
	];
	JadxVisitor::new(
		JStr::from("InlineMethods"),
		JStr::from("Inline methods (previously marked in MarkMethodsForInline)"),
	)
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class InlineMethods extends AbstractVisitor` (stateless).
///
/// Java `private static final Logger LOG = LoggerFactory.getLogger(InlineMethods.class);` is never
/// used by the class, so it has no Rust counterpart.
pub struct InlineMethods;

crate::java_object!(InlineMethods, "jadx.core.dex.visitors.InlineMethods");

impl InlineMethods {
	pub fn new() -> InlineMethods {
		InlineMethods
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `private void processInvokeInsn(MethodNode mth, BlockNode block, InvokeNode insn)`.
	/// `insn` is an `InvokeNode` (the caller checked `InsnType.INVOKE`); the ID is unchanged.
	fn process_invoke_insn(&self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, insn: InsnId) {
		// Java: IMethodDetails callMthDetails = insn.get(AType.METHOD_DETAILS);
		let call_mth_details: Option<MethodDetails> = cx.body().insns[insn]
			.get::<crate::core::dex::nodes::i_method_details::MethodDetailsAttr>(&crate::core::dex::attributes::a_type::METHOD_DETAILS)
			.map(|a| a.get_ref().0.clone());
		// Java: if (!(callMthDetails instanceof MethodNode)) return; MethodNode callMth = (MethodNode) callMthDetails;
		let call_mth: MethodId = match call_mth_details {
			Some(MethodDetails::Mth(call_mth)) => call_mth,
			_ => return,
		};
		let r: JResult<()> = java_try(|| {
			// The callee's body lives in its class's unit (PORTING.md 18e): run the check there.
			let mut mia: Option<AttrRef<MethodInlineAttr>> = mark_methods_for_inline_on_callee_unit(cx, call_mth);
			if mia.is_none() {
				// method is not yet loaded => force process
				let mut msg = JStrBuilder::new();
				msg.append_str("Class process forced to load method for inline: ");
				msg.append(&MethodNode::to_jstring(&*cx.root, call_mth));
				MethodNode::add_debug_comment(&mut *cx.root, mth, msg.build());
				let parent_class: ClassId = MethodNode::get_parent_class(&*cx.root, call_mth);
				// Java: mth.root().getProcessClasses().forceProcess(callMth.getParentClass());
				ProcessClass::force_process(cx, parent_class);
				// run check again
				mia = mark_methods_for_inline_on_callee_unit(cx, call_mth);
				if mia.is_none() {
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to check method for inline after forced process");
					msg.append(&MethodNode::to_jstring(&*cx.root, call_mth));
					MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
					return Ok(());
				}
			}
			let mia: AttrRef<MethodInlineAttr> = mia.expect("NPE: mia");
			if mia.get_ref().not_needed() {
				return Ok(());
			}
			self.inline_method(cx, mth, call_mth, &mia, block, insn);
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to process method for inline: ");
				msg.append(&MethodNode::to_jstring(&*cx.root, call_mth));
				throw(jadx_runtime_exception::new_string_throwable(Some(msg.build()), Some(e)));
			}
			// not an Exception (an Error): unchecked, propagate
			Err(e) => throw(e),
		}
	}

	/// Java `private void inlineMethod(MethodNode mth, MethodNode callMth, MethodInlineAttr mia,
	/// BlockNode block, InvokeNode insn)`.
	fn inline_method(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		call_mth: MethodId,
		mia: &AttrRef<MethodInlineAttr>,
		block: BlockId,
		insn: InsnId,
	) {
		// Java: InsnNode inlCopy = mia.getInsn().copyWithoutResult();
		// `copyWithoutResult()` is `copy()` (InsnNode.java:458); for the detached `InsnTree` that is
		// `copy_into` (PORTING.md "Object graph and ownership"), which builds the copy in this body.
		// The guard is held only for the copy; `copy_into` does not touch this attribute.
		let inl_copy: InsnId = {
			let mia_guard = mia.get();
			let tree: &InsnTree = mia_guard.get_insn().expect("NPE: mia.getInsn()");
			InsnTree::copy_into(tree, cx)
		};
		let replaced = self.replace_regs(cx, mth, call_mth, mia, insn, inl_copy);
		Self::write_back_shared_conditions(cx, mia, inl_copy);
		if replaced {
			// Java: IMethodDetails methodDetailsAttr = inlCopy.get(AType.METHOD_DETAILS);
			// The handle itself is kept, so the same attribute object is re-added, as in Java.
			let method_details_attr: Option<AttrRef<crate::core::dex::nodes::i_method_details::MethodDetailsAttr>> = cx.body().insns[inl_copy]
			.get::<crate::core::dex::nodes::i_method_details::MethodDetailsAttr>(&crate::core::dex::attributes::a_type::METHOD_DETAILS);
			// replaceInsn replaces the attributes as well, make sure to preserve METHOD_DETAILS
			if block_utils::replace_insn_method_node_block_node_insn_node_insn_node(cx, mth, block, insn, inl_copy) {
				if let Some(method_details_attr) = method_details_attr {
					// Java: inlCopy.addAttr(methodDetailsAttr);
					cx.body_mut().insns[inl_copy].add_attr_i_jadx_attribute(method_details_attr.upcast(|a| a as _));
				}
				// Java: updateUsageInfo(mth, callMth, mia.getInsn());
				// The guard is held across the call; update_usage_info never touches this attribute.
				let mia_guard = mia.get();
				let tree: &InsnTree = mia_guard.get_insn().expect("NPE: mia.getInsn()");
				self.update_usage_info(cx, mth, call_mth, tree);
				return;
			}
		}
		let mut msg = JStrBuilder::new();
		msg.append_str("Failed to inline method: ");
		msg.append(&MethodNode::to_jstring(&*cx.root, call_mth));
		MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
		// undo changes to insn
		insn_remover::unbind_insn(cx, Some(mth), inl_copy);
		InsnNode::rebind_args(cx, insn);
	}

	/// No Java counterpart: Java's `TernaryInsn.copy()` (and so `InsnWrapArg.duplicate()` of a wrapped
	/// ternary) shares the `IfCondition` object, so `replaceRegs` replacing a register inside
	/// `inlCopy`'s condition also rewrites the condition of `mia.getInsn()` itself. Later inlines of
	/// the same method then see the already replaced args (e.g. the literal of the first call site's
	/// default-args mask, `(512 & 32) != 0` at every call site). The stored insn here is an owned
	/// `InsnTree`, so rebuild it with each ternary condition taken from `inl_copy`.
	// JAVA: (DIVERGENCES.md, InlineMethods row) later mutations of the shared condition (in the caller's passes, or of earlier inlined
	// copies by a later replaceRegs) are not mirrored.
	fn write_back_shared_conditions(cx: &mut Ctx<'_>, mia: &AttrRef<MethodInlineAttr>, inl_copy: InsnId) {
		let fresh: InsnId = {
			let mia_guard = mia.get();
			let Some(tree) = mia_guard.get_insn() else {
				return;
			};
			tree.copy_into(cx)
		};
		if !Self::share_ternary_conditions(cx, fresh, inl_copy) {
			return;
		}
		let new_tree = InsnTree::copy_from(cx, fresh);
		mia.get().replace_insn_tree(new_tree);
	}

	/// Walks `fresh` (pristine copy of the stored insn) and `inl_copy` in parallel through wrapped
	/// insns and points every `TernaryInsn` of `fresh` at the condition of its counterpart.
	/// Returns whether any ternary was found.
	fn share_ternary_conditions(cx: &mut Ctx<'_>, fresh: InsnId, inl_copy: InsnId) -> bool {
		let mut found = false;
		if InsnNode::get_type(cx, fresh) == InsnType::TERNARY && InsnNode::get_type(cx, inl_copy) == InsnType::TERNARY {
			let cond = TernaryInsn::get_condition(cx, inl_copy);
			TernaryInsn::share_condition(cx, fresh, cond);
			found = true;
		}
		let count = InsnNode::get_args_count(cx, fresh);
		if count != InsnNode::get_args_count(cx, inl_copy) {
			return found;
		}
		for i in 0..count {
			let f_arg = InsnNode::get_arg(cx, fresh, i);
			let c_arg = InsnNode::get_arg(cx, inl_copy, i);
			if let (Some(f_insn), Some(c_insn)) = (InsnArg::unwrap(cx, f_arg), InsnArg::unwrap(cx, c_arg)) {
				found |= Self::share_ternary_conditions(cx, f_insn, c_insn);
			}
		}
		found
	}

	/// Java `private boolean replaceRegs(MethodNode mth, MethodNode callMth, MethodInlineAttr mia,
	/// InvokeNode insn, InsnNode inlCopy)`.
	fn replace_regs(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		call_mth: MethodId,
		mia: &AttrRef<MethodInlineAttr>,
		insn: InsnId,
		inl_copy: InsnId,
	) -> bool {
		let r: JResult<bool> = java_try(|| {
			let call_mth_info: MethodInfoId = MethodNode::get_method_info(&*cx.root, call_mth);
			if !MethodInfo::get_arguments_types(&*cx.root, call_mth_info).is_empty() {
				// remap args
				// JAVA: new InsnArg[callMth.getRegsCount()]; regsCount is never negative.
				let regs_count: i32 = MethodNode::get_regs_count(&*cx.root, call_mth);
				let mut regs: Vec<Option<ArgId>> = vec![None; regs_count as usize];
				// JAVA: int[] regNums = mia.getArgsRegNums(); the final array is never mutated, so a
				// copy reads the same values without holding the attribute guard.
				let reg_nums: Vec<i32> = mia.get().get_args_regs_nums().to_vec();
				for i in 0..reg_nums.len() {
					let arg: ArgId = InsnNode::get_arg(cx, insn, i as i32);
					// JAVA: `regs[regNums[i]] = arg` (InlineMethods.java:111), an `InsnArg[]` store: an
					// out-of-range register (either direction) throws ArrayIndexOutOfBoundsException,
					// caught at :141. `regNums[i]` is in range by the loop bound.
					aset(&mut regs, reg_nums[i], Some(arg));
				}
				// replace args
				let mut inl_args: JList<ArgId> = JList::new();
				InsnNode::get_register_args(cx, inl_copy, &mut inl_args);
				// JAVA: for-each over the local list `inlArgs`; the body does not modify it.
				for r in inl_args.into_iter() {
					let reg_num: i32 = RegisterArg::get_reg_num(cx, r);
					if reg_num >= regs.len() as i32 {
						let mut msg = JStrBuilder::new();
						msg.append_str("Unknown register number '");
						msg.append(&RegisterArg::to_jstring(cx, r));
						msg.append_str("' in method call: ");
						msg.append(&MethodNode::to_jstring(&*cx.root, call_mth));
						MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
						return Ok(false);
					}
					// JAVA: `regs[regNum]` (InlineMethods.java:122), an `InsnArg[]` read; only the upper
					// bound is checked above
					let repl: Option<ArgId> = *aget(&regs, reg_num);
					let repl: ArgId = match repl {
						Some(repl) => repl,
						None => {
							let mut msg = JStrBuilder::new();
							msg.append_str("Not passed register '");
							msg.append(&RegisterArg::to_jstring(cx, r));
							msg.append_str("' in method call: ");
							msg.append(&MethodNode::to_jstring(&*cx.root, call_mth));
							MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
							return Ok(false);
						}
					};
					let repl_dup: ArgId = InsnArg::duplicate(cx, repl);
					if !InsnNode::replace_arg(cx, inl_copy, r, repl_dup) {
						let mut msg = JStrBuilder::new();
						msg.append_str("Failed to replace arg ");
						msg.append(&RegisterArg::to_jstring(cx, r));
						msg.append_str(" for method inline: ");
						msg.append(&MethodNode::to_jstring(&*cx.root, call_mth));
						MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
						return Ok(false);
					}
				}
			}
			let result_arg: Option<ArgId> = InsnNode::get_result(cx, insn);
			if let Some(result_arg) = result_arg {
				let result_dup: ArgId = RegisterArg::duplicate(cx, result_arg);
				InsnNode::set_result(cx, inl_copy, Some(result_dup));
			} else {
				// Java: `else if (isAssignNeeded(mia.getInsn(), insn, callMth))`; the guard is held
				// only for the read-only check.
				let assign_needed: bool = {
					let mia_guard = mia.get();
					let inline_insn: &InsnTree = mia_guard.get_insn().expect("NPE: mia.getInsn()");
					self.is_assign_needed(&*cx, inline_insn, insn, call_mth)
				};
				if assign_needed {
					// add a fake result to make correct java expression (see test TestGetterInlineNegative)
					let return_type = MethodNode::get_return_type(&*cx.root, call_mth);
					let fake_result: ArgId =
						MethodNode::make_synthetic_reg_arg_arg_type_string(cx, mth, return_type, JStr::from("unused"));
					InsnNode::set_result(cx, inl_copy, Some(fake_result));
				}
			}
			Ok(true)
		});
		match r {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				MethodNode::add_warn_comment_string_throwable(
					&mut *cx.root,
					mth,
					JStr::from("Method inline failed with exception"),
					e,
				);
				false
			}
			// not an Exception (an Error): unchecked, propagate
			Err(e) => throw(e),
		}
	}

	/// Java `private boolean isAssignNeeded(InsnNode inlineInsn, InvokeNode parentInsn,
	/// MethodNode callMthNode)`. `inlineInsn` is the detached `MethodInlineAttr` insn.
	fn is_assign_needed(&self, cx: &Ctx<'_>, inline_insn: &InsnTree, parent_insn: InsnId, call_mth_node: MethodId) -> bool {
		if InsnNode::get_result(cx, parent_insn).is_some() {
			return false;
		}
		if cx.body().insns[parent_insn].contains_a_flag(AFlag::WRAPPED) {
			return false;
		}
		// Java: inlineInsn.getType(): plain read of the stored root insn (PORTING 17f).
		if inline_insn.root_insn().insn_type == InsnType::IPUT {
			return false;
		}
		!MethodNode::is_void_return(&*cx.root, call_mth_node)
	}

	/// Java `private void updateUsageInfo(MethodNode mth, MethodNode inlinedMth, InsnNode insn)`.
	/// `insn` is the detached `MethodInlineAttr` insn.
	fn update_usage_info(&self, cx: &mut Ctx<'_>, mth: MethodId, inlined_mth: MethodId, insn: &InsnTree) {
		let mut new_use_in: JList<MethodId> = JList::new();
		new_use_in.add_all(MethodNode::get_use_in(&*cx.root, inlined_mth).iter().copied());
		{
			// Java `List.remove(Object)`: removes the first element `e` with `mth.equals(e)`.
			let root: &RootNode = &*cx.root;
			new_use_in.remove_first(|e| MethodNode::java_equals(root, mth, *e));
		}
		MethodNode::set_use_in(&mut *cx.root, inlined_mth, new_use_in.into_items());
		// Java: insn.visitInsns(innerInsn -> { ... }); the lambda body is
		// `update_usage_for_inner_insn` below. Detached insn: materialize it in this body, then
		// visit the copy (PORTING 17f); the copy is only read and stays unattached.
		let insn_copy: InsnId = insn.copy_into(cx);
		InsnNode::visit_insns_consumer(cx, insn_copy, &mut |cx: &mut Ctx<'_>, inner_insn: InsnId| {
			self.update_usage_for_inner_insn(cx, mth, inlined_mth, inner_insn);
		});
	}

	/// Body of the `visitInsns` lambda in Java `updateUsageInfo` (InlineMethods.java:177-201),
	/// written against an insn readable through `cx`.
	fn update_usage_for_inner_insn(&self, cx: &mut Ctx<'_>, mth: MethodId, inlined_mth: MethodId, inner_insn: InsnId) {
		// TODO: share code with UsageInfoVisitor
		match InsnNode::get_type(cx, inner_insn) {
			InsnType::INVOKE | InsnType::CONSTRUCTOR => {
				let call_mth: MethodInfoId = BaseInvokeNode::get_call_mth(cx, inner_insn);
				let call_mth_node: Option<MethodId> = cx.root.resolve_method(call_mth);
				if let Some(call_mth_node) = call_mth_node {
					let mut use_in: JList<MethodId> = JList::new();
					use_in.add_all(MethodNode::get_use_in(&*cx.root, call_mth_node).iter().copied());
					let new_use_in: JList<MethodId> = list_utils::safe_replace(use_in, &inlined_mth, mth);
					MethodNode::set_use_in(&mut *cx.root, call_mth_node, new_use_in.into_items());
					let parent_class: ClassId = MethodNode::get_parent_class(&*cx.root, call_mth_node);
					self.replace_cls_usage(cx, mth, inlined_mth, parent_class);
				}
			}

			InsnType::IGET | InsnType::IPUT | InsnType::SPUT | InsnType::SGET => {
				let field_info: FieldInfoId = match IndexInsnNode::get_index(cx, inner_insn) {
					InsnIndex::Field(field_info) => *field_info,
					_ => panic!("ClassCastException: IndexInsnNode index is not a FieldInfo"),
				};
				let field_node: Option<FieldId> = cx.root.resolve_field(field_info);
				if let Some(field_node) = field_node {
					let mut use_in: JList<MethodId> = JList::new();
					use_in.add_all(FieldNode::get_use_in(&*cx.root, field_node).iter().copied());
					let new_use_in: JList<MethodId> = list_utils::safe_replace(use_in, &inlined_mth, mth);
					FieldNode::set_use_in(&mut *cx.root, field_node, new_use_in.into_items());
					let parent_class: ClassId = FieldNode::get_parent_class(&*cx.root, field_node);
					self.replace_cls_usage(cx, mth, inlined_mth, parent_class);
				}
			}

			_ => {}
		}
	}

	/// Java `private void replaceClsUsage(MethodNode mth, MethodNode inlinedMth, ClassNode parentClass)`.
	fn replace_cls_usage(&self, cx: &mut Ctx<'_>, mth: MethodId, inlined_mth: MethodId, parent_class: ClassId) {
		// JAVA: safeReplace receives the live list (and may `set`/`add` in place), and the result is
		// set back on the same class right away; working on a copy and setting it gives the same
		// end state.
		let mut use_in_mth: JList<MethodId> = JList::new();
		use_in_mth.add_all(ClassNode::get_use_in_mth(&*cx.root, parent_class).iter().copied());
		let new_use_in_mth: JList<MethodId> = list_utils::safe_replace(use_in_mth, &inlined_mth, mth);
		ClassNode::set_use_in_mth(&mut *cx.root, parent_class, new_use_in_mth);

		let mut use_in: JList<ClassId> = JList::new();
		use_in.add_all(ClassNode::get_use_in(&*cx.root, parent_class).iter().copied());
		let inlined_parent: ClassId = MethodNode::get_parent_class(&*cx.root, inlined_mth);
		let mth_parent: ClassId = MethodNode::get_parent_class(&*cx.root, mth);
		let new_use_in: JList<ClassId> = list_utils::safe_replace(use_in, &inlined_parent, mth_parent);
		ClassNode::set_use_in(&mut *cx.root, parent_class, new_use_in);
	}
}

impl Default for InlineMethods {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for InlineMethods {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("InlineMethods")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		// JAVA: for-each over mth.getBasicBlocks(); the body never adds or removes blocks.
		let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			// JAVA: for-each over block.getInstructions(). BlockUtils.replaceInsn only `set`s an
			// element (no structural change), so an index cursor on the live list, re-reading its
			// length every step, matches the Java iterator.
			let mut i: usize = 0;
			while i < BlockNode::get_instructions(cx, block).len() {
				let insn: InsnId = BlockNode::get_instructions(cx, block)[i];
				i += 1;
				if InsnNode::get_type(cx, insn) == InsnType::INVOKE {
					self.process_invoke_insn(cx, mth, block, insn);
				}
			}
		}
		Ok(())
	}
}

/// Java `MarkMethodsForInline.process(callMth)`, run on the unit that holds `callMth`'s body
/// (PORTING.md 18e: Java's `synchronized (cls.getClassInfo())` re-entry; a method body outside
/// `cx.unit` is never read through `cx`). Same unit → runs on `cx`; other unit → `Ctx::with_unit`
/// parks the current unit (bodies included) and restores it on return or unwind.
fn mark_methods_for_inline_on_callee_unit(cx: &mut Ctx<'_>, call_mth: MethodId) -> Option<AttrRef<MethodInlineAttr>> {
	let callee_cls: ClassId = MethodNode::get_parent_class(&*cx.root, call_mth);
	let unit = cx.root.get_class_unit(callee_cls);
	cx.with_unit(unit, |cx| mark_methods_for_inline::process(cx, call_mth))
}
