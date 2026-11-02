// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/AdjustForIfMergeVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::special_edge_attr::{SpecialEdgeAttr, SpecialEdgeType};
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, InsnId, MethodId};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "AdjustForIfMergeVisitor",
/// 		desc = "Move instructions between if blocks that can't be inlined but are safe to push through the if to allow the ifs to merge",
/// 		runBefore = { RegionMakerVisitor.class },
/// 		runAfter = { FinishTypeInference.class }
/// )
/// public class AdjustForIfMergeVisitor extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`.
/// The `AbstractVisitor` defaults (`init`, `visit(ClassNode)`, `getName`, `toString`) are spelled
/// out in the `IDexTreeVisitor` impl below with AbstractVisitor's exact bodies.
pub struct AdjustForIfMergeVisitor;

impl AdjustForIfMergeVisitor {
	/// Implicit default constructor.
	pub fn new() -> AdjustForIfMergeVisitor {
		AdjustForIfMergeVisitor
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	/// The Java override declares no checked exception; the trait impl wraps it in `Ok`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(cx.root, mth) || MethodNode::get_basic_blocks(cx, mth).is_none() {
			return;
		}
		// Find candidates for adjustment by selecting blocks between two if statements
		// The block list itself is not modified by this visitor (doMove only edits block
		// instruction lists), so iterating a snapshot is equivalent to Java's for-each.
		let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: blocks").to_vec();

		for blk in blocks {
			if self.are_surroundings_correct_shape(cx, blk) {
				let pred: BlockId = BlockNode::get_predecessors(cx, blk)[0];
				let succ: BlockId = BlockNode::get_clean_successors(cx, blk)[0];

				if self.is_simple_if(cx, pred) && self.is_simple_if(cx, succ) {
					let movable_instructions: JList<InsnId> = self.get_movable_instructions(cx, blk, succ);

					if !movable_instructions.is_empty() && self.could_merge(cx, mth, pred, blk, succ) {
						self.do_move(cx, mth, blk, succ, movable_instructions);
					}
				}
			}
		}
	}

	/// Java `private boolean areSurroundingsCorrectShape(BlockNode blk)`.
	fn are_surroundings_correct_shape(&self, cx: &Ctx<'_>, blk: BlockId) -> bool {
		BlockNode::get_predecessors(cx, blk).len() == 1 && BlockNode::get_clean_successors(cx, blk).len() == 1
	}

	/// Java `private boolean isSimpleIf(BlockNode blk)`.
	fn is_simple_if(&self, cx: &Ctx<'_>, blk: BlockId) -> bool {
		BlockNode::get_instructions(cx, blk).len() == 1
			&& InsnNode::get_type(cx, BlockNode::get_instructions(cx, blk)[0]) == InsnType::IF
	}

	/// Java `private boolean couldMerge(MethodNode mth, BlockNode pred, BlockNode blk, BlockNode succ)`.
	fn could_merge(&self, cx: &mut Ctx<'_>, mth: MethodId, _pred: BlockId, blk: BlockId, succ: BlockId) -> bool {
		// we cannot merge if the edge from blk to succ is a back edge
		// there's a function in BlockUtils that purports to check if something is a back edge but it
		// doesn't so do it by hand here

		// Resolved question 6: `getAll` returns the AttrList handle (None = Java's empty list).
		// Snapshot the handles so no guard is held across `addDebugComment` (which only touches
		// the JADX_COMMENTS attribute, not this list).
		let special_edges: Vec<AttrRef<SpecialEdgeAttr>> =
			match cx.root.arenas.methods[mth].get_all::<AttrRef<SpecialEdgeAttr>>(&a_type::SPECIAL_EDGE) {
				Some(list) => list.get().get_list().to_vec(),
				None => Vec::new(),
			};
		for edge in special_edges.iter() {
			if edge.get().get_start() == blk
				&& edge.get().get_end() == succ
				&& edge.get().get_type() == SpecialEdgeType::BACK_EDGE
			{
				let mut msg = JStrBuilder::new();
				msg.append_str("Refusing to push insns through at block ");
				msg.append(&BlockNode::to_jstring(cx, blk));
				msg.append_str(" : edge to successor is a back edge.");
				cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg.build());
				return false;
			}
		}

		true
	}

	/// Java `private List<InsnNode> getMovableInstructions(BlockNode blk, BlockNode succ)`.
	fn get_movable_instructions(&self, cx: &Ctx<'_>, blk: BlockId, succ: BlockId) -> JList<InsnId> {
		// A 'movable instruction' is one that does not impact either codegen or the semantics of the
		// following block, so it can be pushed through into the new synthetics.

		// For now, we just look for nop moves along the same register such that the target variable is not
		// used in the succ block.

		let mut movable_instructions: JList<InsnId> = JList::new();
		// Read-only iteration: the block's instruction list is not modified here.
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, blk).to_vec();
		for insn in insns {
			if InsnNode::get_type(cx, insn) == InsnType::MOVE {
				let arg0: ArgId = InsnNode::get_arg(cx, insn, 0);
				if !matches!(cx.body().args[arg0].kind, InsnArgKind::RegisterArg(..)) {
					// could be a LiteralArg
					continue;
				}
				let source: ArgId = arg0;
				let target: ArgId = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");

				let uses: Vec<ArgId> =
					SSAVar::get_use_list(cx, RegisterArg::get_s_var(cx, target).expect("NPE: target.getSVar()")).to_vec();
				for use_ in uses {
					// JAVA: BlockUtils.blockContains(succ, null) returns false (no block insn is null)
					let contains = match InsnArg::get_parent_insn(cx, use_) {
						Some(parent_insn) => block_utils::block_contains(cx, succ, parent_insn),
						None => false,
					};
					if contains {
						// the target is used inside the successor, so we can't cleanly do the assignment afterwards
						continue;
					}
				}

				// we don't want to just push everything through, e.g.
				// if (condition) { return; }
				// x = 123456
				// if (condition) { return; }
				// would be a less clean result if the assignment was pushed into the block of the 2nd if.

				if RegisterArg::get_reg_num(cx, source) == RegisterArg::get_reg_num(cx, target) {
					movable_instructions.add(insn);
				}
			}
		}

		movable_instructions
	}

	/// Java `private void doMove(MethodNode mth, BlockNode target, BlockNode bottomIf, List<InsnNode> movableInstructions)`.
	/// The caller's list is not used after this call, so it is taken by value.
	fn do_move(
		&self,
		cx: &mut Ctx<'_>,
		_mth: MethodId,
		target: BlockId,
		bottom_if: BlockId,
		mut movable_instructions: JList<InsnId>,
	) {
		// Move instructions from the list out of blk and into new synthetics on each edge out of succ

		// preserving instruction ordering, although it's unlikely that it would ever matter here
		// Collections.reverse(movableInstructions): swaps via set (no structural modification).
		let size = movable_instructions.len();
		let mut i = 0usize;
		while i < size / 2 {
			let j = size - 1 - i;
			let a = movable_instructions[i];
			let b = movable_instructions[j];
			movable_instructions.set(i, b);
			movable_instructions.set(j, a);
			i += 1;
		}
		for insn in movable_instructions.iter().copied() {
			// List.remove(Object): InsnNode has identity equality -> ID equality.
			BlockNode::get_instructions_mut(cx, target).remove_first(|i| *i == insn);
			// The clean successors list is not modified in the loop body; snapshot it.
			let succs: Vec<BlockId> = BlockNode::get_clean_successors(cx, bottom_if).to_vec();
			for succ in succs {
				BlockNode::get_instructions_mut(cx, succ).insert(0, insn); // add at start

				if cx.body().blocks[succ].contains_a_flag(AFlag::LOOP_START) {
					// if we're merging into a loop condition, silence the warning when there's more than one
					// instruction in the loop header
					cx.body_mut().blocks[succ].add_a_flag(AFlag::ALLOW_MULTIPLE_INSNS_LOOP_COND);
				}
			}
		}
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("AdjustForIfMergeVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for AdjustForIfMergeVisitor {
	fn default() -> Self {
		AdjustForIfMergeVisitor::new()
	}
}

/// Java `Object.getClass()` for `AdjustForIfMergeVisitor`.
impl crate::java::JavaObject for AdjustForIfMergeVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.AdjustForIfMergeVisitor"
	}
}

impl IDexTreeVisitor for AdjustForIfMergeVisitor {
	fn get_name(&self) -> JStr {
		AdjustForIfMergeVisitor::get_name(self)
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
		AdjustForIfMergeVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { FinishTypeInference.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.FinishTypeInference"),
	];
	// JAVA: runBefore = { RegionMakerVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.regions.RegionMakerVisitor"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("AdjustForIfMergeVisitor"), JStr::from("Move instructions between if blocks that can't be inlined but are safe to push through the if to allow the ifs to merge"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}
