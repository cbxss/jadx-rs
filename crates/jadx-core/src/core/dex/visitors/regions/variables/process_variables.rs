// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/variables/ProcessVariables.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::nodes::declare_variables_attr::DeclareVariablesAttr;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::{SSAVar, SSAVarKey};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::regions::variables::collect_usage_region_visitor::CollectUsageRegionVisitor;
use crate::core::dex::visitors::regions::variables::use_place::UsePlace;
use crate::core::dex::visitors::regions::variables::var_usage::VarUsage;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::utils::list_utils;
use crate::core::utils::region_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{Arena, ArgId, AttrRef, BodyRef, ClassId, CodeVarId, InsnContainerId, InsnId, MethodId, RegionId, SsaVarId};
use crate::java::exceptions::JResult;
use crate::java::util::LinkedHashMap;
use crate::java::{JList, JStr, JStrBuilder};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(ProcessVariables.class);
// The logger is the tracing backend at its use site (declareVarInRegion).

/// Java `public class ProcessVariables extends AbstractVisitor`. No fields.
pub struct ProcessVariables;

impl ProcessVariables {
	/// Java implicit default constructor `new ProcessVariables()`.
	pub fn new() -> ProcessVariables {
		ProcessVariables
	}
}

/// Java `Object.getClass()` for `ProcessVariables`.
impl crate::java::JavaObject for ProcessVariables {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.regions.variables.ProcessVariables"
	}
}

impl IDexTreeVisitor for ProcessVariables {
	/// Java `AbstractVisitor.getName()`: `getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ProcessVariables")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) || MethodNode::get_s_vars(cx, mth).is_empty() {
			return Ok(());
		}
		remove_unused_results(cx, mth);

		let code_vars: JList<CodeVarId> = self.collect_code_vars(cx, mth);
		if code_vars.is_empty() {
			return Ok(());
		}
		self.check_code_vars(cx, mth, &code_vars);
		// TODO: reduce code vars by name if debug info applied (need checks for variable scopes)

		// collect all variables usage
		let mut usage_collector = CollectUsageRegionVisitor::new();
		depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut usage_collector);
		let ssa_usage_map = CollectUsageRegionVisitor::get_usage_map(&usage_collector);
		if ssa_usage_map.is_empty() {
			return Ok(());
		}

		let code_var_usage: LinkedHashMap<CodeVarId, JList<&VarUsage>> =
			self.merge_usage_maps(cx, &code_vars, ssa_usage_map);

		for (code_var, usage_list) in code_var_usage.iter() {
			self.declare_var(cx, mth, *code_var, usage_list);
		}
		Ok(())
	}
}

/// Java `private static void removeUnusedResults(MethodNode mth)`.
fn remove_unused_results(cx: &mut Ctx<'_>, mth: MethodId) {
	depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut RemoveUnusedResultsVisitor);
}

/// Java anonymous `new AbstractRegionVisitor() { .. }` in `removeUnusedResults`. Stateless.
///
/// `AbstractRegionVisitor`'s inherited defaults (`enterRegion` returns `true`, `leaveRegion` does
/// nothing) are spelled out in the `IRegionVisitor` impl.
struct RemoveUnusedResultsVisitor;

impl IRegionVisitor for RemoveUnusedResultsVisitor {
	/// Java `@Override public void processBlock(MethodNode mth, IBlock container)`.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		// JAVA: for-each over container.getInstructions(); the body changes insn results and
		// flags, never the block's instruction list.
		let insns: Vec<InsnId> = BlockRef::get_instructions(cx, container.clone()).to_vec();
		for insn in insns {
			let result_arg: Option<ArgId> = InsnNode::get_result(cx, insn);
			let Some(result_arg) = result_arg else {
				continue;
			};
			let ssa_var: Option<SsaVarId> = RegisterArg::get_s_var(cx, result_arg);
			if self.is_var_unused(cx, mth, ssa_var) {
				let mut remove = false;
				if InsnNode::can_remove_result(cx, insn) {
					// remove unused result
					remove = true;
				} else if self.can_remove_insn(cx, insn) {
					// remove whole insn
					cx.body_mut().insns[insn].add_a_flag(AFlag::REMOVE);
					cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
					remove = true;
				}
				if remove {
					InsnNode::set_result(cx, insn, None);
					// JAVA: mth.removeSVar(ssaVar) with a null ssaVar is `sVars.remove(null)`, a no-op.
					if let Some(ssa_var) = ssa_var {
						MethodNode::remove_s_var(cx, mth, ssa_var);
					}
					let ssa_var = ssa_var.expect(
						"NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.SSAVar.getUseList()\" because \"ssaVar\" is null",
					);
					// JAVA: for-each over ssaVar.getUseList(); resetSSAVar only nulls the arg's
					// sVar field and does not touch the use list.
					let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
					for arg in use_list {
						RegisterArg::reset_ssa_var(cx, arg);
					}
				}
			}
		}
	}

	/// `AbstractRegionVisitor.enterRegion` default.
	fn enter_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) -> bool {
		true
	}

	/// `AbstractRegionVisitor.leaveRegion` default.
	fn leave_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {}
}

impl RemoveUnusedResultsVisitor {
	/// Remove insn if a result is not used
	fn can_remove_insn(&self, cx: &Ctx<'_>, insn: InsnId) -> bool {
		if InsnNode::is_const_insn(cx, insn) {
			return true;
		}
		match InsnNode::get_type(cx, insn) {
			InsnType::CAST | InsnType::CHECK_CAST => true,
			_ => false,
		}
	}

	/// Java `private boolean isVarUnused(MethodNode mth, @Nullable SSAVar ssaVar)`.
	fn is_var_unused(&self, cx: &mut Ctx<'_>, mth: MethodId, ssa_var: Option<SsaVarId>) -> bool {
		let Some(ssa_var) = ssa_var else {
			return true;
		};
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
		if use_list.is_empty() {
			return true;
		}
		if SSAVar::is_used_in_phi(cx, ssa_var) {
			return false;
		}
		// JAVA: ListUtils.allMatch(useList, ..); isArgUnused may flag args but never changes the
		// use list, so a snapshot is the same sequence.
		list_utils::all_match(&use_list, |arg| self.is_arg_unused(cx, mth, *arg))
	}

	/// Java `private boolean isArgUnused(MethodNode mth, RegisterArg arg)`.
	fn is_arg_unused(&self, cx: &mut Ctx<'_>, _mth: MethodId, arg: ArgId) -> bool {
		if cx.body().args[arg].contains_a_flag(AFlag::REMOVE) {
			return true;
		}
		// check constructors for removed args
		let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
		if let Some(parent_insn) = parent_insn {
			if InsnNode::get_type(cx, parent_insn) == InsnType::CONSTRUCTOR
				&& cx.body().insns[parent_insn].contains_i_jadx_attr_type(&a_type::METHOD_DETAILS)
			{
				// Java: mth.root().getMethodUtils().resolveMethod((ConstructorInsn) parentInsn).
				// The type check above guarantees the ConstructorInsn kind; the ID is unchanged.
				// MethodUtils is stateless (Clone); clone it to release the borrow of cx.root.
				let method_utils = cx.root.get_method_utils().clone();
				let resolve_mth: Option<MethodId> = method_utils.resolve_method(cx, parent_insn);
				if let Some(resolve_mth) = resolve_mth {
					if cx.root.arenas.methods[resolve_mth].contains_i_jadx_attr_type(&a_type::SKIP_MTH_ARGS) {
						let insn_pos: i32 = InsnNode::get_arg_index(cx, parent_insn, arg);
						// Java `arg.sameType(mthArg)` reads `arg.getType()` from this body.
						let arg_type: ArgType = RegisterArg::get_type(cx, arg);
						// The resolved method's argument registers live in its own body, which may
						// belong to another decompilation unit (its top-level class).
						let removed_same_type: bool = if cx.unit.has_body(cx.root, resolve_mth) {
							resolved_arg_removed_same_type(cx, resolve_mth, insn_pos, &arg_type)
						} else {
							let resolve_cls: ClassId = MethodNode::get_parent_class(&*cx.root, resolve_mth);
							let unit_id = cx.root.get_class_unit(resolve_cls);
							if unit_id == cx.unit.id {
								// Same unit, body never loaded: getArgRegs throws
								// "Method arg registers not loaded".
								resolved_arg_removed_same_type(cx, resolve_mth, insn_pos, &arg_type)
							} else {
								// Another unit (possibly one parked by an enclosing with_unit): with_unit checks it
								// out and puts both units back on unwind.
								cx.with_unit(unit_id, |ocx| resolved_arg_removed_same_type(ocx, resolve_mth, insn_pos, &arg_type))
							}
						};
						if removed_same_type {
							cx.body_mut().args[arg].add_a_flag(AFlag::DONT_GENERATE);
							return true;
						}
					}
				}
			}
		}
		false
	}
}

/// Java (ProcessVariables.java:146-150), run in the unit holding `resolve_mth`'s body:
/// `List<RegisterArg> mthArgs = resolveMth.getArgRegs(); if (0 <= insnPos && insnPos < mthArgs.size())
/// { RegisterArg mthArg = mthArgs.get(insnPos); if (mthArg.contains(AFlag.REMOVE) && arg.sameType(mthArg)) .. }`.
/// `arg_type` is `arg.getType()` read from the caller's body. `RegisterArg.sameType(InsnArg)`
/// (RegisterArg.java:188) is `this.getType().equals(arg.getType())`; keep it in step with that.
fn resolved_arg_removed_same_type(cx: &mut Ctx<'_>, resolve_mth: MethodId, insn_pos: i32, arg_type: &ArgType) -> bool {
	let mth_args: Vec<ArgId> = MethodNode::get_arg_regs(&cx.for_mth(resolve_mth), resolve_mth).to_vec();
	if 0 <= insn_pos && (insn_pos as usize) < mth_args.len() {
		let mth_arg: ArgId = mth_args[insn_pos as usize];
		if cx.body_of(resolve_mth).args[mth_arg].contains_a_flag(AFlag::REMOVE) {
			// A null arg type is equals(null), which is false.
			return InsnArg::get_type(&cx.for_mth(resolve_mth), mth_arg).is_some_and(|other| *arg_type == other);
		}
	}
	false
}

/// `BodyRef` epoch check (PORTING.md: "check `epoch` on use"). Java holds the SSAVar object
/// itself, so a stale reference has no Java equivalent: fail loudly.
fn check_body_ref(cx: &Ctx<'_>, r: &BodyRef<SsaVarId>) {
	assert!(cx.body_of(r.mth).epoch == r.epoch, "stale BodyRef<SsaVarId> in CodeVar.ssaVars");
}

impl ProcessVariables {
	/// Java `private void checkCodeVars(MethodNode mth, List<CodeVar> codeVars)`.
	fn check_code_vars(&self, cx: &mut Ctx<'_>, mth: MethodId, code_vars: &JList<CodeVarId>) {
		let mut unknown_types_count: i32 = 0;
		for code_var in code_vars.iter().copied() {
			let code_var_type: Option<ArgType> = CodeVar::get_type(cx, code_var);
			match code_var_type {
				None => {
					CodeVar::set_type(cx, code_var, Some(arg_type::UNKNOWN.clone()));
					unknown_types_count = unknown_types_count.wrapping_add(1);
				}
				Some(code_var_type) => {
					// JAVA: codeVar.getSsaVars().forEach(..); the lambda only adds warnings.
					let ssa_vars: Vec<BodyRef<SsaVarId>> = CodeVar::get_ssa_vars(cx, code_var).to_vec();
					for ssa_var in ssa_vars {
						check_body_ref(cx, &ssa_var);
						let ssa_type: Option<ArgType> = SSAVar::get_immutable_type(&cx.for_mth(ssa_var.mth), ssa_var.id);
						if let Some(ssa_type) = ssa_type {
							if ssa_type.is_type_known() {
								let root = &*cx.root;
								let comparator = root.get_type_update().get_type_compare();
								let result: TypeCompareEnum =
									comparator.get_ref().compare_types_arg_type_arg_type(root, &ssa_type, &code_var_type);
								if result == TypeCompareEnum::CONFLICT || result.is_narrow() {
									let detailed = SSAVar::get_detailed_var_info(&cx.for_mth(ssa_var.mth), ssa_var.id, mth);
									let mut msg = JStrBuilder::new();
									msg.append_str("Incorrect type for immutable var: ssa=");
									msg.append(&ssa_type.to_jstring());
									msg.append_str(", code=");
									msg.append(&code_var_type.to_jstring());
									msg.append_str(", for ");
									msg.append(&detailed);
									NotificationAttrNode::add_warn(&mut *cx.root, mth, msg.build());
								}
							}
						}
					}
				}
			}
		}
		if unknown_types_count != 0 {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unknown variable types count: ");
			msg.append_str(&unknown_types_count.to_string());
			NotificationAttrNode::add_warn(&mut *cx.root, mth, msg.build());
		}
	}

	/// Java `private void declareVar(MethodNode mth, CodeVar codeVar, List<VarUsage> usageList)`.
	fn declare_var(&self, cx: &mut Ctx<'_>, mth: MethodId, code_var: CodeVarId, usage_list: &JList<&VarUsage>) {
		if CodeVar::is_declared(cx, code_var) {
			return;
		}

		let mut merged_usage = VarUsage::new(None);
		for var_usage in usage_list.iter() {
			merged_usage.get_assigns_mut().add_all(var_usage.get_assigns().iter().cloned());
			merged_usage.get_uses_mut().add_all(var_usage.get_uses().iter().cloned());
		}
		if merged_usage.get_assigns().is_empty() && merged_usage.get_uses().is_empty() {
			return;
		}

		// check if variable can be declared at one of assigns
		if self.check_declare_at_assign_list_var_usage(cx, usage_list, &merged_usage) {
			return;
		}
		// TODO: search closest region for declare

		// region not found, declare at method start
		// Java passes a possibly-null region; it is dereferenced only inside declareVarInRegion.
		let region: Option<Container> = MethodNode::get_region(cx, mth).map(Container::AbstractRegion);
		declare_var_in_region(cx, region, code_var);
	}

	/// Java `private List<CodeVar> collectCodeVars(MethodNode mth)`.
	fn collect_code_vars(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JList<CodeVarId> {
		// Java: Map<CodeVar, List<SSAVar>> codeVars = new LinkedHashMap<>(); CodeVar has identity
		// equality, so the key is the ID.
		let mut code_vars: LinkedHashMap<CodeVarId, JList<SsaVarId>> = LinkedHashMap::default();
		// JAVA: for-each over mth.getSVars(); the body does not change the list.
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for ssa_var in s_vars {
			if CodeVar::is_this(cx, SSAVar::get_code_var(cx, ssa_var)) {
				continue;
			}
			let code_var = SSAVar::get_code_var(cx, ssa_var);
			let list = code_vars.entry(code_var).or_insert_with(JList::new);
			list.add(ssa_var);
		}

		// JAVA: for-each over codeVars.entrySet(); the body changes code vars and SSA vars,
		// never the map.
		let entries: Vec<(CodeVarId, Vec<SsaVarId>)> =
			code_vars.iter().map(|(k, v)| (*k, v.iter().copied().collect())).collect();
		for (code_var, list) in entries {
			for ssa_var in list.iter().copied() {
				let local_code_var = SSAVar::get_code_var(cx, ssa_var);
				CodeVar::merge_flags_from(cx, code_var, local_code_var);
			}
			if list.len() > 1 {
				for ssa_var in list.iter().copied() {
					SSAVar::set_code_var(cx, ssa_var, code_var);
				}
			}
			// Java: codeVar.setSsaVars(list) stores the map's ArrayList; nothing reads the map's
			// list afterwards, so the code var gets its own list of the same SSA vars.
			let epoch = cx.body_of(mth).epoch;
			let mut ssa_list: JList<BodyRef<SsaVarId>> = JList::with_capacity(list.len());
			for ssa_var in list.iter().copied() {
				ssa_list.add(BodyRef { mth, epoch, id: ssa_var });
			}
			CodeVar::set_ssa_vars(cx, code_var, ssa_list);
		}
		let mut result: JList<CodeVarId> = JList::with_capacity(code_vars.len());
		for code_var in code_vars.keys() {
			result.add(*code_var);
		}
		result
	}

	/// Java `private Map<CodeVar, List<VarUsage>> mergeUsageMaps(List<CodeVar> codeVars,
	/// Map<SSAVar, VarUsage> ssaUsageMap)`. The returned lists hold the same `VarUsage` objects as
	/// the usage map (borrowed).
	fn merge_usage_maps<'u>(
		&self,
		cx: &mut Ctx<'_>,
		code_vars: &JList<CodeVarId>,
		ssa_usage_map: &'u LinkedHashMap<Option<SSAVarKey>, VarUsage>,
	) -> LinkedHashMap<CodeVarId, JList<&'u VarUsage>> {
		let mut code_var_usage: LinkedHashMap<CodeVarId, JList<&'u VarUsage>> =
			LinkedHashMap::with_capacity_and_hasher(code_vars.len(), Default::default());
		for code_var in code_vars.iter().copied() {
			let mut list: JList<&'u VarUsage> = JList::new();
			let ssa_vars: Vec<BodyRef<SsaVarId>> = CodeVar::get_ssa_vars(cx, code_var).to_vec();
			for ssa_var in ssa_vars {
				check_body_ref(cx, &ssa_var);
				// Java: ssaUsageMap.get(ssaVar) looks up by SSAVar.equals/hashCode.
				let key = Some(SSAVarKey::of(&cx.for_mth(ssa_var.mth), ssa_var.id));
				let usage: Option<&'u VarUsage> = ssa_usage_map.get(&key);
				if let Some(usage) = usage {
					list.add(usage);
				}
			}
			code_var_usage.insert(code_var, utils::lock_list(list));
		}
		code_var_usage
	}

	/// Java `private boolean checkDeclareAtAssign(List<VarUsage> list, VarUsage mergedUsage)`.
	fn check_declare_at_assign_list_var_usage(
		&self,
		cx: &mut Ctx<'_>,
		list: &JList<&VarUsage>,
		merged_usage: &VarUsage,
	) -> bool {
		if merged_usage.get_assigns().is_empty() {
			return false;
		}
		// PORTING.md 29 H2: the candidate search below only reads (`canDeclareAt` takes `&Ctx`)
		// until its first success. Its scratch data is built here, once per search: the
		// deduplicated `new HashSet<>(usePlaces)` of `mergedUsage`'s two lists, and the parent
		// chains of those use places numbered as a forest. `ChainForest` borrows the region arena,
		// so the borrow checker proves no region changes while it is alive; it is last used in
		// the candidate test, before `checkDeclareAtAssign(var)` takes `&mut Ctx`.
		let search: Option<DeclareSearch<'_>> = DeclareSearch::new(cx, merged_usage);
		let Some(search) = search else {
			// a use-place chain meets a freed region or a parent cycle: Java's code, call for call
			for u in list.iter() {
				for assign in u.get_assigns().iter() {
					if can_declare_at(cx, merged_usage, assign) {
						return check_declare_at_assign_ssa_var(cx, u.get_var().expect("NPE: VarUsage.getVar() is null"));
					}
				}
			}
			return false;
		};
		let mut found: Option<SsaVarId> = None;
		'search: for u in list.iter() {
			for assign in u.get_assigns().iter() {
				if search.can_declare_at(cx, merged_usage, assign) {
					found = Some(u.get_var().expect("NPE: VarUsage.getVar() is null"));
					break 'search;
				}
			}
		}
		drop(search);
		match found {
			Some(var) => check_declare_at_assign_ssa_var(cx, var),
			None => false,
		}
	}
}

/// Java `private static boolean canDeclareAt(VarUsage usage, UsePlace usePlace)`, line for line:
/// the fallback of `DeclareSearch` (PORTING.md 29 H2) and the reference of its tests.
fn can_declare_at(cx: &Ctx<'_>, usage: &VarUsage, use_place: &UsePlace) -> bool {
	let region: RegionId = use_place.get_region();
	// workaround for declare variables used in several loops
	if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
		for use_ in usage.get_assigns().iter() {
			if !region_utils::is_region_contains_region(cx, Some(Container::AbstractRegion(region)), Some(use_.get_region())) {
				return false;
			}
		}
	}
	// can't declare in else-if chain between 'else' and next 'if'
	if cx.body().regions[region].contains_a_flag(AFlag::ELSE_IF_CHAIN) {
		return false;
	}
	is_all_use_after(cx, use_place, usage.get_assigns()) && is_all_use_after(cx, use_place, usage.get_uses())
}

/// Not Java (PORTING.md 29 H2): the parent chains `p.region, p.region.getParent(), ..., root` of
/// a set of use places, as a forest numbered by one DFS. `a` is on `b`'s chain (`b` included)
/// iff `tin[a] <= tin[b] <= last[a]`. Every chain is complete up to its root, so a region outside
/// the forest is on none of them. Scratch data of one algorithm run (PORTING.md 21c): it holds
/// `&'a` the region arena, so the arena cannot change while it exists.
struct ChainForest<'a> {
	regions: &'a Arena<RegionId, AbstractRegion>,
	/// region -> forest node. Lookup only, never iterated.
	node: std::collections::HashMap<RegionId, u32, crate::java::util::FxBuildHasher>,
	tin: Vec<u32>,
	last: Vec<u32>,
	/// the top of the node's chain (`getParent() == null`)
	root: Vec<RegionId>,
}

const NO_NODE: u32 = u32::MAX;

impl<'a> ChainForest<'a> {
	/// The forest of the chains of `starts`, or `None` when one chain reads a freed region or
	/// runs into a parent cycle (Java's walks there panic or may not end; the caller then runs
	/// Java's code).
	fn new(regions: &'a Arena<RegionId, AbstractRegion>, starts: impl Iterator<Item = RegionId>) -> Option<ChainForest<'a>> {
		let mut node: std::collections::HashMap<RegionId, u32, crate::java::util::FxBuildHasher> = Default::default();
		let mut ids: Vec<RegionId> = Vec::new();
		let mut parent: Vec<u32> = Vec::new();
		// the walk that added the node: meeting a node of the current walk is a cycle
		let mut walk_of: Vec<u32> = Vec::new();
		for (w, start) in starts.enumerate() {
			let w = w as u32;
			let mut x: RegionId = start;
			let mut prev: u32 = NO_NODE;
			loop {
				if let Some(&n) = node.get(&x) {
					if walk_of[n as usize] == w {
						return None;
					}
					if prev != NO_NODE {
						parent[prev as usize] = n;
					}
					break;
				}
				let r: &AbstractRegion = regions.try_get(x)?;
				let n = ids.len() as u32;
				ids.push(x);
				parent.push(NO_NODE);
				walk_of.push(w);
				node.insert(x, n);
				if prev != NO_NODE {
					parent[prev as usize] = n;
				}
				prev = n;
				match r.parent() {
					Some(p) => x = p,
					None => break,
				}
			}
		}
		drop(walk_of);
		let len = ids.len();
		// children in CSR form, then one iterative DFS per root
		let mut start: Vec<u32> = vec![0; len + 1];
		for &p in &parent {
			if p != NO_NODE {
				start[p as usize + 1] += 1;
			}
		}
		for i in 0..len {
			start[i + 1] += start[i];
		}
		let mut fill: Vec<u32> = start[..len].to_vec();
		let mut children: Vec<u32> = vec![0; start[len] as usize];
		for (i, &p) in parent.iter().enumerate() {
			if p != NO_NODE {
				children[fill[p as usize] as usize] = i as u32;
				fill[p as usize] += 1;
			}
		}
		drop(fill);
		let mut tin: Vec<u32> = vec![0; len];
		let mut last: Vec<u32> = vec![0; len];
		let mut root: Vec<RegionId> = ids.clone();
		let mut timer: u32 = 0;
		let mut stack: Vec<(u32, u32)> = Vec::new();
		for r in 0..len {
			if parent[r] != NO_NODE {
				continue;
			}
			tin[r] = timer;
			timer += 1;
			stack.push((r as u32, start[r]));
			while let Some(top) = stack.last_mut() {
				let n = top.0 as usize;
				if top.1 < start[n + 1] {
					let c = children[top.1 as usize] as usize;
					top.1 += 1;
					tin[c] = timer;
					root[c] = ids[r];
					timer += 1;
					stack.push((c as u32, start[c]));
				} else {
					last[n] = timer - 1;
					stack.pop();
				}
			}
		}
		// every walk ended at a root or joined an earlier, complete walk
		debug_assert_eq!(timer as usize, len);
		Some(ChainForest { regions, node, tin, last, root })
	}

	/// The forest node of a chain start (`starts` contained `r`).
	fn node_of(&self, r: RegionId) -> u32 {
		self.node[&r]
	}

	/// Java `isRegionContainsRegion(container, region)` for a non-null region `container` and a
	/// chain start `region` (forest node `b`): true when `container` is on the chain; else, when
	/// the chain's root has `EXC_HANDLER`, the unchanged `isRegionContainsExcHandlerRegion(
	/// container, root)`; else false. That is the walk's answer, with the walk's (pure) reads.
	fn contains(&self, cx: &Ctx<'_>, container: RegionId, b: u32) -> bool {
		if let Some(&a) = self.node.get(&container) {
			let tb = self.tin[b as usize];
			if self.tin[a as usize] <= tb && tb <= self.last[a as usize] {
				return true;
			}
		}
		let root: RegionId = self.root[b as usize];
		if self.regions[root].contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
			return region_utils::is_region_contains_exc_handler_region(cx, Some(Container::AbstractRegion(container)), root);
		}
		false
	}
}

/// Not Java (PORTING.md 29 H2): scratch data of one `checkDeclareAtAssign(list, mergedUsage)`
/// candidate search. `assigns` / `uses` are `isAllUseAfter`'s `new HashSet<>(usePlaces)` of
/// `mergedUsage.getAssigns()` / `getUses()` (`dedupe_use_places`), each with the forest node of
/// its region; `forest` holds the chains of every use place of both lists.
struct DeclareSearch<'a> {
	forest: ChainForest<'a>,
	assigns: Vec<(&'a UsePlace, u32)>,
	uses: Vec<(&'a UsePlace, u32)>,
}

impl<'a> DeclareSearch<'a> {
	fn new(cx: &'a Ctx<'_>, merged_usage: &'a VarUsage) -> Option<DeclareSearch<'a>> {
		let forest = ChainForest::new(
			&cx.body().regions,
			merged_usage.get_assigns().iter().chain(merged_usage.get_uses().iter()).map(|p| p.get_region()),
		)?;
		let with_node = |list: Vec<&'a UsePlace>| -> Vec<(&'a UsePlace, u32)> {
			list.into_iter().map(|p| (p, forest.node_of(p.get_region()))).collect()
		};
		let assigns = with_node(dedupe_use_places(cx, merged_usage.get_assigns()));
		let uses = with_node(dedupe_use_places(cx, merged_usage.get_uses()));
		Some(DeclareSearch { forest, assigns, uses })
	}

	/// Java `canDeclareAt(usage, usePlace)`, `usage` the `mergedUsage` this search was built
	/// from. Same answer and the same (absent) side effects.
	fn can_declare_at(&self, cx: &Ctx<'_>, usage: &VarUsage, use_place: &UsePlace) -> bool {
		let regions = self.forest.regions;
		let region: RegionId = use_place.get_region();
		// workaround for declare variables used in several loops
		if matches!(regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
			for use_ in usage.get_assigns().iter() {
				if !self.forest.contains(cx, region, self.forest.node_of(use_.get_region())) {
					return false;
				}
			}
		}
		// can't declare in else-if chain between 'else' and next 'if'
		if regions[region].contains_a_flag(AFlag::ELSE_IF_CHAIN) {
			return false;
		}
		self.is_all_use_after(cx, use_place, &self.assigns) && self.is_all_use_after(cx, use_place, &self.uses)
	}

	/// Java `isAllUseAfter(checkPlace, usePlaces)`, `to_check` its `new HashSet<>(usePlaces)`.
	/// Java's `removeIf` loop returns `blockFound && every p in toCheck is contained in some
	/// subBlock at index >= k`, `k` the first index with `subBlock == block`. This decides that
	/// `p` by `p`, each against the sub-blocks from `k` in order with the same
	/// `isContainerContainsUsePlace`, and stops at the first `p` no sub-block contains.
	fn is_all_use_after(&self, cx: &Ctx<'_>, check_place: &UsePlace, to_check: &[(&UsePlace, u32)]) -> bool {
		let region: RegionId = check_place.get_region();
		let block: BlockRef = check_place.get_block();
		let sub_blocks: Vec<Container> = i_region::sub_blocks(cx, region).collect();
		let Some(k) = sub_blocks.iter().position(|sub_block| container_is_block(sub_block, &block)) else {
			return false;
		};
		let after: &[Container] = &sub_blocks[k..];
		for (use_place, b) in to_check {
			let use_block: BlockRef = use_place.get_block();
			let contained = after.iter().any(|sub_block| {
				// Java `isContainerContainsUsePlace(subBlock, usePlace)`
				container_is_block(sub_block, &use_block)
					|| matches!(sub_block, Container::AbstractRegion(sub_region) if self.forest.contains(cx, *sub_region, *b))
			});
			if !contained {
				return false;
			}
		}
		true
	}
}

/// Java `new HashSet<>(usePlaces)` as `isAllUseAfter` builds it: the first of each
/// `UsePlace.equals` class, in list order. The key is region identity plus `IBlock.equals`
/// (`BlockNode`: `cid`; `InsnContainer`: identity).
fn dedupe_use_places<'a>(cx: &Ctx<'_>, use_places: &'a [UsePlace]) -> Vec<&'a UsePlace> {
	let mut to_check: Vec<&UsePlace> = Vec::with_capacity(use_places.len());
	// Membership only, never iterated: hashed with `FxHasher` (24g C7).
	let mut seen: std::collections::HashSet<(RegionId, Result<i32, InsnContainerId>), crate::java::util::FxBuildHasher> =
		std::collections::HashSet::with_capacity_and_hasher(use_places.len(), Default::default());
	for p in use_places {
		let block_key = match p.get_block() {
			BlockRef::BlockNode(b) => Ok(BlockNode::get_c_id(cx, b)),
			BlockRef::InsnContainer(c) => Err(c),
		};
		if seen.insert((p.get_region(), block_key)) {
			to_check.push(p);
		}
	}
	to_check
}

/// Check if all {@code usePlaces} are after {@code checkPlace}
///
/// Java `isAllUseAfter`, line for line: the fallback path (PORTING.md 29 H2) and the reference of
/// the `DeclareSearch` tests.
fn is_all_use_after(cx: &Ctx<'_>, check_place: &UsePlace, use_places: &[UsePlace]) -> bool {
	let region: RegionId = check_place.get_region();
	let block: BlockRef = check_place.get_block();
	// Java: Set<UsePlace> toCheck = new HashSet<>(usePlaces), keyed by UsePlace.equals/hashCode.
	// Only membership and emptiness are observed (removeIf over every element, then isEmpty), so
	// iteration order is irrelevant; duplicates by Java equals are collapsed as the set would (first
	// one kept). The set key is the `UsePlace.equals` key: region identity plus `IBlock.equals`
	// (`BlockNode`: `cid`; `InsnContainer`: identity).
	let mut to_check: Vec<&UsePlace> = Vec::with_capacity(use_places.len());
	// Membership only, never iterated: hashed with `FxHasher` (24g C7).
	let mut seen: std::collections::HashSet<(RegionId, Result<i32, InsnContainerId>), crate::java::util::FxBuildHasher> =
		std::collections::HashSet::with_capacity_and_hasher(use_places.len(), Default::default());
	for p in use_places {
		let block_key = match p.get_block() {
			BlockRef::BlockNode(b) => Ok(BlockNode::get_c_id(cx, b)),
			BlockRef::InsnContainer(c) => Err(c),
		};
		if seen.insert((p.get_region(), block_key)) {
			to_check.push(p);
		}
	}
	let mut block_found = false;
	// Borrowed `getSubBlocks()` (24g C7): the loop only reads.
	// Resolved once: `isRegionContainsRegion` walks `getParent()` (field reads in Java) for every
	// subBlock x usePlace pair.
	let regions = &cx.body().regions;
	for sub_block in i_region::sub_blocks(cx, region) {
		let sub_block = &sub_block;
		if !block_found && container_is_block(sub_block, &block) {
			block_found = true;
		}
		if block_found {
			to_check.retain(|use_place| !is_container_contains_use_place(cx, regions, sub_block, use_place));
			if to_check.is_empty() {
				return true;
			}
		}
	}
	false
}

/// Java `private static boolean isContainerContainsUsePlace(IContainer subBlock, UsePlace usePlace)`.
/// `regions` is `&cx.body().regions`, resolved by the caller.
fn is_container_contains_use_place(
	cx: &Ctx<'_>,
	regions: &Arena<RegionId, AbstractRegion>,
	sub_block: &Container,
	use_place: &UsePlace,
) -> bool {
	if container_is_block(sub_block, &use_place.get_block()) {
		return true;
	}
	if let Container::AbstractRegion(sub_region) = sub_block {
		// TODO: make index for faster check
		return region_utils::is_region_contains_region_in(
			cx,
			regions,
			Some(Container::AbstractRegion(*sub_region)),
			Some(use_place.get_region()),
		);
	}
	false
}

/// Java `IContainer == IBlock` identity: same variant and same ID.
fn container_is_block(container: &Container, block: &BlockRef) -> bool {
	match (container, block) {
		(Container::BlockNode(a), BlockRef::BlockNode(b)) => a == b,
		(Container::InsnContainer(a), BlockRef::InsnContainer(b)) => a == b,
		_ => false,
	}
}

/// Java `private static boolean checkDeclareAtAssign(SSAVar var)`.
fn check_declare_at_assign_ssa_var(cx: &mut Ctx<'_>, var: SsaVarId) -> bool {
	let arg: ArgId = SSAVar::get_assign(cx, var);
	let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
	let Some(parent_insn) = parent_insn else {
		return false;
	};
	if cx.body().insns[parent_insn].contains_a_flag(AFlag::WRAPPED)
		|| InsnNode::get_type(cx, parent_insn) == InsnType::PHI
	{
		return false;
	}
	// Java: arg.equals(parentInsn.getResult()); equals(null) is false.
	let equal = match InsnNode::get_result(cx, parent_insn) {
		None => false,
		Some(result) => RegisterArg::java_equals(cx, arg, result),
	};
	if !equal {
		return false;
	}
	cx.body_mut().insns[parent_insn].add_a_flag(AFlag::DECLARE_VAR);
	let code_var = SSAVar::get_code_var(cx, var);
	CodeVar::set_declared(cx, code_var, true);
	true
}

/// Java `private static void declareVarInRegion(IContainer region, CodeVar var)`.
fn declare_var_in_region(cx: &mut Ctx<'_>, region: Option<Container>, var: CodeVarId) {
	if CodeVar::is_declared(cx, var) {
		tracing::warn!("Try to declare already declared variable: {}", CodeVar::to_jstring(cx, var));
		return;
	}
	let region: Container = region.expect("NPE: region.get(AType.DECLARE_VARIABLES) on null region");
	let mut dv: Option<AttrRef<DeclareVariablesAttr>> = container_get_declare_variables(cx, &region);
	if dv.is_none() {
		let new_dv = AttrRef::new(DeclareVariablesAttr::new());
		container_add_attr(cx, &region, new_dv.clone());
		dv = Some(new_dv);
	}
	dv.expect("dv set above").get().add_var(var);
	CodeVar::set_declared(cx, var, true);
}

/// Java `region.get(AType.DECLARE_VARIABLES)` on an `IContainer`.
fn container_get_declare_variables(cx: &Ctx<'_>, container: &Container) -> Option<AttrRef<DeclareVariablesAttr>> {
	match container {
		Container::AbstractRegion(r) => cx.body().regions[*r].get::<DeclareVariablesAttr>(&a_type::DECLARE_VARIABLES),
		Container::BlockNode(b) => cx.body().blocks[*b].get::<DeclareVariablesAttr>(&a_type::DECLARE_VARIABLES),
		Container::InsnContainer(c) => {
			cx.body().rare().insn_containers[*c].get::<DeclareVariablesAttr>(&a_type::DECLARE_VARIABLES)
		}
	}
}

/// Java `region.addAttr(dv)` on an `IContainer`.
fn container_add_attr(cx: &mut Ctx<'_>, container: &Container, dv: AttrRef<DeclareVariablesAttr>) {
	let attr = dv.upcast(|a| a as _);
	match container {
		Container::AbstractRegion(r) => cx.body_mut().regions[*r].add_attr_i_jadx_attribute(attr),
		Container::BlockNode(b) => cx.body_mut().blocks[*b].add_attr_i_jadx_attribute(attr),
		Container::InsnContainer(c) => cx.body_mut().rare_mut().insn_containers[*c].add_attr_i_jadx_attribute(attr),
	}
}

#[cfg(test)]
mod h2_tests {
	//! PORTING.md 29 H2: `DeclareSearch::is_all_use_after` / `DeclareSearch::can_declare_at`
	//! against the line-for-line `is_all_use_after` / `can_declare_at` on random region trees,
	//! and `DeclareSearch::new` declining a parent cycle (the fallback path).
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::regions::loops::loop_region::LoopRegion;
	use crate::core::dex::regions::region::Region;
	use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
	use crate::ir::context::{MethodBody, Unit};
	use crate::ir::{BlockId, ClassId, Epoch, HandlerId, LoopId, UnitId};

	struct Rng(u64);
	impl Rng {
		fn next(&mut self) -> u64 {
			self.0 ^= self.0 << 13;
			self.0 ^= self.0 >> 7;
			self.0 ^= self.0 << 17;
			self.0
		}
		fn below(&mut self, n: u64) -> u64 {
			self.next() % n
		}
	}

	fn random_use_places(rng: &mut Rng, regions: &[RegionId], blocks: &[BlockId]) -> Vec<UsePlace> {
		let len = rng.below(25);
		let mut out: Vec<UsePlace> = Vec::new();
		for _ in 0..len {
			if !out.is_empty() && rng.below(5) == 0 {
				// duplicate (same region and block)
				let d = out[rng.below(out.len() as u64) as usize].clone();
				out.push(d);
				continue;
			}
			let r = regions[rng.below(regions.len() as u64) as usize];
			let b = blocks[rng.below(blocks.len() as u64) as usize];
			out.push(UsePlace::new(r, BlockRef::BlockNode(b)));
		}
		out
	}

	/// One random body. Returns (pairs compared, calls answering true).
	#[allow(deprecated)]
	fn run_tree(rng: &mut Rng) -> (usize, usize) {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let m = MethodId(0);
		let mut unit = Unit::new(UnitId(0), ClassId(0));
		unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		let mut cx = Ctx::new(&mut root, &mut unit, Some(m));

		let nb = 1 + rng.below(12) as i32;
		// blocks: some share a cid (UsePlace.equals by cid, identity for containment)
		let blocks: Vec<BlockId> =
			(0..nb).map(|i| BlockNode::new(&mut cx, if rng.below(4) == 0 { 0 } else { i }, i, i)).collect();
		let nr = 1 + rng.below(50) as usize;
		let mut regions: Vec<RegionId> = Vec::with_capacity(nr);
		for i in 0..nr {
			// parent: an earlier region (a forest), or none (a root)
			let parent = if i == 0 || rng.below(6) == 0 { None } else { Some(regions[rng.below(i as u64) as usize]) };
			let r = if rng.below(6) == 0 && parent.is_some() {
				LoopRegion::new(&mut cx, parent.unwrap(), LoopId(0), None, false)
			} else {
				Region::new_opt(&mut cx, parent)
			};
			regions.push(r);
		}
		for (i, &r) in regions.iter().enumerate() {
			if cx.body().regions[r].parent().is_none() && rng.below(2) == 0 {
				let attr = AttrRef::new(ExcHandlerAttr::new(HandlerId(0)));
				cx.body_mut().regions[r].add_attr_i_jadx_attribute(attr.upcast(|a| a as _));
			}
			if rng.below(10) == 0 {
				cx.body_mut().regions[r].add_a_flag(AFlag::ELSE_IF_CHAIN);
			}
			if !matches!(cx.body().regions[r].kind, AbstractRegionKind::Region(..)) {
				continue;
			}
			// sub-blocks: blocks (repeats allowed) and later regions, not necessarily children
			// (keeps the sub-block graph acyclic, so the exc-handler search terminates)
			let ns = rng.below(8);
			for _ in 0..ns {
				let c = if i + 1 < nr && rng.below(2) == 0 {
					let j = i + 1 + rng.below((nr - i - 1) as u64) as usize;
					Container::AbstractRegion(regions[j])
				} else {
					Container::BlockNode(blocks[rng.below(nb as u64) as usize])
				};
				Region::get_sub_blocks_mut(&mut cx, r).push(c);
			}
		}

		let mut checked = 0;
		let mut trues = 0;
		for _ in 0..60 {
			let assigns = random_use_places(rng, &regions, &blocks);
			let uses = random_use_places(rng, &regions, &blocks);
			let mut usage = VarUsage::new(None);
			usage.get_assigns_mut().add_all(assigns.iter().cloned());
			usage.get_uses_mut().add_all(uses.iter().cloned());
			let search = DeclareSearch::new(&cx, &usage).expect("parent links are a forest");
			for _ in 0..8 {
				// check place: mostly a block that is a sub-block of its region
				let r = regions[rng.below(nr as u64) as usize];
				let sub_bs: Vec<BlockId> = i_region::sub_blocks(&cx, r)
					.filter_map(|c| if let Container::BlockNode(b) = c { Some(b) } else { None })
					.collect();
				let b = if !sub_bs.is_empty() && rng.below(4) != 0 {
					sub_bs[rng.below(sub_bs.len() as u64) as usize]
				} else {
					blocks[rng.below(nb as u64) as usize]
				};
				let cp = UsePlace::new(r, BlockRef::BlockNode(b));
				for (list, dedup) in [(&assigns, &search.assigns), (&uses, &search.uses)] {
					let expected = is_all_use_after(&cx, &cp, list);
					let actual = search.is_all_use_after(&cx, &cp, dedup);
					assert_eq!(actual, expected, "isAllUseAfter");
					trues += expected as usize;
					checked += 1;
				}
				let expected = can_declare_at(&cx, &usage, &cp);
				let actual = search.can_declare_at(&cx, &usage, &cp);
				assert_eq!(actual, expected, "canDeclareAt");
				trues += expected as usize;
				checked += 1;
			}
		}
		(checked, trues)
	}

	#[test]
	fn indexed_matches_original_on_random_region_trees() {
		let mut rng = Rng(0x2545_F491_4F6C_DD1D);
		let (mut checked, mut trues) = (0, 0);
		for _ in 0..1500 {
			let (c, t) = run_tree(&mut rng);
			checked += c;
			trues += t;
		}
		assert!(checked > 500_000, "{checked}");
		// both answers occur often
		assert!(trues > 20_000, "{trues}");
	}

	/// A parent cycle `b -> c -> b` under no root: Java's walk ends when the container is on the
	/// cycle, and a block hit needs no walk. `DeclareSearch::new` declines both lists, so the
	/// caller runs Java's code; a list off the cycle is accepted and answers as Java.
	#[test]
	#[allow(deprecated)]
	fn parent_cycle_takes_java_loop() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let m = MethodId(0);
		let mut unit = Unit::new(UnitId(0), ClassId(0));
		unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		let mut cx = Ctx::new(&mut root, &mut unit, Some(m));
		let blk0 = BlockNode::new(&mut cx, 0, 0, 0);
		let blk1 = BlockNode::new(&mut cx, 1, 1, 1);
		let blk2 = BlockNode::new(&mut cx, 2, 2, 2);
		let top = Region::new_opt(&mut cx, None);
		let b = Region::new_opt(&mut cx, None);
		let c = Region::new(&mut cx, b);
		AbstractRegion::set_parent(&mut cx, b, Some(c));
		Region::get_sub_blocks_mut(&mut cx, top).push(Container::BlockNode(blk0));
		Region::get_sub_blocks_mut(&mut cx, top).push(Container::BlockNode(blk1));
		Region::get_sub_blocks_mut(&mut cx, top).push(Container::AbstractRegion(c));
		let cp = UsePlace::new(top, BlockRef::BlockNode(blk0));
		// region on the cycle, container `c` on it: true
		let on_cycle = [UsePlace::new(b, BlockRef::BlockNode(blk2)), UsePlace::new(c, BlockRef::BlockNode(blk2))];
		// block hit at the check block itself: true without a walk
		let block_hit = [UsePlace::new(b, BlockRef::BlockNode(blk1))];
		for list in [&on_cycle[..], &block_hit[..]] {
			assert!(is_all_use_after(&cx, &cp, list));
			let mut usage = VarUsage::new(None);
			usage.get_assigns_mut().add_all(list.iter().cloned());
			assert!(DeclareSearch::new(&cx, &usage).is_none());
		}
		let off_cycle = [UsePlace::new(top, BlockRef::BlockNode(blk2))];
		let mut usage = VarUsage::new(None);
		usage.get_uses_mut().add_all(off_cycle.iter().cloned());
		let search = DeclareSearch::new(&cx, &usage).expect("no cycle on these chains");
		assert_eq!(search.is_all_use_after(&cx, &cp, &search.uses), is_all_use_after(&cx, &cp, &off_cycle));
	}
}
