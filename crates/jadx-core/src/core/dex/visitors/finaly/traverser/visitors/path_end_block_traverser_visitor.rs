// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/visitors/PathEndBlockTraverserVisitor.java

//! Java `public final class PathEndBlockTraverserVisitor extends AbstractBlockTraverserVisitor`.
//!
//! Per PORTING.md resolved question 5 the base is one struct carrying `kind:
//! AbstractBlockTraverserVisitorKind`. This class declares no fields of its own, so its variant is
//! a unit variant. This file holds the static `isInstructionPathEnd`, the subclass constructor
//! (`new`) and the body of the `visit` override as an associated function taking the base.

use crate::core::dex::instructions::args::insn_arg::InsnArgKind;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::finaly::traverser::state::awaiting_insn_compare_traverser_state::AwaitingInsnCompareTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::no_block_traverser_state::NoBlockTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::abstract_block_traverser_visitor::{
	AbstractBlockTraverserVisitor, AbstractBlockTraverserVisitorKind,
};
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, InsnId};
use crate::ir::Shared;

/// Java `public final class PathEndBlockTraverserVisitor`. No instance data of its own; an instance
/// is an `AbstractBlockTraverserVisitor` whose kind is
/// `AbstractBlockTraverserVisitorKind::PathEndBlockTraverserVisitor`.
pub struct PathEndBlockTraverserVisitor;

/// Java `public static boolean isInstructionPathEnd(InsnNode insn)`.
pub fn is_instruction_path_end(cx: &Ctx<'_>, insn: InsnId) -> bool {
	let type_ = InsnNode::get_type(cx, insn);

	match type_ {
		InsnType::RETURN | InsnType::THROW => true,
		_ => false,
	}
}

impl PathEndBlockTraverserVisitor {
	/// Java `public PathEndBlockTraverserVisitor(TraverserState state)`: `super(state)`.
	pub fn new(state: Shared<TraverserState>) -> AbstractBlockTraverserVisitor {
		AbstractBlockTraverserVisitor::new_kind(AbstractBlockTraverserVisitorKind::PathEndBlockTraverserVisitor, state)
	}

	/// Java `@Override public TraverserState visit(BlockNode block)`. Dispatched from the base's
	/// `visit`; `block` is unused, as in Java.
	///
	/// JAVA: `centralityState` and `insnInfo` are the very objects held by `getState()`; the Java
	/// method mutates them and hands the same objects to the returned state. `centralityState` is the
	/// shared handle (`Shared<CentralityState>`, TYPES.tsv), so mutations are visible to every holder,
	/// as in Java. `insnInfo` is taken out as an owned copy, mutated, and moved into the returned
	/// state; this is equivalent, because the visitor's state is discarded by the only caller
	/// (`BaseBlockTraverserHandler`) once the next state is returned.
	pub(crate) fn visit(cx: &Ctx<'_>, this: &AbstractBlockTraverserVisitor, _block: BlockId) -> TraverserState {
		// JAVA: getComparator() is `state.getComparatorState()`; the shared handle
		// (`Shared<TraverserActivePathState>`) is passed on, as Java passes the same object.
		let comparator = this.get_comparator();
		let state_h = this.get_state();
		let state = state_h.get_ref();
		let centrality_state = state.get_centrality_state();
		// JAVA: getBlockInsnInfo() is @Nullable; the Java code passes it on / dereferences it unchecked.
		let mut insn_info: TraverserBlockInfo = state
			.get_block_insn_info()
			.expect("NullPointerException: TraverserState.getBlockInsnInfo() is null")
			.clone();
		drop(state);
		if !centrality_state.get_ref().get_allows_central() {
			return AwaitingInsnCompareTraverserState::new(comparator.clone(), centrality_state.clone(), insn_info);
		}
		let insns = insn_info.get_insns_slice(cx);
		// JAVA: insns.listIterator(insns.size()) walked with hasPrevious()/previous(); the slice is
		// not modified during the walk, so it is iterated in reverse.

		// The number of instructions that have been identified as "path end" instructions.
		let mut bottom_delta: i32 = 0;
		for &insn in insns.iter().rev() {
			// Check if we should ignore the instruction due to it being a "path end" instruction.
			if is_instruction_path_end(cx, insn) {
				// This instruction is a path end instruction - this instruction causes the handler to exit. Here,
				// we will check the argument
				// of the path end instruction. If the instruction is a THROW or RETURN, this will indicate the
				// argument, so long as it exists
				// and is a register argument, which is operated upon before exiting this scope. Thus, we will mark
				// this argument as an allowable
				// path end instruction so long as an instruction returns this argument.
				//
				// Example:
				// CONST_STR r2 = "return this string" <-- A path end instruction since it sets an arg which is used
				// by path end insn
				// RETURN r2 <-- A path end instruction

				if InsnNode::get_args_count(cx, insn) != 0 {
					let handler_exit_arg = InsnNode::get_arg(cx, insn, 0);
					// Returned values from instructions can only be register args so we check that the input to the
					// path end insn is a register arg
					if matches!(cx.body().args[handler_exit_arg].kind, InsnArgKind::RegisterArg(..)) {
						centrality_state.get().add_allowable_output(cx, handler_exit_arg);
					}
				}

				bottom_delta = bottom_delta.wrapping_add(1);
				// If this instruction is not a path end instruction, check if it sets or invokes a value which is
				// used by a path end instruction.
			} else if centrality_state.get_ref().has_allowable_output(cx, insn) {
				bottom_delta = bottom_delta.wrapping_add(1);
				centrality_state.get().add_allowable_outputs_insn_node(cx, insn);
			} else {
				break;
			}
		}

		let bottom_offset = insn_info.get_bottom_offset().wrapping_add(bottom_delta);
		insn_info.set_bottom_offset(bottom_offset);

		let source_block = insn_info.get_block();
		let no_instructions_left = insn_info.get_bottom_offset() >= BlockNode::get_instructions(cx, source_block).len() as i32;
		if no_instructions_left {
			// Mark the state to request finding predecessors to search for duplicate instructions for
			NoBlockTraverserState::new(comparator.clone(), centrality_state.clone(), source_block)
		} else {
			// Mark the current state to await comparing of instructions
			AwaitingInsnCompareTraverserState::new(comparator.clone(), centrality_state.clone(), insn_info)
		}
	}
}
