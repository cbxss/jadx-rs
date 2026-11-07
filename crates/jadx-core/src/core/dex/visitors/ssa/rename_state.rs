// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ssa/RenameState.java

use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, MethodId, Shared, SsaVarId};
use crate::java::lang::{aget, aget_mut, aset};

/// Java:
/// ```java
/// final class RenameState {
/// 	private final MethodNode mth;
/// 	private final BlockNode block;
/// 	private final SSAVar[] vars;
/// 	private final int[] versions;
/// ```
///
/// `vars` holds `Option<SsaVarId>`: Java `new SSAVar[regsCount]` starts with nulls and `getVar`
/// returns them. `versions` is `Shared`: `copyFrom` passes the same `int[]` reference to every
/// copy, so version counters are shared across the whole dominator-tree walk.
pub(super) struct RenameState {
	mth: MethodId,
	block: BlockId,
	vars: Box<[Option<SsaVarId>]>,
	versions: Shared<Box<[i32]>>,
}

impl RenameState {
	/// Java `public static RenameState init(MethodNode mth)`.
	pub fn init(cx: &mut Ctx<'_>, mth: MethodId) -> RenameState {
		let regs_count = MethodNode::get_regs_count(cx.root, mth);
		// JAVA: getEnterBlock() is assigned by BlockSplitter before SSATransform runs (non-null here).
		let enter_block = MethodNode::get_enter_block(cx, mth).expect("NPE: mth.getEnterBlock()");
		let mut state = RenameState::new(
			mth,
			enter_block,
			vec![None; regs_count as usize].into_boxed_slice(),
			Shared::new(vec![0i32; regs_count as usize].into_boxed_slice()),
		);
		let this_arg: Option<ArgId> = MethodNode::get_this_arg(cx, mth);
		if let Some(this_arg) = this_arg {
			state.start_var(cx, this_arg);
		}
		// Java for-each over mth.getArgRegs(); startVar never modifies the arg list, so a snapshot
		// of the ids is equivalent.
		let arg_regs: Vec<ArgId> = MethodNode::get_arg_regs(cx, mth).to_vec();
		for arg in arg_regs {
			state.start_var(cx, arg);
		}
		state
	}

	/// Java `public static RenameState copyFrom(RenameState state, BlockNode block)`.
	pub fn copy_from(state: &RenameState, block: BlockId) -> RenameState {
		RenameState::new(state.mth, block, state.vars.clone(), state.versions.clone())
	}

	/// Java `private RenameState(MethodNode mth, BlockNode block, SSAVar[] vars, int[] versions)`.
	fn new(
		mth: MethodId,
		block: BlockId,
		vars: Box<[Option<SsaVarId>]>,
		versions: Shared<Box<[i32]>>,
	) -> RenameState {
		RenameState { mth, block, vars, versions }
	}

	/// Java `public BlockNode getBlock()`.
	pub fn get_block(&self) -> BlockId {
		self.block
	}

	/// Java `public SSAVar getVar(int regNum)`.
	pub fn get_var(&self, reg_num: i32) -> Option<SsaVarId> {
		// JAVA: `vars[regNum]`, an `SSAVar[]` read
		*aget(&self.vars, reg_num)
	}

	/// Java `public SSAVar startVar(RegisterArg regArg)`.
	pub fn start_var(&mut self, cx: &mut Ctx<'_>, reg_arg: ArgId) -> SsaVarId {
		let reg_num = RegisterArg::get_reg_num(cx, reg_arg);
		let version = {
			// Java `versions[regNum]++` on an `int[]`: post-increment, wrapping like Java int.
			let mut versions = self.versions.get();
			let slot = aget_mut(&mut versions, reg_num);
			let version = *slot;
			*slot = version.wrapping_add(1);
			version
		};
		let ssa_var = MethodNode::make_new_s_var_int_int_register_arg(cx, self.mth, reg_num, version, reg_arg);
		// JAVA: `vars[regNum] = ssaVar`, an `SSAVar[]` store
		aset(&mut self.vars, reg_num, Some(ssa_var));
		ssa_var
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::exceptions::{java_try, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION};

	/// `vars[regNum]` is an `SSAVar[]` read (RenameState.java:53).
	#[test]
	fn get_var_out_of_range_is_aioobe() {
		let st = RenameState::new(MethodId(0), BlockId(0), vec![None; 2].into_boxed_slice(), Shared::new(vec![0; 2].into_boxed_slice()));
		assert_eq!(st.get_var(1), None);
		for (reg, msg) in [(2, "Index 2 out of bounds for length 2"), (-1, "Index -1 out of bounds for length 2")] {
			let e = java_try(|| Ok(st.get_var(reg))).unwrap_err();
			assert!(e.is_instance_of(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION));
			assert_eq!(e.get_message().unwrap().to_string(), msg);
		}
	}
}
