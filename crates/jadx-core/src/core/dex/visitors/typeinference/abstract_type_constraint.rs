// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/AbstractTypeConstraint.java

use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::utils::utils::list_to_string_iterable_function;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::ids::{ArgId, InsnId, SsaVarId};
use crate::java::{JStr, JStrBuilder};

/// Java `public abstract class AbstractTypeConstraint implements ITypeConstraint`.
///
/// Abstract base: Java leaves `check(TypeSearchState)` to the subclasses, so this struct does not
/// implement `ITypeConstraint` (the trait needs `check`). Subclasses embed it as `base` and
/// delegate `get_related_vars` to it (see `type_search.rs`). Value type (TYPES.tsv: identity).
pub struct AbstractTypeConstraint {
	/// Java `protected final InsnNode insn`.
	pub(crate) insn: InsnId,
	/// Java `protected final List<SSAVar> relatedVars`. Body-scope IDs held by a value object,
	/// fixed at construction (OWNERSHIP.tsv: `Vec<SsaVarId>`).
	pub(crate) related_vars: Vec<SsaVarId>,
}

impl AbstractTypeConstraint {
	/// Java `public AbstractTypeConstraint(InsnNode insn, InsnArg arg)`.
	pub fn new(cx: &Ctx<'_>, insn: InsnId, arg: ArgId) -> AbstractTypeConstraint {
		let related_vars = AbstractTypeConstraint::collect_related_vars(cx, insn, arg);
		AbstractTypeConstraint { insn, related_vars }
	}

	/// Java `private List<SSAVar> collectRelatedVars(InsnNode insn, InsnArg arg)`.
	fn collect_related_vars(cx: &Ctx<'_>, insn: InsnId, arg: ArgId) -> Vec<SsaVarId> {
		let mut list: Vec<SsaVarId> = Vec::with_capacity(InsnNode::get_args_count(cx, insn) as usize);
		if InsnNode::get_result(cx, insn) == Some(arg) {
			for &insn_arg in InsnNode::get_arguments(cx, insn) {
				if InsnArg::is_register(cx, insn_arg) {
					list.push(RegisterArg::get_s_var(cx, insn_arg).expect("NPE: RegisterArg.getSVar()"));
				}
			}
		} else {
			let result = InsnNode::get_result(cx, insn).expect("NPE: InsnNode.getResult()");
			list.push(RegisterArg::get_s_var(cx, result).expect("NPE: InsnNode.getResult().getSVar()"));
			for &insn_arg in InsnNode::get_arguments(cx, insn) {
				if insn_arg != arg && InsnArg::is_register(cx, insn_arg) {
					list.push(RegisterArg::get_s_var(cx, insn_arg).expect("NPE: RegisterArg.getSVar()"));
				}
			}
		}
		list
	}

	/// Java `public List<SSAVar> getRelatedVars()`: the constraint's own list (live view).
	pub fn get_related_vars(&self) -> &[SsaVarId] {
		&self.related_vars
	}

	/// Java `public String toString()`:
	/// `"(" + insn.getType() + ':' + Utils.listToString(relatedVars, SSAVar::toShortString) + ')'`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("(");
		sb.append(&InsnNode::get_type(cx, self.insn).to_jstring());
		sb.append_char(':' as u16);
		sb.append(&list_to_string_iterable_function(&self.related_vars, |v: &SsaVarId| SSAVar::to_short_string(cx, *v)));
		sb.append_char(')' as u16);
		sb.build()
	}
}

impl JavaToString for AbstractTypeConstraint {
	/// Java `toString()` inherited by every subclass.
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
