// Ported from jadx-core/src/main/java/jadx/core/dex/regions/TryCatchRegion.java

//! Java `public final class TryCatchRegion extends AbstractRegion implements IBranchRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; chain
//! `AbstractRegion > AttrNode`. PORTING.md resolved questions 2/5: every region is one
//! `AbstractRegion` arena object whose `kind: AbstractRegionKind` names the concrete subclass;
//! `AbstractRegionKind::TryCatchRegion(TryCatchRegion)` carries this file's fields. Instance methods
//! are associated functions taking `cx` and `this: RegionId`.

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::nodes::i_container::{self, Container};
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::utils::utils;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{HandlerId, RegionId, Shared, TryBlockId};
use crate::java::util::LinkedHashMap;
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Key of `TryCatchRegion.catchRegions` (OWNERSHIP.tsv: `IndexMap<HandlerKey, Container>`, "key uses
/// ExceptionHandler Java equals (catchTypes+offset+tryBlock)").
///
/// Java's `ExceptionHandler.equals` compares `TryCatchBlockAttr` deeply (needs `cx`), so it cannot be
/// a cx-free `Eq`. The key holds the handler ID (callers such as `RegionGen.makeTryCatch` read
/// `entry.getKey()`), and the only Java `put` site (`set_try_catch_block`) finds an existing equal key
/// with `ExceptionHandler::java_equals` before inserting, which is exactly `LinkedHashMap.put`
/// (equal key kept in place, value replaced).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HandlerKey {
	pub handler: HandlerId,
}

impl HandlerKey {
	/// The `ExceptionHandler` this key stands for (Java `entry.getKey()`).
	pub fn handler(&self) -> HandlerId {
		self.handler
	}
}

/// Subclass payload of `AbstractRegion` for Java `TryCatchRegion` (OWNERSHIP.tsv rows).
pub struct TryCatchRegion {
	/// Java `private final IContainer tryRegion`.
	try_region: Container,
	/// Java `private Map<ExceptionHandler, IContainer> catchRegions = Collections.emptyMap()`
	/// (later a `LinkedHashMap`). Never mutated while it is Java's empty map.
	catch_regions: LinkedHashMap<HandlerKey, Container>,
	/// Java `private IContainer finallyRegion` (nullable).
	finally_region: Option<Container>,
	/// Java `private TryCatchBlockAttr tryCatchBlock` (null until `setTryCatchBlock`).
	try_catch_block: Option<TryBlockId>,
}

impl TryCatchRegion {
	/// Read this region's `TryCatchRegion` payload (Java: the implicit `this`).
	fn data<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a TryCatchRegion {
		match &cx.body().regions[this].kind {
			AbstractRegionKind::TryCatchRegion(data) => data,
			_ => panic!("ClassCastException: region is not a TryCatchRegion"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut TryCatchRegion {
		match &mut cx.body_mut().regions[this].kind {
			AbstractRegionKind::TryCatchRegion(data) => data,
			_ => panic!("ClassCastException: region is not a TryCatchRegion"),
		}
	}

	/// Java `public TryCatchRegion(IRegion parent, IContainer tryRegion)`.
	pub fn new(cx: &mut Ctx<'_>, parent: RegionId, try_region: Container) -> RegionId {
		let region = AbstractRegion::new_kind(
			AbstractRegionKind::TryCatchRegion(Box::new(TryCatchRegion {
				try_region,
				catch_regions: LinkedHashMap::default(),
				finally_region: None,
				try_catch_block: None,
			})),
			Some(parent),
		);
		cx.body_mut().regions.alloc(region)
	}

	/// Java `public void setTryCatchBlock(TryCatchBlockAttr tryCatchBlock)`.
	pub fn set_try_catch_block(cx: &mut Ctx<'_>, this: RegionId, try_catch_block: TryBlockId) {
		TryCatchRegion::data_mut(cx, this).try_catch_block = Some(try_catch_block);
		let count: i32 = TryCatchBlockAttr::get_handlers_count(cx, try_catch_block);
		TryCatchRegion::data_mut(cx, this).catch_regions = LinkedHashMap::with_capacity_and_hasher(count as usize, Default::default());
		// The handlers list is not modified by the loop body: iterate a snapshot of the IDs.
		let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, try_catch_block).to_vec();
		for handler in handlers {
			let handler_region: Option<Container> =
				ExceptionHandler::get_handler_region(cx, handler).map(Container::AbstractRegion);
			if let Some(handler_region) = handler_region {
				if ExceptionHandler::is_finally(cx, handler) {
					TryCatchRegion::data_mut(cx, this).finally_region = Some(handler_region);
				} else {
					// catchRegions.put(handler, handlerRegion): keyed by ExceptionHandler.equals.
					let existing: Option<HandlerKey> = TryCatchRegion::data(cx, this)
						.catch_regions
						.keys()
						.copied()
						.find(|k| ExceptionHandler::java_equals(cx, k.handler, handler));
					let key = existing.unwrap_or(HandlerKey { handler });
					TryCatchRegion::data_mut(cx, this).catch_regions.insert(key, handler_region);
				}
			}
		}
	}

	/// Java `public IContainer getTryRegion()`.
	pub fn get_try_region(cx: &Ctx<'_>, this: RegionId) -> Container {
		TryCatchRegion::data(cx, this).try_region
	}

	/// Java `public Map<ExceptionHandler, IContainer> getCatchRegions()` (live internal map).
	pub fn get_catch_regions<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a LinkedHashMap<HandlerKey, Container> {
		&TryCatchRegion::data(cx, this).catch_regions
	}

	/// Java `public TryCatchBlockAttr getTryCatchBlock()`.
	pub fn get_try_catch_block(cx: &Ctx<'_>, this: RegionId) -> Option<TryBlockId> {
		TryCatchRegion::data(cx, this).try_catch_block
	}

	/// Java `public IContainer getFinallyRegion()`.
	pub fn get_finally_region(cx: &Ctx<'_>, this: RegionId) -> Option<Container> {
		TryCatchRegion::data(cx, this).finally_region
	}

	/// Java `public void setFinallyRegion(IContainer finallyRegion)` (no Java caller passes null).
	pub fn set_finally_region(cx: &mut Ctx<'_>, this: RegionId, finally_region: Container) {
		TryCatchRegion::data_mut(cx, this).finally_region = Some(finally_region);
	}

	/// Java `@Override public List<IContainer> getSubBlocks()`: unmodifiable fresh list.
	pub fn get_sub_blocks(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
		let data = TryCatchRegion::data(cx, this);
		let mut all: Vec<Container> = Vec::with_capacity(2 + data.catch_regions.len());
		all.push(data.try_region);
		all.extend(data.catch_regions.values().copied());
		if let Some(finally_region) = data.finally_region {
			all.push(finally_region);
		}
		JList::unmodifiable(all)
	}

	/// Java `@Override public List<IContainer> getBranches()`: `getSubBlocks()`. The `IBranchRegion`
	/// contract allows null branches (`Option`); this region's sub blocks are never null.
	pub fn get_branches(cx: &Ctx<'_>, this: RegionId) -> JList<Option<Container>> {
		let sub_blocks: JList<Container> = TryCatchRegion::get_sub_blocks(cx, this);
		JList::unmodifiable(sub_blocks.into_items().into_iter().map(Some).collect::<Vec<Option<Container>>>())
	}

	/// Java `@Override public void generate(RegionGen regionGen, ICodeWriter code) throws CodegenException`.
	pub fn generate(
		cx: &mut Ctx<'_>,
		this: RegionId,
		region_gen: &mut RegionGen,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		region_gen.make_try_catch(cx, this, code)
	}

	/// Java `@Override public String baseString()`.
	pub fn base_string(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let try_region = TryCatchRegion::data(cx, this).try_region;
		i_container::base_string(cx, try_region)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let data = TryCatchRegion::data(cx, this);
		let mut sb = JStrBuilder::new();
		sb.append_str("Try: ").append(&data.try_region.java_to_string(cx));
		if !data.catch_regions.is_empty() {
			sb.append_str(" catches: ").append(&utils::list_to_string_iterable_function(
				data.catch_regions.values().copied(),
				|c| c.java_to_string(cx),
			));
		}
		if let Some(finally_region) = data.finally_region {
			sb.append_str(" finally: ").append(&finally_region.java_to_string(cx));
		}
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for TryCatchRegion {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.try_region.trace(m);
		for (k, c) in self.catch_regions.iter() {
			k.handler.trace(m);
			c.trace(m);
		}
		self.finally_region.trace(m);
		self.try_catch_block.trace(m);
	}
}
