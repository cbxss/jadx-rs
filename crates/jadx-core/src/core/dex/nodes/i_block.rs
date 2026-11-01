// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IBlock.java

//! Java `public interface IBlock extends IContainer` (`getInstructions()`, default `generate`).
//!
//! TYPES.tsv: ref-enum `BlockRef`, equality `identity|java`. The implementors are the closed set
//! `BlockNode` (equality by `cid`, `hashCode` = `cid`) and `InsnContainer` (identity equality and
//! hash). An `IBlock` value is therefore the enum `BlockRef` holding the implementor's arena ID
//! (PORTING.md rule 2). Each interface method is an associated function taking `cx` and the
//! `BlockRef` value; it matches on the variant and delegates to the implementor's function.
//!
//! The `IContainer` supertrait (`baseString`, and the `generate` override dispatch) is
//! `i_container.rs`'s concern. `IBlock`'s default `generate` body is provided here as
//! `BlockRef::generate`.

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{BlockId, InsnContainerId, InsnId, Shared};
use crate::java::hash::identity_hash_stand_in;
use crate::java::{JList, JResult, JStr};

/// Java `IBlock` as a closed sum of its implementors `BlockNode` and `InsnContainer`. The payload
/// is the implementor's arena ID.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum BlockRef {
	BlockNode(BlockId),
	InsnContainer(InsnContainerId),
}

impl BlockRef {
	/// Java `List<InsnNode> getInstructions()` (line 5), read use. Dispatches to the implementor's
	/// override (`BlockNode.getInstructions` returns `instructions`, `InsnContainer.getInstructions`
	/// returns `insns`).
	pub fn get_instructions<'a>(cx: &'a Ctx<'_>, this: BlockRef) -> &'a [InsnId] {
		match this {
			BlockRef::BlockNode(block) => BlockNode::get_instructions(cx, block),
			BlockRef::InsnContainer(container) => InsnContainer::get_instructions(cx, container),
		}
	}

	/// Mutating twin of `getInstructions()` (line 5): Java callers call `add`, `remove`, `clear`
	/// and similar on the returned live list (`insn_remover`, `process_variables` callers).
	/// Both implementors hold a Java `ArrayList`, ported as `JList` (`BlockNode.instructions`).
	pub fn get_instructions_mut<'a>(cx: &'a mut Ctx<'_>, this: BlockRef) -> &'a mut JList<InsnId> {
		match this {
			BlockRef::BlockNode(block) => BlockNode::get_instructions_mut(cx, block),
			BlockRef::InsnContainer(container) => InsnContainer::get_instructions_mut(cx, container),
		}
	}

	/// Java `@Override default void generate(RegionGen regionGen, ICodeWriter code) throws
	/// CodegenException` (lines 7-10): `regionGen.makeSimpleBlock(this, code)`. Neither
	/// `BlockNode` nor `InsnContainer` overrides it, so the default applies to every variant.
	pub fn generate(
		cx: &mut Ctx<'_>,
		this: BlockRef,
		region_gen: &mut RegionGen,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		region_gen.make_simple_block(cx, this, code)
	}

	/// Java `equals(Object)` as called on an `IBlock` receiver (`Objects.equals(block, x)` calls
	/// `block.equals(x)`). `BlockNode.equals` is `cid` equality for another `BlockNode` and false
	/// for anything else. `InsnContainer` does not override `equals`, so it is `Object.equals`
	/// (identity).
	pub fn java_equals(cx: &Ctx<'_>, this: BlockRef, o: BlockRef) -> bool {
		match this {
			BlockRef::BlockNode(a) => match o {
				BlockRef::BlockNode(b) => BlockNode::java_equals(cx, a, b),
				BlockRef::InsnContainer(_) => false,
			},
			BlockRef::InsnContainer(a) => match o {
				BlockRef::InsnContainer(b) => a == b,
				BlockRef::BlockNode(_) => false,
			},
		}
	}

	/// Java `int hashCode()` as called on an `IBlock` receiver. `BlockNode.hashCode` is `cid`.
	/// `InsnContainer` does not override `hashCode`, so it is `Object.hashCode` (identity).
	// JAVA-NONDET: `InsnContainer` uses `Object.hashCode` (identity, varies per run). The arena ID
	// index stands in for it (`identity_hash_stand_in`), as in `UsePlace.hash_code`.
	pub fn hash_code(cx: &Ctx<'_>, this: BlockRef) -> i32 {
		match this {
			BlockRef::BlockNode(block) => BlockNode::hash_code(cx, block),
			BlockRef::InsnContainer(container) => identity_hash_stand_in(container.0 as usize),
		}
	}

	/// Java `String toString()` as called on an `IBlock` receiver (dispatches to the implementor's
	/// `toString`: `"B:" + cid + ':' + offset` for `BlockNode`, `"InsnContainer"` for
	/// `InsnContainer`).
	pub fn to_jstring(cx: &Ctx<'_>, this: BlockRef) -> JStr {
		match this {
			BlockRef::BlockNode(block) => BlockNode::to_jstring(cx, block),
			BlockRef::InsnContainer(container) => InsnContainer::to_jstring(cx, container),
		}
	}
}

/// Java `Object.toString()` on an `IBlock` held generically (`"" + obj`).
impl JavaToString for BlockRef {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		BlockRef::to_jstring(cx, self.clone())
	}
}
