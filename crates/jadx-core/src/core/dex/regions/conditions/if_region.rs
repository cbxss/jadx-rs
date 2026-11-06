// Ported from jadx-core/src/main/java/jadx/core/dex/regions/conditions/IfRegion.java

//! Java `public final class IfRegion extends ConditionRegion implements IBranchRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; chain
//! `ConditionRegion > AbstractRegion > AttrNode`. PORTING.md resolved questions 2/5: every region is
//! one `AbstractRegion` arena object whose `kind: AbstractRegionKind` names the concrete subclass;
//! `AbstractRegionKind::IfRegion(IfRegion)` carries this file's fields. Inherited `ConditionRegion`
//! state (`condition`, `conditionBlocks`) is reached only through `ConditionRegion`'s associated
//! functions taking the region ID. Instance methods are associated functions taking `cx` and
//! `this: RegionId`.

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_container::{self, Container};
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{BlockId, RegionId, Shared};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Subclass payload of `AbstractRegion` for Java `IfRegion` (OWNERSHIP.tsv rows).
pub struct IfRegion {
	/// Inherited Java `ConditionRegion` state (`condition`, `conditionBlocks`); read only through
	/// `ConditionRegion`'s associated functions.
	pub(crate) condition_region: ConditionRegion,
	/// Java `private IContainer thenRegion` (null until `setThenRegion`).
	then_region: Option<Container>,
	/// Java `private IContainer elseRegion` (null when there is no else branch).
	else_region: Option<Container>,
}

impl IfRegion {
	/// Read this region's `IfRegion` payload (Java: the implicit `this` of an `IfRegion` method).
	fn data<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a IfRegion {
		match &cx.body().regions[this].kind {
			AbstractRegionKind::IfRegion(data) => data,
			_ => panic!("ClassCastException: region is not an IfRegion"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut IfRegion {
		match &mut cx.body_mut().regions[this].kind {
			AbstractRegionKind::IfRegion(data) => data,
			_ => panic!("ClassCastException: region is not an IfRegion"),
		}
	}

	/// Java `public IfRegion(IRegion parent)`.
	pub fn new(cx: &mut Ctx<'_>, parent: RegionId) -> RegionId {
		let region = ConditionRegion::new_kind(
			AbstractRegionKind::IfRegion(IfRegion {
				condition_region: ConditionRegion::new(),
				then_region: None,
				else_region: None,
			}),
			Some(parent),
		);
		cx.body_mut().regions.alloc(region)
	}

	/// Java `public IContainer getThenRegion()`.
	pub fn get_then_region(cx: &Ctx<'_>, this: RegionId) -> Option<Container> {
		IfRegion::data(cx, this).then_region
	}

	/// Java `public void setThenRegion(IContainer thenRegion)`.
	pub fn set_then_region(cx: &mut Ctx<'_>, this: RegionId, then_region: Option<Container>) {
		IfRegion::data_mut(cx, this).then_region = then_region;
	}

	/// Java `public IContainer getElseRegion()`.
	pub fn get_else_region(cx: &Ctx<'_>, this: RegionId) -> Option<Container> {
		IfRegion::data(cx, this).else_region
	}

	/// Java `public void setElseRegion(IContainer elseRegion)`.
	pub fn set_else_region(cx: &mut Ctx<'_>, this: RegionId, else_region: Option<Container>) {
		IfRegion::data_mut(cx, this).else_region = else_region;
	}

	/// Java `public void invert()`.
	pub fn invert(cx: &mut Ctx<'_>, this: RegionId) {
		ConditionRegion::invert_condition(cx, this);
		// swap regions
		let data = IfRegion::data_mut(cx, this);
		let tmp = data.then_region;
		data.then_region = data.else_region;
		data.else_region = tmp;
	}

	/// Java `public int getSourceLine()`.
	pub fn get_source_line(cx: &Ctx<'_>, this: RegionId) -> i32 {
		ConditionRegion::get_condition_source_line(cx, this)
	}

	/// The parts `getSubBlocks()` concatenates, borrowed: condition blocks, then `thenRegion`,
	/// then `elseRegion` (each only if non-null). PORTING.md 24f C1, `i_region::sub_blocks`.
	pub fn sub_blocks_parts<'a>(cx: &'a Ctx<'_>, this: RegionId) -> (&'a [BlockId], Option<Container>, Option<Container>) {
		let data = IfRegion::data(cx, this);
		(ConditionRegion::get_condition_blocks(cx, this), data.then_region, data.else_region)
	}

	/// Java `@Override public List<IContainer> getSubBlocks()`: unmodifiable fresh list.
	pub fn get_sub_blocks(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
		let condition_blocks: &[BlockId] = ConditionRegion::get_condition_blocks(cx, this);
		let mut all: Vec<Container> = Vec::with_capacity(condition_blocks.len() + 2);
		all.extend(condition_blocks.iter().map(|b| Container::BlockNode(*b)));
		let data = IfRegion::data(cx, this);
		if let Some(then_region) = data.then_region {
			all.push(then_region);
		}
		if let Some(else_region) = data.else_region {
			all.push(else_region);
		}
		JList::unmodifiable(all)
	}

	/// Java `@Override public List<IContainer> getBranches()`: unmodifiable list of both branches,
	/// null entries included.
	pub fn get_branches(cx: &Ctx<'_>, this: RegionId) -> JList<Option<Container>> {
		let data = IfRegion::data(cx, this);
		let mut branches: Vec<Option<Container>> = Vec::with_capacity(2);
		branches.push(data.then_region);
		branches.push(data.else_region);
		JList::unmodifiable(branches)
	}

	/// Java `@Override public boolean replaceSubBlock(IContainer oldBlock, IContainer newBlock)`.
	/// `oldBlock == thenRegion` is identity: `Container` equality compares arena IDs.
	pub fn replace_sub_block(cx: &mut Ctx<'_>, this: RegionId, old_block: Container, new_block: Container) -> bool {
		if Some(old_block) == IfRegion::data(cx, this).then_region {
			IfRegion::data_mut(cx, this).then_region = Some(new_block);
			AbstractRegion::update_parent(cx, new_block, this);
			return true;
		}
		if Some(old_block) == IfRegion::data(cx, this).else_region {
			IfRegion::data_mut(cx, this).else_region = Some(new_block);
			AbstractRegion::update_parent(cx, new_block, this);
			return true;
		}
		false
	}

	/// Java `@Override public void generate(RegionGen regionGen, ICodeWriter code) throws CodegenException`.
	pub fn generate(
		cx: &mut Ctx<'_>,
		this: RegionId,
		region_gen: &mut RegionGen,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		region_gen.make_if(cx, this, code, true)
	}

	/// Java `@Override public String baseString()`.
	pub fn base_string(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let data = IfRegion::data(cx, this);
		let then_region = data.then_region;
		let else_region = data.else_region;
		let mut sb = JStrBuilder::new();
		if let Some(then_region) = then_region {
			sb.append(&i_container::base_string(cx, then_region));
		}
		if let Some(else_region) = else_region {
			sb.append(&i_container::base_string(cx, else_region));
		}
		sb.build()
	}

	/// Java `@Override public String toString()`:
	/// `"IF " + getConditionBlocks() + " THEN: " + thenRegion + " ELSE: " + elseRegion`.
	pub fn to_jstring(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let condition_blocks: &[BlockId] = ConditionRegion::get_condition_blocks(cx, this);
		let data = IfRegion::data(cx, this);
		let mut sb = JStrBuilder::new();
		sb.append_str("IF ");
		// Java `AbstractCollection.toString()`: "[e1, e2, ...]".
		sb.append_str("[");
		for (i, block) in condition_blocks.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&BlockNode::to_jstring(cx, *block));
		}
		sb.append_str("]");
		sb.append_str(" THEN: ");
		match data.then_region {
			None => sb.append_str("null"),
			Some(then_region) => sb.append(&then_region.java_to_string(cx)),
		};
		sb.append_str(" ELSE: ");
		match data.else_region {
			None => sb.append_str("null"),
			Some(else_region) => sb.append(&else_region.java_to_string(cx)),
		};
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for IfRegion {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.condition_region.trace(m);
		self.then_region.trace(m);
		self.else_region.trace(m);
	}
}
