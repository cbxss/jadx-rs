// Ported from jadx-core/src/main/java/jadx/core/dex/regions/Region.java

//! Java `public final class Region extends AbstractRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; chain
//! `AbstractRegion > AttrNode`. PORTING.md resolved questions 2/5: the region is one
//! `AbstractRegion` arena object whose `kind` is `AbstractRegionKind::Region(Region)`, which carries
//! this file's field. Instance methods are associated functions taking `cx` and `this: RegionId`.
//! `IRegion` / `IContainer` dispatch to these functions from `i_region.rs` and `i_container.rs`.

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::nodes::i_container::{self, Container};
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{RegionId, Shared};
use crate::java::exceptions::{throw, JavaThrowable, CONCURRENT_MODIFICATION_EXCEPTION};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Subclass payload of `AbstractRegion` for Java `Region` (OWNERSHIP.tsv `Region.blocks`).
pub struct Region {
	/// Java `private final List<IContainer> blocks` (`new ArrayList<>(1)`).
	blocks: Vec<Container>,
}

impl Region {
	/// Read this region's `Region` payload (Java: the implicit `this` of a `Region` method).
	fn data<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a Region {
		match &cx.body().regions[this].kind {
			AbstractRegionKind::Region(data) => data,
			_ => panic!("ClassCastException: region is not a Region"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut Region {
		match &mut cx.body_mut().regions[this].kind {
			AbstractRegionKind::Region(data) => data,
			_ => panic!("ClassCastException: region is not a Region"),
		}
	}

	/// Java `public Region(IRegion parent)` with a non-null parent.
	pub fn new(cx: &mut Ctx<'_>, parent: RegionId) -> RegionId {
		Self::new_opt(cx, Some(parent))
	}

	/// Java `public Region(IRegion parent)`; `parent` may be null (e.g. the method region built by
	/// `RegionMaker.makeRegion` with `stack.peekRegion()` returning null).
	pub fn new_opt(cx: &mut Ctx<'_>, parent: Option<RegionId>) -> RegionId {
		let region = AbstractRegion::new_kind(
			AbstractRegionKind::Region(Region { blocks: Vec::with_capacity(1) }),
			parent,
		);
		cx.body_mut().regions.alloc(region)
	}

	/// Java `@Override public List<IContainer> getSubBlocks()`.
	///
	/// Returns an owned snapshot of the live `blocks` list (IRegion's read use). Callers that
	/// mutate the result use `get_sub_blocks_mut`.
	pub fn get_sub_blocks(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
		JList::from(Region::data(cx, this).blocks.clone())
	}

	/// The live `blocks` list, borrowed (read-only `getSubBlocks()` callers that don't keep the
	/// list across a mutation; PORTING.md 24f C1, `i_region::sub_blocks`).
	pub fn sub_blocks_slice<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a [Container] {
		&Region::data(cx, this).blocks
	}

	/// Mutating twin of `getSubBlocks()`: the Java caller modifies the live `blocks` list
	/// (`set`, `add`, `remove`, ...).
	pub fn get_sub_blocks_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut Vec<Container> {
		&mut Region::data_mut(cx, this).blocks
	}

	/// Java `public void add(IContainer region)` (OVERLOADS.tsv: `add_i_container`).
	pub fn add_i_container(cx: &mut Ctx<'_>, this: RegionId, region: Container) {
		AbstractRegion::update_parent(cx, region, this);
		Region::data_mut(cx, this).blocks.push(region);
	}

	/// Java `@Override public void generate(RegionGen regionGen, ICodeWriter code) throws CodegenException`.
	///
	/// Java for-each over `blocks` (`ArrayList.Itr`): `hasNext` is `cursor != size`; `next` throws
	/// `ConcurrentModificationException` when the cursor is past the end. The live list is re-read
	/// on every step because `makeRegion` runs with `cx` mutable.
	pub fn generate(
		cx: &mut Ctx<'_>,
		this: RegionId,
		region_gen: &mut RegionGen,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		let mut cursor: usize = 0;
		loop {
			let len = Region::data(cx, this).blocks.len();
			if cursor == len {
				break;
			}
			if cursor > len {
				throw(JavaThrowable::without_message(&CONCURRENT_MODIFICATION_EXCEPTION));
			}
			let c = Region::data(cx, this).blocks[cursor];
			cursor += 1;
			region_gen.make_region(cx, code, c)?;
		}
		Ok(())
	}

	/// Java `@Override public boolean replaceSubBlock(IContainer oldBlock, IContainer newBlock)`.
	pub fn replace_sub_block(cx: &mut Ctx<'_>, this: RegionId, old_block: Container, new_block: Container) -> bool {
		// Java `blocks.indexOf(oldBlock)`: `equals`, which for IContainer implementors is identity.
		let index = Region::data(cx, this).blocks.iter().position(|c| *c == old_block);
		if let Some(i) = index {
			Region::data_mut(cx, this).blocks[i] = new_block;
			AbstractRegion::update_parent(cx, new_block, this);
			return true;
		}
		false
	}

	/// Java `@Override public String baseString()`.
	pub fn base_string(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let blocks = &Region::data(cx, this).blocks;
		let size = blocks.len();
		let mut sb = JStrBuilder::new();
		sb.append_char('(' as u16);
		sb.append_str(&size.to_string());
		if size > 0 {
			sb.append_char(':' as u16);
			utils::list_to_string_string_builder_iterable_string_function(
				&mut sb,
				blocks.iter(),
				&JStr::from("|"),
				|c: &Container| i_container::base_string(cx, *c),
			);
		}
		sb.append_char(')' as u16);
		sb.build()
	}

	/// Java `@Override public String toString()`: `'R' + baseString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_char('R' as u16);
		sb.append(&Region::base_string(cx, this));
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for Region {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.blocks.trace(m);
	}
}
