// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/MethodThrowsVisitor.java

use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::exceptions_attr::ExceptionsAttr;

use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_throws_attr::MethodThrowsAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::catch_attr::CatchAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, BlockId, ClassId, ClspClassId, ClspMethodId, InsnId, MethodId, MethodInfoId, UnitId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::fmt;
use crate::java::util::{HashSet, JavaEnum};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java `private enum ExceptionType { THROWS_REQUIRED, RUNTIME, UNKNOWN_TYPE, NO_EXCEPTION }`.
/// Equality is Java enum identity (variant equality); `hashCode` is identity-based
/// (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ExceptionType {
	THROWS_REQUIRED,
	RUNTIME,
	UNKNOWN_TYPE,
	NO_EXCEPTION,
}

impl JavaEnum for ExceptionType {
	const VALUES: &'static [Self] = &[
		ExceptionType::THROWS_REQUIRED,
		ExceptionType::RUNTIME,
		ExceptionType::UNKNOWN_TYPE,
		ExceptionType::NO_EXCEPTION,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ExceptionType {
	/// Java `Enum.name()`.
	#[allow(dead_code)]
	fn name(self) -> &'static str {
		match self {
			ExceptionType::THROWS_REQUIRED => "THROWS_REQUIRED",
			ExceptionType::RUNTIME => "RUNTIME",
			ExceptionType::UNKNOWN_TYPE => "UNKNOWN_TYPE",
			ExceptionType::NO_EXCEPTION => "NO_EXCEPTION",
		}
	}
}

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "MethodThrowsVisitor",
/// 		desc = "Scan methods to collect thrown exceptions",
/// 		runAfter = {
/// 				RegionMakerVisitor.class // Run after RegionMakerVisitor to ignore throw instructions of synchronized regions
/// 		}
/// )
/// public class MethodThrowsVisitor extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality). The Java field `private RootNode root`
/// is `/*&RootNode param*/` in OWNERSHIP.tsv: it is not stored; every member that read `this.root`
/// receives the root (`cx.root` or a `root` parameter) instead.
pub struct MethodThrowsVisitor;

impl MethodThrowsVisitor {
	/// Implicit default constructor.
	pub fn new() -> MethodThrowsVisitor {
		MethodThrowsVisitor
	}

	/// Java `@Override public void init(RootNode root) throws JadxException`: `this.root = root;`.
	/// The root is a parameter of every member instead of a field (OWNERSHIP.tsv), so storing it
	/// is a no-op here.
	pub fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// JAVA: this.root = root; -- root is passed explicitly (OWNERSHIP.tsv `/*&RootNode param*/`)
		Ok(())
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		let mut attr: Option<AttrRef<MethodThrowsAttr>> =
			cx.root.arenas.methods[mth].get::<MethodThrowsAttr>(&a_type::METHOD_THROWS);
		if attr.is_none() {
			let new_attr: AttrRef<MethodThrowsAttr> = AttrRef::new(MethodThrowsAttr::new_empty());
			cx.root.arenas.methods[mth].add_attr_i_jadx_attribute(new_attr.clone().upcast(|a| a as _));
			attr = Some(new_attr);
		}
		let attr: AttrRef<MethodThrowsAttr> = attr.expect("attr assigned above");
		let visited = attr.get().is_visited();
		if !visited {
			attr.get().set_visited(true);
			self.process_instructions(cx, mth);
		}

		let mut invalid: JList<ArgType> = JList::new();
		let exceptions: Option<AttrRef<ExceptionsAttr>> =
			cx.root.arenas.methods[mth].get::<ExceptionsAttr>(&jadx_attr_type::EXCEPTIONS);
		if let Some(exceptions) = exceptions {
			// Read the list out of the attribute: the loop body calls into root, so the guard is
			// not held across it (the ExceptionsAttr list is never modified here).
			let list: Vec<Option<JStr>> = exceptions.get().get_list().to_vec();
			if !list.is_empty() {
				for throws_type_str in list.iter() {
					// JAVA: ArgType.object(null) throws in Utils.cleanObjectName (`obj.charAt(0)`)
					let exc_type: ArgType = arg_type::object(throws_type_str.as_ref().expect("NullPointerException: Cannot invoke \"String.charAt(int)\" because \"obj\" is null"));
					if self.validate_exception(cx.root, &exc_type) == ExceptionType::NO_EXCEPTION {
						invalid.add(exc_type);
					} else {
						attr.get().get_list_mut().add(exc_type.get_object());
					}
				}
			}
		}
		if !invalid.is_empty() {
			let mut msg = JStrBuilder::new();
			msg.append_str("Byte code manipulation detected: skipped illegal throws declarations: ");
			// `+ invalid`: AbstractCollection.toString() of List<ArgType>
			msg.append(&fmt::collection_to_string(invalid.iter(), |t: &ArgType| t.to_jstring()));
			MethodNode::add_warn_comment_string(cx.root, mth, msg.build());
		}
		let mut guard = attr.get();
		// PORTING.md §34 F1: mergeExceptions changes nothing on an empty set; a set that was never
		// allocated is empty.
		if let Some(exc_set) = guard.get_list_mut_if_allocated() {
			self.merge_exceptions(cx.root, exc_set);
		}
		Ok(())
	}

	/// Java `private void mergeExceptions(Set<String> excSet)`.
	fn merge_exceptions(&self, root: &RootNode, exc_set: &mut HashSet<JStr>) {
		let class_exception = JStr::from(consts::CLASS_EXCEPTION);
		if exc_set.contains(&class_exception) {
			exc_set.retain(|e| *e == class_exception);
			return;
		}
		let class_throwable = JStr::from(consts::CLASS_THROWABLE);
		if exc_set.contains(&class_throwable) {
			exc_set.retain(|e| *e == class_throwable);
			return;
		}
		let mut to_remove: JList<JStr> = JList::new();
		for ex1 in exc_set.iter() {
			for ex2 in exc_set.iter() {
				if ex1 == ex2 {
					continue;
				}
				if self.is_base_exception(root, ex1, ex2) {
					to_remove.add(ex1.clone());
				}
			}
		}
		for e in to_remove.iter() {
			exc_set.remove(e);
		}
	}

	/// Java `private void processInstructions(MethodNode mth)`.
	///
	/// Body-implicit IR accessors (`BlockNode::*`, `InsnNode::*`, `InsnArg::*`) read `cx.body()`,
	/// so the work runs on a context reborrowed for `mth` (it can differ from the caller's method:
	/// `visit(cMth)` from `checkInsn`).
	fn process_instructions(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		let cx = &mut cx.for_mth(mth);
		if MethodNode::is_no_code(cx.root, mth) || MethodNode::get_basic_blocks(cx, mth).is_none() {
			return;
		}
		match java_try(|| {
			// Read-only iteration: this visitor never modifies the block list or the block
			// instruction lists, so iterating snapshots is equivalent to Java's for-each.
			let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
			'blocks: for block in blocks {
				// Skip e.g. throw instructions of synchronized regions
				let skip_exceptions = cx.body().blocks[block].contains_a_flag(AFlag::REMOVE)
					|| cx.body().blocks[block].contains_a_flag(AFlag::DONT_GENERATE);
				let mut excluded_exceptions: HashSet<JStr> = HashSet::new();
				let catch_attr: Option<AttrRef<CatchAttr>> = cx.body().blocks[block].get::<CatchAttr>(&a_type::EXC_CATCH);
				if let Some(catch_attr) = catch_attr {
					let handlers = catch_attr.get().get_handlers().to_vec();
					for handler in handlers {
						if ExceptionHandler::is_catch_all(cx, handler) {
							continue 'blocks;
						}
						excluded_exceptions.add(ExceptionHandler::get_arg_type(cx, handler).to_jstring());
					}
				}
				let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
				for insn in insns {
					self.check_insn(cx, mth, insn, &excluded_exceptions, skip_exceptions)?;
				}
			}
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				MethodNode::add_warn_comment_string_throwable(
					cx.root,
					mth,
					JStr::from("Failed to analyze thrown exceptions"),
					e,
				);
			}
			// Not an Exception: only unchecked Errors reach this arm (the try body throws only
			// JadxException, and processInstructions declares no checked throws), so propagate
			// by unwinding.
			Err(e) => throw(e),
		}
	}

	/// Java `private void checkInsn(MethodNode mth, InsnNode insn, Set<String> excludedExceptions,
	/// boolean skipExceptions) throws JadxException`. `cx` is reborrowed for `mth`.
	fn check_insn(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		insn: InsnId,
		excluded_exceptions: &HashSet<JStr>,
		skip_exceptions: bool,
	) -> JResult<()> {
		if !skip_exceptions
			&& InsnNode::get_type(cx, insn) == InsnType::THROW
			&& !cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE)
		{
			let throw_arg = InsnNode::get_arg(cx, insn, 0);
			if matches!(cx.body().args[throw_arg].kind, InsnArgKind::RegisterArg(..)) {
				let reg_arg = throw_arg;
				let exception_type: ArgType = RegisterArg::get_type(cx, reg_arg);
				if exception_type == *arg_type::THROWABLE {
					let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, reg_arg);
					if let Some(assign_insn) = assign_insn {
						if InsnNode::get_type(cx, assign_insn) == InsnType::MOVE_EXCEPTION {
							let res = InsnNode::get_result(cx, assign_insn).expect("NPE: assignInsn.getResult()");
							if cx.body().args[res].contains_a_flag(AFlag::CUSTOM_DECLARE) {
								// arg variable is from catch statement, ignore Throwable rethrow
								return Ok(());
							}
						}
					}
				}
				self.visit_throws(cx.root, mth, &exception_type, excluded_exceptions);
			} else {
				if matches!(cx.body().args[throw_arg].kind, InsnArgKind::InsnWrapArg(..)) {
					let insn_wrap_arg = throw_arg;
					// Java: visitThrows dereferences the type (`excType.isTypeKnown()`), so a null
					// type is an NPE there.
					let exception_type: ArgType =
						InsnArg::get_type(cx, insn_wrap_arg).expect("NPE: insnWrapArg.getType()");
					self.visit_throws(cx.root, mth, &exception_type, excluded_exceptions);
				}
			}
			return Ok(());
		}

		if InsnNode::get_type(cx, insn) == InsnType::INVOKE {
			// Java `(InvokeNode) insn`: InvokeNode and its subclasses.
			match &cx.body().insns[insn].kind {
				InsnNodeKind::InvokeNode(..)
				| InsnNodeKind::InvokeCustomNode(..)
				| InsnNodeKind::InvokeCustomRawNode(..)
				| InsnNodeKind::InvokePolymorphicNode(..) => {}
				_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeNode"),
			}
			let invoke_node = insn;
			let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, invoke_node);
			let signature: JStr = MethodInfo::make_signature_boolean(cx.root, call_mth, true);
			let class_info = MethodInfo::get_decl_class(cx.root, call_mth);

			let class_node: Option<ClassId> = cx.root.resolve_class_class_info(class_info);
			if let Some(class_node) = class_node {
				let c_mth: Option<MethodId> =
					self.search_overridden_method_class_node_method_info_string(cx.root, class_node, call_mth, &signature);
				let c_mth = match c_mth {
					None => return Ok(()),
					Some(m) => m,
				};
				// `visit(cMth)`: cMth can belong to another class. Same unit → plain re-entry.
				// Another unit: if cMth's attribute is already visited, visit() reads only root
				// data (no body access), so the plain call is equivalent. Otherwise Java scans
				// cMth's instructions, which live in cMth's unit. The unit is found the same way
				// `RootNode::get_class_unit` does (top parent followed through InlinedAttr), so a
				// method of a class inlined into the current unit counts as same-unit.
				let c_top: ClassId = cx.root.unit_top_class(MethodNode::get_top_parent_class(cx.root, c_mth));
				let c_visited = c_top == cx.unit.top
					|| cx.root.arenas.methods[c_mth]
						.get::<MethodThrowsAttr>(&a_type::METHOD_THROWS)
						.map(|a| a.get().is_visited())
						.unwrap_or(false);
				if c_visited {
					self.visit_method_node(&mut cx.for_mth(c_mth), c_mth)?;
				} else {
					// Never check out a unit that is already on the re-entry stack (`take_unit`
					// would throw "Unit already checked out" where Java simply recurses).
					let unit_id: UnitId = cx.root.get_class_unit(c_top);
					if cx.unit.id == unit_id {
						self.visit_method_node(&mut cx.for_mth(c_mth), c_mth)?;
					} else if cx.outer_unit().map(|u| u.id) == Some(unit_id) {
						cx.with_outer_unit(|cx| self.visit_method_node(&mut cx.for_mth(c_mth), c_mth))
							.expect("outer unit")?;
					} else {
						// `with_unit` puts both units back on unwind. If the unit is checked out
						// further up the re-entry chain, `take_unit` throws before the closure runs
						// ("Unit already checked out"); `entered` tells that apart from an exception
						// thrown by the visit itself, which is rethrown unchanged.
						let mut entered = false;
						let r: JResult<JResult<()>> = java_try(|| {
							Ok(cx.with_unit(unit_id, |cx| {
								entered = true;
								self.visit_method_node(&mut cx.for_mth(c_mth), c_mth)
							}))
						});
						match r {
							Ok(res) => res?,
							Err(e) if entered => throw(e),
							Err(_) => {
								// Units on the re-entry chain are visited through `Ctx::with_chain_unit`
								// (`with_unit` parks every outer unit in RootNode, so such a unit is
								// normally reached above; this makes the branch complete). A unit not on
								// the chain (checked out by another worker) keeps cMth's current
								// attribute (if any) as-is.
								if let Some(r) =
									cx.with_chain_unit(unit_id, |cx| self.visit_method_node(&mut cx.for_mth(c_mth), c_mth))
								{
									r?;
								}
							}
						}
					}
				}
				let c_attr: Option<AttrRef<MethodThrowsAttr>> =
					cx.root.arenas.methods[c_mth].get::<MethodThrowsAttr>(&a_type::METHOD_THROWS);
				let attr: Option<AttrRef<MethodThrowsAttr>> =
					cx.root.arenas.methods[mth].get::<MethodThrowsAttr>(&a_type::METHOD_THROWS);
				if let (Some(_attr), Some(c_attr)) = (attr, c_attr) {
					// Snapshot of cAttr's set: visitThrows locks mth's attribute, which is the same
					// object when cMth == mth. In that case every element added is already present,
					// so Java's live iteration sees no modification either.
					let c_list: Vec<JStr> = c_attr.get().list_iter().cloned().collect();
					if !c_list.is_empty() {
						for arg_type_str in c_list.iter() {
							self.visit_throws(cx.root, mth, &arg_type::object(arg_type_str), excluded_exceptions);
						}
					}
				}
			} else {
				let cls_type: ArgType = ClassInfo::get_type(cx.root, class_info).clone();
				let cls_details: Option<ClspClassId> =
					cx.root.get_clsp().get_cls_details(&cls_type);
				if let Some(cls_details) = cls_details {
					let c_mth: Option<ClspMethodId> =
						self.search_overridden_method_clsp_class_string(cx.root, cls_details, &signature);
					// JAVA: cMth.getThrows() != null unreachable — OWNERSHIP.tsv ClspMethod.throwList non-null
					if let Some(c_mth) = c_mth {
						let throws: Vec<ArgType> = ClspMethod::get_throws(cx.root, c_mth).to_vec();
						if !throws.is_empty() {
							let attr: Option<AttrRef<MethodThrowsAttr>> =
								cx.root.arenas.methods[mth].get::<MethodThrowsAttr>(&a_type::METHOD_THROWS);
							if attr.is_some() {
								for arg_type in throws.iter() {
									self.visit_throws(cx.root, mth, arg_type, excluded_exceptions);
								}
							}
						}
					}
				}
			}
		}
		Ok(())
	}

	/// Java `private void visitThrows(MethodNode mth, ArgType excType, Set<String> excludedExceptions)`.
	/// Touches only root data (the method's attributes and the classpath).
	fn visit_throws(&self, root: &mut RootNode, mth: MethodId, exc_type: &ArgType, excluded_exceptions: &HashSet<JStr>) {
		if exc_type.is_type_known() && self.is_throws_required(root, mth, exc_type) {
			for excluded_exception in excluded_exceptions.iter() {
				if self.is_base_exception(root, &exc_type.get_object(), excluded_exception) {
					return;
				}
			}

			root.arenas.methods[mth]
				.get::<MethodThrowsAttr>(&a_type::METHOD_THROWS)
				.expect("NPE: mth.get(AType.METHOD_THROWS)")
				.get()
				.get_list_mut()
				.add(exc_type.get_object());
		}
	}

	/// Java `private boolean isThrowsRequired(MethodNode mth, ArgType type)`.
	fn is_throws_required(&self, root: &mut RootNode, mth: MethodId, type_: &ArgType) -> bool {
		let result = self.validate_exception(root, type_);
		if result == ExceptionType::UNKNOWN_TYPE {
			let mut msg = JStrBuilder::new();
			msg.append_str("Thrown type has an unknown type hierarchy: ");
			msg.append(&type_.to_jstring());
			MethodNode::add_info_comment(root, mth, msg.build());
			return true; // assume an exception
		}
		result == ExceptionType::THROWS_REQUIRED
	}

	/// Java `private ExceptionType validateException(ArgType clsType)`.
	fn validate_exception(&self, root: &RootNode, cls_type: &ArgType) -> ExceptionType {
		// JAVA: clsType == null unreachable — every caller passes a non-null type
		// (ArgType.object(..) / a type already dereferenced by visitThrows)
		if *cls_type == *arg_type::OBJECT {
			return ExceptionType::NO_EXCEPTION;
		}
		if !cls_type.is_type_known()
			|| !root.get_clsp().is_cls_known(&cls_type.get_object())
		{
			return ExceptionType::UNKNOWN_TYPE;
		}
		if self.is_implements(root, cls_type, &arg_type::RUNTIME_EXCEPTION) || self.is_implements(root, cls_type, &arg_type::ERROR) {
			return ExceptionType::RUNTIME;
		}
		if self.is_implements(root, cls_type, &arg_type::THROWABLE) || self.is_implements(root, cls_type, &arg_type::EXCEPTION) {
			return ExceptionType::THROWS_REQUIRED;
		}
		ExceptionType::NO_EXCEPTION
	}

	/// Java `private boolean isBaseException(String exception, String possibleParent)`.
	///
	/// @return is 'possibleParent' an exception class of 'exception'
	fn is_base_exception(&self, root: &RootNode, exception: &JStr, possible_parent: &JStr) -> bool {
		if exception == possible_parent {
			return true;
		}
		root.get_clsp().is_implements(exception, possible_parent)
	}

	/// Java `private boolean isImplements(ArgType type, ArgType baseType)`.
	fn is_implements(&self, root: &RootNode, type_: &ArgType, base_type: &ArgType) -> bool {
		if *type_ == *base_type {
			return true;
		}
		root.get_clsp().is_implements(&type_.get_object(), &base_type.get_object())
	}

	/// Java `private @Nullable MethodNode searchOverriddenMethod(ClassNode cls, MethodInfo mth, String signature)`
	/// (OVERLOADS.tsv: `search_overridden_method_class_node_method_info_string`).
	fn search_overridden_method_class_node_method_info_string(
		&self,
		root: &RootNode,
		cls: ClassId,
		mth: MethodInfoId,
		signature: &JStr,
	) -> Option<MethodId> {
		// search by exact full signature (with return value) to fight obfuscation (see test
		// 'TestOverrideWithSameName')
		let short_id: &JStr = MethodInfo::get_short_id(root, mth);
		for &sup_mth in ClassNode::get_methods(root, cls).iter() {
			let sup_info = MethodNode::get_method_info(root, sup_mth);
			if MethodInfo::get_short_id(root, sup_info) == short_id {
				return Some(sup_mth);
			}
		}
		// search by signature without return value and check if return value is wider type
		for &sup_mth in ClassNode::get_methods(root, cls).iter() {
			let sup_info = MethodNode::get_method_info(root, sup_mth);
			if MethodInfo::get_short_id(root, sup_info).starts_with(signature)
				&& !MethodNode::get_access_flags(root, sup_mth).is_static()
			{
				// Java `cls.root().getTypeCompare()`: the same RootNode.
				let type_compare = root.get_type_compare();
				let sup_ret_type: ArgType = MethodInfo::get_return_type(root, sup_info);
				let mth_ret_type: ArgType = MethodInfo::get_return_type(root, mth);
				let res: TypeCompareEnum =
					type_compare.get_ref().compare_types_arg_type_arg_type(root, &sup_ret_type, &mth_ret_type);
				if res.is_wider() {
					return Some(sup_mth);
				}
			}
		}
		None
	}

	/// Java `private ClspMethod searchOverriddenMethod(ClspClass clsDetails, String signature)`
	/// (OVERLOADS.tsv: `search_overridden_method_clsp_class_string`).
	fn search_overridden_method_clsp_class_string(
		&self,
		root: &mut RootNode,
		cls_details: ClspClassId,
		signature: &JStr,
	) -> Option<ClspMethodId> {
		ClspClass::load_methods(root, cls_details);
		let methods_map = ClspClass::get_methods_map(root, cls_details);
		for (mth_short_id, value) in methods_map.iter() {
			// do not check full signature, classpath methods can be trusted
			// i.e. doesn't contain methods with same signature in one class
			if mth_short_id.starts_with(signature) {
				return Some(*value);
			}
		}
		None
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("MethodThrowsVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for MethodThrowsVisitor {
	fn default() -> Self {
		MethodThrowsVisitor::new()
	}
}

impl crate::java::JavaObject for MethodThrowsVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.MethodThrowsVisitor"
	}
}

impl IDexTreeVisitor for MethodThrowsVisitor {
	fn get_name(&self) -> JStr {
		MethodThrowsVisitor::get_name(self)
	}

	/// Java `init(RootNode)` override: delegates to the inherent method.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		MethodThrowsVisitor::init(self, root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)` override: delegates to the inherent method.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		MethodThrowsVisitor::visit_method_node(self, cx, mth)
	}
}


/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { RegionMakerVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.regions.RegionMakerVisitor"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("MethodThrowsVisitor"), JStr::from("Scan methods to collect thrown exceptions"))
		.with_run_after(RUN_AFTER)
}
