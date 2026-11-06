// Ported from jadx-core/src/main/java/jadx/core/dex/regions/SynchronizedRegion.java

//! Java `public final class SynchronizedRegion extends AbstractRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; chain
//! `AbstractRegion > AttrNode`. PORTING.md resolved questions 2/5: every region is one
//! `AbstractRegion` arena object whose `kind: AbstractRegionKind` names the concrete subclass;
//! `AbstractRegionKind::SynchronizedRegion(SynchronizedRegion)` carries this file's fields.
//! Instance methods are associated functions taking `cx` and `this: RegionId`.
//!
//! The `IRegion` dispatch (`getSubBlocks`, `replaceSubBlock`) lives in `i_region.rs`; the
//! `IContainer` dispatch (`baseString`, `generate`) lives in `i_container.rs`. `replaceSubBlock`
//! is not overridden here, so it inherits `AbstractRegion::replace_sub_block`.

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::regions::region::Region;
use crate::ir::context::Ctx;
use crate::ir::{InsnId, RegionId, Shared};
use crate::java::fmt::int_to_hex_string;
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Subclass payload of `AbstractRegion` for Java `SynchronizedRegion` (OWNERSHIP.tsv rows).
pub struct SynchronizedRegion {
	/// Java `private final InsnNode enterInsn` (`monitor-enter`).
	enter_insn: InsnId,
	/// Java `private final List<InsnNode> exitInsns = new ArrayList<>()` (`monitor-exit` insns).
	exit_insns: Vec<InsnId>,
	/// Java `private final Region region` (the body, created in the constructor as `new Region(this)`).
	region: RegionId,
}

impl SynchronizedRegion {
	/// Read this region's `SynchronizedRegion` payload (Java: the implicit `this` of a
	/// `SynchronizedRegion` method).
	fn data<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a SynchronizedRegion {
		match &cx.body().regions[this].kind {
			AbstractRegionKind::SynchronizedRegion(data) => data,
			_ => panic!("ClassCastException: region is not a SynchronizedRegion"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut SynchronizedRegion {
		match &mut cx.body_mut().regions[this].kind {
			AbstractRegionKind::SynchronizedRegion(data) => data,
			_ => panic!("ClassCastException: region is not a SynchronizedRegion"),
		}
	}

	/// Java `public SynchronizedRegion(IRegion parent, InsnNode insn)`.
	///
	/// Java: `super(parent); this.enterInsn = insn; this.region = new Region(this);`.
	/// The child `Region` needs `this` as its parent while the `region` field must be set when
	/// `this` is allocated, so the child is allocated first with a null parent, then `this`, then
	/// the child's parent is set to `this`. Same object graph as Java (regions are identity-equal
	/// arena IDs; allocation order is not observable).
	pub fn new(cx: &mut Ctx<'_>, parent: RegionId, insn: InsnId) -> RegionId {
		// JAVA: this.region = new Region(this);
		let region = Region::new_opt(cx, None);
		// JAVA: super(parent); this.enterInsn = insn;
		let this = cx.body_mut().regions.alloc(AbstractRegion::new_kind(
			AbstractRegionKind::SynchronizedRegion(Box::new(SynchronizedRegion {
				enter_insn: insn,
				exit_insns: Vec::new(),
				region,
			})),
			Some(parent),
		));
		AbstractRegion::set_parent(cx, region, Some(this));
		this
	}

	/// Java `public InsnNode getEnterInsn()`.
	pub fn get_enter_insn(cx: &Ctx<'_>, this: RegionId) -> InsnId {
		SynchronizedRegion::data(cx, this).enter_insn
	}

	/// Java `public List<InsnNode> getExitInsns()` (live internal list).
	pub fn get_exit_insns<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a [InsnId] {
		&SynchronizedRegion::data(cx, this).exit_insns
	}

	/// Mutating twin of `getExitInsns()` (callers add the `monitor-exit` insns to the live list).
	pub fn get_exit_insns_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut Vec<InsnId> {
		&mut SynchronizedRegion::data_mut(cx, this).exit_insns
	}

	/// Java `public Region getRegion()`.
	pub fn get_region(cx: &Ctx<'_>, this: RegionId) -> RegionId {
		SynchronizedRegion::data(cx, this).region
	}

	/// Java `@Override public List<IContainer> getSubBlocks()`: `region.getSubBlocks()`.
	pub fn get_sub_blocks(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
		let region = SynchronizedRegion::data(cx, this).region;
		Region::get_sub_blocks(cx, region)
	}

	/// Mutating twin of `getSubBlocks()`: delegates to the live `blocks` list of the inner `Region`
	/// (Java returns `region.getSubBlocks()`, which is that live list for `Region`).
	pub fn get_sub_blocks_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut Vec<Container> {
		let region = SynchronizedRegion::data(cx, this).region;
		Region::get_sub_blocks_mut(cx, region)
	}

	/// Java `@Override public void generate(RegionGen regionGen, ICodeWriter code) throws CodegenException`.
	pub fn generate(
		cx: &mut Ctx<'_>,
		this: RegionId,
		region_gen: &mut RegionGen,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		region_gen.make_synchronized_region(cx, this, code)
	}

	/// Java `@Override public String baseString()`: `Integer.toHexString(enterInsn.getOffset())`.
	pub fn base_string(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let enter_insn = SynchronizedRegion::data(cx, this).enter_insn;
		JStr::from(int_to_hex_string(InsnNode::get_offset(cx, enter_insn)).as_str())
	}

	/// Java `@Override public String toString()`: `"Synchronized:" + region`.
	pub fn to_jstring(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let region = SynchronizedRegion::data(cx, this).region;
		let mut sb = JStrBuilder::new();
		sb.append_str("Synchronized:").append(&Region::to_jstring(cx, region));
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for SynchronizedRegion {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.enter_insn.trace(m);
		self.exit_insns.trace(m);
		self.region.trace(m);
	}
}
