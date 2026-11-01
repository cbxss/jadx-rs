// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/visitors/ImplicitInsnBlockTraverserVisitor.java

//! Java `public final class ImplicitInsnBlockTraverserVisitor extends AbstractBlockTraverserVisitor`.
//!
//! Per PORTING.md resolved question 5 the base is one struct carrying `kind:
//! AbstractBlockTraverserVisitorKind`. This class declares no fields of its own, so its variant is
//! a unit variant. This file holds the subclass constructor (`new`), the static
//! `is_instruction_implicit`, and the body of the `visit` override as an associated function taking
//! the base.

use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::abstract_block_traverser_visitor::{
	AbstractBlockTraverserVisitor, AbstractBlockTraverserVisitorKind,
};
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, InsnId};
use crate::ir::Shared;

/// Java `public final class ImplicitInsnBlockTraverserVisitor`. No instance data of its own; an
/// instance is an `AbstractBlockTraverserVisitor` whose kind is
/// `AbstractBlockTraverserVisitorKind::ImplicitInsnBlockTraverserVisitor`.
pub struct ImplicitInsnBlockTraverserVisitor;

/// Java `public static boolean isInstructionImplicit(InsnNode node)`.
pub fn is_instruction_implicit(cx: &Ctx<'_>, node: InsnId) -> bool {
	// An instruction is implicit if it can be safely skipped for comparison when traversing in reverse
	// order.
	// The presence of a GOTO should be reflected in the structure of a block graph.
	// i.e. a GOTO should be the last instruction of a block with a single successor.
	// Another example might be NOP.
	InsnNode::get_type(cx, node) == InsnType::GOTO
}

impl ImplicitInsnBlockTraverserVisitor {
	/// Java `public ImplicitInsnBlockTraverserVisitor(TraverserState state)`: `super(state)`.
	pub fn new(state: Shared<TraverserState>) -> AbstractBlockTraverserVisitor {
		AbstractBlockTraverserVisitor::new_kind(
			AbstractBlockTraverserVisitorKind::ImplicitInsnBlockTraverserVisitor,
			state,
		)
	}

	/// Java `@Override public TraverserState visit(BlockNode block)`. The override is dispatched from
	/// the base's `visit`; `block` is unused, as in Java.
	///
	/// Java mutates the block insn info of `getState()` in place and returns that same state;
	/// `get_state()` hands out a handle to the same shared object.
	pub(crate) fn visit(cx: &Ctx<'_>, this: &AbstractBlockTraverserVisitor, _block: BlockId) -> Shared<TraverserState> {
		let state = this.get_state();
		{
			let mut guard = state.get();
			// JAVA: getState().getBlockInsnInfo() is @Nullable and dereferenced unchecked.
			let insn_info = guard
				.get_block_insn_info_mut()
				.expect("NullPointerException: TraverserState.getBlockInsnInfo() is null");
			let insns = insn_info.get_insns_slice(cx);

			// The number of instructions that have been identified as "implicit" instructions.
			let mut bottom_delta: i32 = 0;
			// JAVA: ListIterator(insns.size()) walked with previous(); iterate the slice in reverse.
			for &insn in insns.iter().rev() {
				if !is_instruction_implicit(cx, insn) {
					break;
				}
				bottom_delta = bottom_delta.wrapping_add(1);
			}
			let bottom_offset = insn_info.get_bottom_offset().wrapping_add(bottom_delta);
			insn_info.set_bottom_offset(bottom_offset);
			// JAVA: the Java source passes `getBottomImplicitCount() + bottomDelta` to
			// setBottomImplicitOffset; ported as written.
			let bottom_implicit_count = insn_info.get_bottom_implicit_count().wrapping_add(bottom_delta);
			insn_info.set_bottom_implicit_offset(bottom_implicit_count);
		}
		// JAVA: return getState();
		this.get_state()
	}
}
