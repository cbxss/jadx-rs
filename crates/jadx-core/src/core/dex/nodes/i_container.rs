// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IContainer.java

//! Java `public interface IContainer extends IAttributeNode` (`baseString`, default `generate`).
//!
//! TYPES.tsv: ref-enum `Container`, equality `identity|java`. The implementors are the closed set
//! `BlockNode`, `InsnContainer` (both `IBlock`) and `AbstractRegion` (all region kinds), so an
//! `IContainer` value is the enum `Container` whose variants hold the arena IDs (PORTING.md rule 2
//! and the ref-enum rule). Each interface method is a free function taking `cx` and the `Container`
//! value; the method matches on the variant and delegates to the implementor's function.
//!
//! The `IAttributeNode` supertrait is not expressed here: a `Container` is ID-referenced, so callers
//! resolve it to the concrete struct before calling any attribute member (see `i_attribute_node.rs`).

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::regions::synchronized_region::SynchronizedRegion;
use crate::core::dex::regions::try_catch_region::TryCatchRegion;
use crate::core::utils::exceptions::codegen_exception;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{BlockId, InsnContainerId, RegionId, Shared};
use crate::java::exceptions::JavaThrowable;
use crate::java::{JResult, JStr, JStrBuilder};

/// Java `IContainer` implementors (`TYPES.tsv` implementors: `BlockNode`, `InsnContainer`, and the
/// region classes behind `AbstractRegion`). The variant payload is the implementor's arena ID.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Container {
	BlockNode(BlockId),
	InsnContainer(InsnContainerId),
	AbstractRegion(RegionId),
}

/// Java `String baseString()` (abstract in `IContainer`; overridden by `BlockNode`,
/// `InsnContainer` and every region kind).
pub fn base_string(cx: &Ctx<'_>, this: Container) -> JStr {
	match this {
		Container::BlockNode(block) => BlockNode::base_string(cx, block),
		Container::InsnContainer(container) => InsnContainer::base_string(cx, container),
		Container::AbstractRegion(region) => match &cx.body().regions[region].kind {
			AbstractRegionKind::Region(..) => Region::base_string(cx, region),
			AbstractRegionKind::SwitchRegion(..) => SwitchRegion::base_string(cx, region),
			AbstractRegionKind::SynchronizedRegion(..) => SynchronizedRegion::base_string(cx, region),
			AbstractRegionKind::TryCatchRegion(..) => TryCatchRegion::base_string(cx, region),
			AbstractRegionKind::IfRegion(..) => IfRegion::base_string(cx, region),
			AbstractRegionKind::LoopRegion(..) => LoopRegion::base_string(cx, region),
		},
	}
}

/// Java `Object.toString()` on an `IContainer`: virtual dispatch to the implementor's `toString`
/// (`BlockNode`, `InsnContainer`, or the matching region kind behind `AbstractRegion`).
impl JavaToString for Container {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		match *self {
			Container::BlockNode(block) => BlockNode::to_jstring(cx, block),
			Container::InsnContainer(container) => InsnContainer::to_jstring(cx, container),
			Container::AbstractRegion(region) => match &cx.body().regions[region].kind {
				AbstractRegionKind::Region(..) => Region::to_jstring(cx, region),
				AbstractRegionKind::SwitchRegion(..) => SwitchRegion::to_jstring(cx, region),
				AbstractRegionKind::SynchronizedRegion(..) => SynchronizedRegion::to_jstring(cx, region),
				AbstractRegionKind::TryCatchRegion(..) => TryCatchRegion::to_jstring(cx, region),
				AbstractRegionKind::IfRegion(..) => IfRegion::to_jstring(cx, region),
				AbstractRegionKind::LoopRegion(..) => LoopRegion::to_jstring(cx, region),
			},
		}
	}
}

/// Java `default void generate(RegionGen regionGen, ICodeWriter code) throws CodegenException`.
///
/// Dispatch to the implementor's override. `BlockNode` and `InsnContainer` inherit `IBlock`'s
/// default (`regionGen.makeSimpleBlock(this, code)`); every region kind overrides `generate`.
/// The interface default body (throw `CodegenException`) therefore cannot be reached for any
/// variant of this closed enum; it is kept as `generate_not_implemented` for reference.
pub fn generate(
	cx: &mut Ctx<'_>,
	this: Container,
	region_gen: &mut RegionGen,
	code: &Shared<dyn ICodeWriter>,
) -> JResult<()> {
	match this {
		// IBlock.generate(): regionGen.makeSimpleBlock(this, code)
		Container::BlockNode(block) => region_gen.make_simple_block(cx, BlockRef::BlockNode(block), code),
		Container::InsnContainer(container) => {
			region_gen.make_simple_block(cx, BlockRef::InsnContainer(container), code)
		}
		Container::AbstractRegion(region) => match cx.body().regions[region].kind {
			AbstractRegionKind::Region(..) => Region::generate(cx, region, region_gen, code),
			AbstractRegionKind::SwitchRegion(..) => SwitchRegion::generate(cx, region, region_gen, code),
			AbstractRegionKind::SynchronizedRegion(..) => SynchronizedRegion::generate(cx, region, region_gen, code),
			AbstractRegionKind::TryCatchRegion(..) => TryCatchRegion::generate(cx, region, region_gen, code),
			AbstractRegionKind::IfRegion(..) => IfRegion::generate(cx, region, region_gen, code),
			AbstractRegionKind::LoopRegion(..) => LoopRegion::generate(cx, region, region_gen, code),
		},
	}
}

/// Java `IContainer.generate` default body: `throw new CodegenException("Code generate not
/// implemented for container: " + getClass().getSimpleName())`. `simple_name` is the Java simple
/// name of the implementor class. Unreachable for the closed `Container` enum (see `generate`).
#[allow(dead_code)]
fn generate_not_implemented(simple_name: &str) -> JavaThrowable {
	let mut sb = JStrBuilder::new();
	sb.append_str("Code generate not implemented for container: ");
	sb.append_str(simple_name);
	codegen_exception::new_string(sb.build())
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for Container {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		match self {
			Container::BlockNode(b) => b.trace(m),
			Container::InsnContainer(c) => c.trace(m),
			Container::AbstractRegion(r) => r.trace(m),
		}
	}
}
