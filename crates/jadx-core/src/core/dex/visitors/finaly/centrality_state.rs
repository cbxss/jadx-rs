// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/CentralityState.java

use crate::core::dex::instructions::args::insn_arg::InsnArgKind;
use crate::core::dex::instructions::args::register_arg::{RegisterArg, RegisterArgKey};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::finaly::same_instructions_strategy::{SameInstructionsStrategy, SameInstructionsStrategyKind};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId};
use crate::java::util::HashMap;
use crate::java::{JList, JStr, JStrBuilder};

/// A centrality state is an object which helps track how instructions can be skipped.
/// When looking for a finally, one of the things we have to do is make sure that instructions
/// are not part of the return and are actually part of the "finally" block.
/// This object helps keep track of registers, instructions etc to see if instructions can be
/// skipped.
///
/// Value class (TYPES.tsv) holding body-scope `RegisterArg` IDs, so methods reading IR take `cx`.
///
/// Java `Set<RegisterArg> allowableOutputArguments = new HashSet<>()` dedups by
/// `RegisterArg.equals`/`hashCode` (regNum + sVar), not identity, and `HashSet` is a `HashMap`
/// keyed by the element: so the field is `HashMap<RegisterArgKey, ArgId>` (PORTING.md "XKey"),
/// key -> first-inserted `RegisterArg` (Java `add` keeps the existing element), iterated in Java's
/// `HashSet` order (hash = regNum). Keys are snapshots; the args' sVars are not reassigned while
/// the finally extraction holds this state.
pub struct CentralityState {
	allowable_output_arguments: HashMap<RegisterArgKey, ArgId>,
	same_instructions_strategy: SameInstructionsStrategy,
	allows_central: bool,
	allows_non_starting_node: bool,
}

/// Java shares the same `SameInstructionsStrategy` object between the original and the
/// duplicate. The strategy has no fields (its only subclass carries no data) and identity is
/// never compared, so a fresh value of the same kind stands in for the shared reference.
fn copy_strategy(s: &SameInstructionsStrategy) -> SameInstructionsStrategy {
	match &s.kind {
		SameInstructionsStrategyKind::SameInstructionsStrategyImpl => {
			SameInstructionsStrategy::new_kind(SameInstructionsStrategyKind::SameInstructionsStrategyImpl)
		}
	}
}

impl CentralityState {
	pub fn new(same_instructions_strategy: SameInstructionsStrategy, allows_non_starting_node: bool) -> CentralityState {
		CentralityState {
			allowable_output_arguments: HashMap::new(),
			same_instructions_strategy,
			allows_central: true,
			allows_non_starting_node,
		}
	}

	/// Java `toString()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CentralityState - ");
		if self.allows_central {
			sb.append_str("allows central");
		} else {
			sb.append_str("disallows central");
		}
		sb.append_str(" | ");
		for &register_arg in self.allowable_output_arguments.values() {
			match RegisterArg::get_name(cx, register_arg) {
				Some(name) => {
					sb.append(&name);
				}
				None => {
					sb.append_str("null");
				}
			}
			sb.append_str(" ");
		}
		sb.build()
	}

	pub fn get_same_instructions_strategy(&self) -> &SameInstructionsStrategy {
		&self.same_instructions_strategy
	}

	pub fn get_allows_central(&self) -> bool {
		self.allows_central
	}

	pub fn set_allows_central(&mut self, allows_central: bool) {
		self.allows_central = allows_central;
	}

	pub fn get_allows_non_starting_node(&self) -> bool {
		self.allows_non_starting_node
	}

	pub fn set_allows_non_starting_node(&mut self, allows_non_starting_node: bool) {
		self.allows_non_starting_node = allows_non_starting_node;
	}

	pub fn add_allowable_output(&mut self, cx: &Ctx<'_>, allowable_output: ArgId) {
		Self::set_add(&mut self.allowable_output_arguments, RegisterArgKey::of(cx, allowable_output), allowable_output);
	}

	/// Java `HashSet<RegisterArg>.add`: an element equal to an existing one is not added.
	fn set_add(set: &mut HashMap<RegisterArgKey, ArgId>, key: RegisterArgKey, arg: ArgId) {
		if !set.contains_key(&key) {
			set.insert(key, arg);
		}
	}

	/// Java `addAllowableOutputs(Collection<RegisterArg>)`; the only caller passes a
	/// `HashSet<RegisterArg>` (`MergePathActivePathTraverserHandler.PostMergeStatus`), held in the
	/// same `RegisterArgKey -> ArgId` form as this state's set.
	pub fn add_allowable_outputs_collection(&mut self, allowable_outputs: &HashMap<RegisterArgKey, ArgId>) {
		// JAVA: allowableOutputArguments.addAll(allowableOutputs);
		for (&key, &arg) in allowable_outputs.iter() {
			Self::set_add(&mut self.allowable_output_arguments, key, arg);
		}
	}

	/// Adds all inputs register arguments from an instruction as allowable output arguments.
	///
	/// `allowable_output_insn`: The instruction to retrieve the list of inputs from.
	pub fn add_allowable_outputs_insn_node(&mut self, cx: &Ctx<'_>, allowable_output_insn: InsnId) {
		let mut register_args: JList<ArgId> = JList::new();
		for &arg in InsnNode::get_arg_list(cx, allowable_output_insn).iter() {
			if !matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..)) {
				continue;
			}
			register_args.add(arg);
		}
		for &arg in register_args.iter() {
			self.add_allowable_output(cx, arg);
		}
	}

	pub fn has_allowable_output(&self, cx: &Ctx<'_>, insn: InsnId) -> bool {
		if self.allowable_output_arguments.is_empty() {
			return false;
		}
		let register_arg: Option<ArgId>;
		if InsnNode::get_result(cx, insn).is_some() {
			register_arg = InsnNode::get_result(cx, insn);
		} else {
			register_arg = None;
		}
		let register_arg = match register_arg {
			None => return false,
			Some(r) => r,
		};
		for &allowable_output in self.allowable_output_arguments.values() {
			if RegisterArg::java_equals(cx, allowable_output, register_arg) {
				return true;
			}
		}
		false
	}

	#[allow(unused)]
	pub fn has_allowable_inputs(&self, cx: &Ctx<'_>, insn: InsnId) -> bool {
		if self.allowable_output_arguments.is_empty() {
			return false;
		}
		let mut register_args: JList<ArgId> = JList::new();
		for &arg in InsnNode::get_arg_list(cx, insn).iter() {
			if matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..)) {
				register_args.add(arg);
			}
		}
		if register_args.is_empty() || self.allowable_output_arguments.is_empty() {
			return false;
		}
		for &reg_arg in register_args.iter() {
			let mut found_match = false;
			for &allowable_output in self.allowable_output_arguments.values() {
				if RegisterArg::java_equals(cx, reg_arg, allowable_output) {
					found_match = true;
					break;
				}
			}
			if !found_match {
				return false;
			}
		}
		true
	}

	pub fn duplicate(&self) -> CentralityState {
		let mut state = CentralityState::new(copy_strategy(&self.same_instructions_strategy), self.allows_non_starting_node);
		state.allows_central = self.allows_central;
		// JAVA: state.allowableOutputArguments.addAll(allowableOutputArguments);
		for (&key, &arg) in self.allowable_output_arguments.iter() {
			Self::set_add(&mut state.allowable_output_arguments, key, arg);
		}
		state
	}

	pub fn get_allowable_output_arguments(&self) -> &HashMap<RegisterArgKey, ArgId> {
		&self.allowable_output_arguments
	}
}
