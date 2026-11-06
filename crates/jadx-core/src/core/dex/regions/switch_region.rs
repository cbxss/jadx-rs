// Ported from jadx-core/src/main/java/jadx/core/dex/regions/SwitchRegion.java

//! Java `public final class SwitchRegion extends AbstractRegion implements IBranchRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; chain
//! `AbstractRegion > AttrNode`. PORTING.md resolved questions 2/5: every region is one
//! `AbstractRegion` arena object whose `kind: AbstractRegionKind` names the concrete subclass;
//! `AbstractRegionKind::SwitchRegion(SwitchRegion)` carries this file's fields. Instance methods are
//! associated functions taking `cx` and `this: RegionId`.
//!
//! `CaseInfo` is a value class (TYPES.tsv scope `value`): `&self` methods.

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::instructions::switch_insn::SwitchKey;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::utils::utils;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{BlockId, RegionId, Shared};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java `public static final Object DEFAULT_CASE_KEY = new Object() { toString() -> "default" }`.
///
/// OWNERSHIP.tsv `SwitchRegion.CaseInfo.keys`: the sentinel is the `SwitchKey::Default` variant;
/// Java's identity comparison `k == DEFAULT_CASE_KEY` is `matches!(k, SwitchKey::Default)`.
pub const DEFAULT_CASE_KEY: SwitchKey = SwitchKey::Default;

/// Subclass payload of `AbstractRegion` for Java `SwitchRegion` (OWNERSHIP.tsv rows).
pub struct SwitchRegion {
	/// Java `private final BlockNode header`.
	header: BlockId,
	/// Java `private final List<CaseInfo> cases` (`ArrayList`).
	cases: JList<CaseInfo>,
}

/// Java `public static final class CaseInfo`.
pub struct CaseInfo {
	/// Java `private final List<Object> keys`.
	keys: Vec<SwitchKey>,
	/// Java `private final IContainer container`.
	container: Container,
}

impl CaseInfo {
	/// Java `public CaseInfo(List<Object> keys, IContainer container)`.
	pub fn new(keys: Vec<SwitchKey>, container: Container) -> CaseInfo {
		CaseInfo { keys, container }
	}

	/// Java `public boolean isDefaultCase()`.
	pub fn is_default_case(&self) -> bool {
		self.keys.len() == 1 && matches!(self.keys[0], SwitchKey::Default)
	}

	/// Java `public List<Object> getKeys()`.
	pub fn get_keys(&self) -> &[SwitchKey] {
		&self.keys
	}

	/// Mutating twin of `getKeys()` (SwitchOverStringVisitor adds to the returned list).
	pub fn get_keys_mut(&mut self) -> &mut Vec<SwitchKey> {
		&mut self.keys
	}

	/// Java `public IContainer getContainer()`.
	pub fn get_container(&self) -> Container {
		self.container
	}
}

impl SwitchRegion {
	/// Read this region's `SwitchRegion` payload (Java: the implicit `this` of a `SwitchRegion` method).
	fn data<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a SwitchRegion {
		match &cx.body().regions[this].kind {
			AbstractRegionKind::SwitchRegion(data) => data,
			_ => panic!("ClassCastException: region is not a SwitchRegion"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut SwitchRegion {
		match &mut cx.body_mut().regions[this].kind {
			AbstractRegionKind::SwitchRegion(data) => data,
			_ => panic!("ClassCastException: region is not a SwitchRegion"),
		}
	}

	/// Java `public SwitchRegion(IRegion parent, BlockNode header)`.
	pub fn new(cx: &mut Ctx<'_>, parent: RegionId, header: BlockId) -> RegionId {
		let region = AbstractRegion::new_kind(
			AbstractRegionKind::SwitchRegion(Box::new(SwitchRegion { header, cases: JList::new() })),
			Some(parent),
		);
		cx.body_mut().regions.alloc(region)
	}

	/// Java `public BlockNode getHeader()`.
	pub fn get_header(cx: &Ctx<'_>, this: RegionId) -> BlockId {
		SwitchRegion::data(cx, this).header
	}

	/// Java `public void addCase(List<Object> keysList, IContainer c)`.
	pub fn add_case(cx: &mut Ctx<'_>, this: RegionId, keys_list: Vec<SwitchKey>, c: Container) {
		SwitchRegion::data_mut(cx, this).cases.add(CaseInfo::new(keys_list, c));
	}

	/// Java `public List<CaseInfo> getCases()` (live internal list).
	pub fn get_cases<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a JList<CaseInfo> {
		&SwitchRegion::data(cx, this).cases
	}

	/// Mutating twin of `getCases()` (callers modify the live list / its `CaseInfo` keys).
	pub fn get_cases_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut JList<CaseInfo> {
		&mut SwitchRegion::data_mut(cx, this).cases
	}

	/// Java `public List<IContainer> getCaseContainers()`:
	/// `Utils.collectionMap(cases, caseInfo -> caseInfo.container)` — `emptyList()` when empty,
	/// otherwise a fresh `ArrayList`.
	pub fn get_case_containers(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
		let cases = &SwitchRegion::data(cx, this).cases;
		if cases.is_empty() {
			return JList::empty_list();
		}
		let mut result: JList<Container> = JList::with_capacity(cases.len());
		for case_info in cases.iter() {
			result.add(case_info.container);
		}
		result
	}

	/// Java `@Override public List<IContainer> getSubBlocks()`: unmodifiable fresh list.
	pub fn get_sub_blocks(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
		let data = SwitchRegion::data(cx, this);
		let mut all: Vec<Container> = Vec::with_capacity(data.cases.len() + 1);
		all.push(Container::BlockNode(data.header));
		for case_info in data.cases.iter() {
			all.push(case_info.container);
		}
		JList::unmodifiable(all)
	}

	/// Java `@Override public List<IContainer> getBranches()`:
	/// `Collections.unmodifiableList(getCaseContainers())`. The `IBranchRegion` contract allows null
	/// branches (`Option`); SwitchRegion's case containers are never null.
	pub fn get_branches(cx: &Ctx<'_>, this: RegionId) -> JList<Option<Container>> {
		let containers: JList<Container> = SwitchRegion::get_case_containers(cx, this);
		JList::unmodifiable(containers.into_items().into_iter().map(Some).collect::<Vec<Option<Container>>>())
	}

	/// Java `@Override public void generate(RegionGen regionGen, ICodeWriter code) throws CodegenException`.
	pub fn generate(
		cx: &mut Ctx<'_>,
		this: RegionId,
		region_gen: &mut RegionGen,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		region_gen.make_switch(cx, this, code)
	}

	/// Java `@Override public String baseString()`.
	pub fn base_string(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let header = SwitchRegion::data(cx, this).header;
		let mut sb = JStrBuilder::new();
		sb.append_str("SW:");
		sb.append(&BlockNode::base_string(cx, header));
		sb.build()
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let data = SwitchRegion::data(cx, this);
		let mut sb = JStrBuilder::new();
		sb.append_str("Switch: ").append(&BlockNode::base_string(cx, data.header));
		for case_info in data.cases.iter() {
			// Utils.collectionMap(caseInfo.getKeys(), k -> k == DEFAULT_CASE_KEY ? "default" : k.toString())
			let key_strings: JList<JStr> = if case_info.get_keys().is_empty() {
				JList::empty_list()
			} else {
				let mut result: JList<JStr> = JList::with_capacity(case_info.get_keys().len());
				for k in case_info.get_keys() {
					result.add(if matches!(k, SwitchKey::Default) {
						JStr::from("default")
					} else {
						// k.toString(): Object.toString dispatch over the SwitchKey payload
						match k {
							SwitchKey::Int(i) => JStr::from(i.to_string()),
							SwitchKey::Field(FieldInfoRef::FieldInfo(id)) => FieldInfo::to_jstring(&*cx.root, *id),
							SwitchKey::Field(FieldInfoRef::FieldNode(id)) => FieldNode::to_jstring(&*cx.root, *id),
							SwitchKey::Str(s) => s.clone(),
							SwitchKey::Default => unreachable!("handled by the DEFAULT_CASE_KEY branch"),
						}
					});
				}
				result
			};
			sb.append_str("\n case ")
				.append(&utils::list_to_string_iterable(cx, key_strings.iter()))
				.append_str(" -> ")
				.append(&case_info.get_container().java_to_string(cx));
		}
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for SwitchRegion {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.header.trace(m);
		for c in self.cases.iter() {
			c.container.trace(m);
		}
	}
}
