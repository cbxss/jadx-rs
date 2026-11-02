// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/variables/CollectUsageRegionVisitor.java

//! Java `class CollectUsageRegionVisitor extends TracedRegionVisitor` (package-private, one
//! top-level class, no nested classes).
//!
//! PORTING.md resolved question 5 (subclass mechanics): `TracedRegionVisitor` is an abstract base
//! whose one value struct carries `kind: TracedRegionVisitorKind`; this file holds the subclass
//! payload `CollectUsageRegionVisitor` (its `args` and `usageMap` fields), the subclass constructor
//! `CollectUsageRegionVisitor::new() -> TracedRegionVisitor`, and the bodies of the subclass
//! methods. The override `processBlockTraced` is an associated function taking the base. The
//! private helpers take the payload, since they are not overrides.
//!
//! `usageMap` is a `Map<SSAVar, VarUsage>` keyed by Java `SSAVar.equals` (regNum + version, not
//! identity), so the key is `SSAVarKey` (PORTING.md "Collections keyed by Java equals"). A Java
//! `null` SSA var is a valid `LinkedHashMap` key, so the key is `Option<SSAVarKey>`. This differs
//! from OWNERSHIP.tsv's `IndexMap<SsaVarId, VarUsage>`, which would use identity.
//!
//! `args` is a `List<RegisterArg>` (ArrayList) -> `JList<ArgId>` (PORTING.md ArrayList rule, the
//! same override `VarUsage` uses), not OWNERSHIP.tsv's `Vec<ArgId>`.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVarKey;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::loops::loop_type::LoopTypeKind;
use crate::core::dex::visitors::regions::traced_region_visitor::{TracedRegionVisitor, TracedRegionVisitorKind};
use crate::core::dex::visitors::regions::variables::use_place::UsePlace;
use crate::core::dex::visitors::regions::variables::var_usage::VarUsage;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId, RegionId, SsaVarId};
use crate::java::util::LinkedHashMap;
use crate::java::JList;

/// Subclass payload of `TracedRegionVisitor` (Java `CollectUsageRegionVisitor` fields).
pub struct CollectUsageRegionVisitor {
	// Java: private final List<RegisterArg> args = new ArrayList<>();
	args: JList<ArgId>,
	// Java: private final Map<SSAVar, VarUsage> usageMap = new LinkedHashMap<>();
	usage_map: LinkedHashMap<Option<SSAVarKey>, VarUsage>,
}

impl CollectUsageRegionVisitor {
	/// Java implicit `CollectUsageRegionVisitor()` constructor: `super()` (`TracedRegionVisitor()`,
	/// which creates the empty region stack), then the field initializers. Returns the base that
	/// holds this kind.
	pub fn new() -> TracedRegionVisitor {
		TracedRegionVisitor::new_kind(TracedRegionVisitorKind::CollectUsageRegionVisitor(CollectUsageRegionVisitor {
			args: JList::new(),
			usage_map: LinkedHashMap::default(),
		}))
	}

	/// Reads this subclass's payload out of the base. The base only dispatches here for its own
	/// kind, so the other arms are a Java ClassCastException.
	fn data(this: &TracedRegionVisitor) -> &CollectUsageRegionVisitor {
		match &this.kind {
			TracedRegionVisitorKind::CollectUsageRegionVisitor(data) => data,
			_ => panic!("ClassCastException: TracedRegionVisitor is not a CollectUsageRegionVisitor"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut(this: &mut TracedRegionVisitor) -> &mut CollectUsageRegionVisitor {
		match &mut this.kind {
			TracedRegionVisitorKind::CollectUsageRegionVisitor(data) => data,
			_ => panic!("ClassCastException: TracedRegionVisitor is not a CollectUsageRegionVisitor"),
		}
	}

	/// Java `public Map<SSAVar, VarUsage> getUsageMap()`: returns the live map.
	pub fn get_usage_map(this: &TracedRegionVisitor) -> &LinkedHashMap<Option<SSAVarKey>, VarUsage> {
		&Self::data(this).usage_map
	}

	/// Java `@Override public void processBlockTraced(MethodNode mth, IBlock block, IRegion curRegion)`.
	/// `mth` is unused in Java.
	pub fn process_block_traced(
		cx: &Ctx<'_>,
		this: &mut TracedRegionVisitor,
		_mth: MethodId,
		block: BlockRef,
		cur_region: RegionId,
	) {
		let use_place = UsePlace::new(cur_region, block.clone());
		Self::region_process(cx, Self::data_mut(this), &use_place);
		// JAVA: int len = block.getInstructions().size(); for (i < len) block.getInstructions().get(i)
		// re-reads the block's live list each step. Nothing in this loop changes the block's
		// instructions, so each step reads the same list.
		let len = BlockRef::get_instructions(cx, block.clone()).len();
		for i in 0..len {
			let insn = BlockRef::get_instructions(cx, block.clone())[i];
			Self::process_insn(cx, Self::data_mut(this), insn, &use_place);
		}
	}

	/// Java `private void regionProcess(UsePlace usePlace)`.
	fn region_process(cx: &Ctx<'_>, this: &mut CollectUsageRegionVisitor, use_place: &UsePlace) {
		let region = use_place.get_region();
		// Java: region instanceof LoopRegion
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
			// Java: LoopType loopType = loopRegion.getType(); loopType instanceof ForLoop
			if let Some(loop_type) = LoopRegion::get_type(cx, region) {
				if let LoopTypeKind::ForLoop(for_loop) = &loop_type.kind {
					Self::process_insn(cx, this, for_loop.get_init_insn(), use_place);
					Self::process_insn(cx, this, for_loop.get_incr_insn(), use_place);
				}
			}
		}
	}

	/// Java `void processInsn(InsnNode insn, UsePlace usePlace)` (package-private).
	pub(crate) fn process_insn(cx: &Ctx<'_>, this: &mut CollectUsageRegionVisitor, insn: InsnId, use_place: &UsePlace) {
		// JAVA: `if (insn == null) return;` is unreachable. Every caller passes an InsnNode that is
		// never null: block instruction list entries, and ForLoop.initInsn / incrInsn (OWNERSHIP.tsv
		// non-null, no @Nullable in Java).
		// result
		if let Some(result) = InsnNode::get_result(cx, insn) {
			if RegisterArg::is_register(cx, result) {
				if !cx.body().args[result].contains_a_flag(AFlag::DONT_GENERATE) {
					let usage = Self::get_usage(cx, this, RegisterArg::get_s_var(cx, result));
					usage.get_assigns_mut().add(use_place.clone());
				}
			}
		}
		// args
		this.args.clear();
		InsnNode::get_register_args(cx, insn, &mut this.args);
		// Java: for (RegisterArg arg : args). The body only touches usageMap, never args, so an
		// index cursor over the same list is the same sequence.
		for i in 0..this.args.len() {
			let arg = this.args[i];
			if !cx.body().args[arg].contains_a_flag(AFlag::DONT_GENERATE) {
				let usage = Self::get_usage(cx, this, RegisterArg::get_s_var(cx, arg));
				usage.get_uses_mut().add(use_place.clone());
			}
		}
	}

	/// Java `private VarUsage getUsage(SSAVar ssaVar)`: `usageMap.computeIfAbsent(ssaVar, VarUsage::new)`.
	/// The key is the Java `equals` key. The stored `VarUsage` keeps the first SSA var it was created
	/// for, which is what `computeIfAbsent` passes to the constructor.
	fn get_usage<'a>(
		cx: &Ctx<'_>,
		this: &'a mut CollectUsageRegionVisitor,
		ssa_var: Option<SsaVarId>,
	) -> &'a mut VarUsage {
		let key = ssa_var.map(|v| SSAVarKey::of(cx, v));
		this.usage_map.entry(key).or_insert_with(|| VarUsage::new(ssa_var))
	}
}
