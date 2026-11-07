// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ssa/LiveVarAnalysis.java

use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, MethodId};
use crate::java::lang::{aget, aget_mut};
use crate::java::util::BitSet;
use crate::jthrow;

/// Java `public class LiveVarAnalysis`.
///
/// Java `private static final Logger LOG = LoggerFactory.getLogger(LiveVarAnalysis.class);`
/// → `tracing` macros.
pub struct LiveVarAnalysis {
	mth: MethodId,

	uses: Option<Box<[BitSet]>>,
	defs: Option<Box<[BitSet]>>,
	live_in: Option<Box<[BitSet]>>,
	assign_blocks: Option<Box<[BitSet]>>,
}

/// Java `mth.getBasicBlocks()`, borrowed: the analysis only reads the method (24f C1).
fn basic_blocks<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [BlockId] {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()")
}

impl LiveVarAnalysis {
	/// Java `public LiveVarAnalysis(MethodNode mth)`.
	pub fn new(mth: MethodId) -> LiveVarAnalysis {
		LiveVarAnalysis {
			mth,
			uses: None,
			defs: None,
			live_in: None,
			assign_blocks: None,
		}
	}

	/// Java `public void runAnalysis()`.
	pub fn run_analysis(&mut self, cx: &mut Ctx<'_>) {
		let bb_count = MethodNode::get_basic_blocks(cx, self.mth).expect("NPE: mth.getBasicBlocks()").len() as i32;
		let regs_count = MethodNode::get_regs_count(cx.root, self.mth);
		self.uses = Some(init_bit_set_array(bb_count, regs_count));
		self.defs = Some(init_bit_set_array(bb_count, regs_count));
		self.assign_blocks = Some(init_bit_set_array(regs_count, bb_count));
		self.fill_basic_block_info(cx);
		self.process_live_info(cx);
	}

	/// Java `public BitSet getAssignBlocks(int regNum)`.
	pub fn get_assign_blocks(&self, reg_num: i32) -> &BitSet {
		// JAVA: `assignBlocks[regNum]`, a `BitSet[]` read
		aget(self.assign_blocks.as_ref().expect("NPE: assignBlocks"), reg_num)
	}

	/// Java `public boolean isLive(int blockId, int regNum)`.
	pub fn is_live_int_int(&self, block_id: i32, reg_num: i32) -> bool {
		let live_in = self.live_in.as_ref().expect("NPE: liveIn");
		if block_id >= live_in.len() as i32 {
			tracing::warn!("LiveVarAnalysis: out of bounds block: {}, max: {}", block_id, live_in.len());
			return false;
		}
		// JAVA: `liveIn[blockId]`, a `BitSet[]` read (a negative id passes the check above)
		aget(live_in, block_id).get_int(reg_num)
	}

	/// Java `public boolean isLive(BlockNode block, int regNum)`.
	pub fn is_live_block_node_int(&self, cx: &Ctx<'_>, block: BlockId, reg_num: i32) -> bool {
		self.is_live_int_int(BlockNode::get_id(cx, block), reg_num)
	}

	/// Java `private void fillBasicBlockInfo()`.
	fn fill_basic_block_info(&mut self, cx: &mut Ctx<'_>) {
		// read-only over the method: the lists are borrowed, not copied (24f C1)
		let cx: &Ctx<'_> = cx;
		for &block in basic_blocks(cx, self.mth) {
			let block_id = BlockNode::get_id(cx, block);
			// Java `BitSet gen = uses[blockId]; BitSet kill = defs[blockId];` — aliases into the
			// arrays, read (and bounds-checked, `BitSet[]`) here, before the instructions; indexed in
			// place below.
			aget(self.uses.as_ref().expect("NPE: uses"), block_id);
			aget(self.defs.as_ref().expect("NPE: defs"), block_id);
			for &insn in BlockNode::get_instructions(cx, block) {
				for &arg in InsnNode::get_arguments(cx, insn) {
					if InsnArg::is_register(cx, arg) {
						let reg_num = RegisterArg::get_reg_num(cx, arg);
						let kill = aget(self.defs.as_ref().expect("NPE: defs"), block_id);
						if !kill.get_int(reg_num) {
							let r#gen = aget_mut(self.uses.as_mut().expect("NPE: uses"), block_id);
							r#gen.set_int(reg_num);
						}
					}
				}
				let result = InsnNode::get_result(cx, insn);
				if let Some(result) = result {
					let reg_num = RegisterArg::get_reg_num(cx, result);
					let kill = aget_mut(self.defs.as_mut().expect("NPE: defs"), block_id);
					kill.set_int(reg_num);
					// JAVA: `assignBlocks[regNum]`, a `BitSet[]` read (after `kill.set(regNum)`)
					aget_mut(self.assign_blocks.as_mut().expect("NPE: assignBlocks"), reg_num).set_int(block_id);
				}
			}
		}
	}

	/// Java `private void processLiveInfo()`.
	fn process_live_info(&mut self, cx: &mut Ctx<'_>) {
		// read-only over the method: the block list is borrowed, not copied (24f C1)
		let cx: &Ctx<'_> = cx;
		let bb_count = MethodNode::get_basic_blocks(cx, self.mth).expect("NPE: mth.getBasicBlocks()").len() as i32;
		let regs_count = MethodNode::get_regs_count(cx.root, self.mth);
		let mut live_in_blocks = init_bit_set_array(bb_count, regs_count);
		let blocks = basic_blocks(cx, self.mth);
		let blocks_count = blocks.len() as i32;
		let iterations_limit = blocks_count.wrapping_mul(10);
		let defs = self.defs.as_ref().expect("NPE: defs");
		let uses = self.uses.as_ref().expect("NPE: uses");
		// Java `new BitSet(regsCount)` per block per iteration → one scratch set, cleared before
		// each use and swapped into `liveInBlocks[blockId]` when it differs; the displaced old set
		// becomes the next scratch (24f C5). `liveIn` is read only through `get`, so which
		// buffer (and capacity) a slot ends up with is not observable.
		let mut new_in = BitSet::new_int(regs_count);
		let mut changed: bool;
		let mut k: i32 = 0;
		loop {
			changed = false;
			for &block in blocks {
				let block_id = BlockNode::get_id(cx, block);
				// JAVA: `BitSet prevIn = liveInBlocks[blockId]` is read (a `BitSet[]` bounds check)
				// before the successors; the slot itself is taken below
				aget(&live_in_blocks, block_id);
				new_in.clear();
				for &successor in BlockNode::get_successors(cx, block) {
					// JAVA: `liveInBlocks[successor.getId()]`, `defs[blockId]`, `uses[blockId]`: `BitSet[]` reads
					new_in.or(aget(&live_in_blocks, BlockNode::get_id(cx, successor)));
				}
				new_in.and_not(aget(defs, block_id));
				new_in.or(aget(uses, block_id));
				let prev_in = aget_mut(&mut live_in_blocks, block_id);
				if !(*prev_in == new_in) {
					changed = true;
					std::mem::swap(prev_in, &mut new_in);
				}
			}
			let k_prev = k;
			k = k.wrapping_add(1);
			if k_prev > iterations_limit {
				jthrow!(
					JADX_RUNTIME_EXCEPTION,
					"Live variable analysis reach iterations limit, blocks count: {}",
					blocks_count
				);
			}
			if !changed {
				break;
			}
		}

		self.live_in = Some(live_in_blocks);
	}
}

/// Java `private static BitSet[] initBitSetArray(int length, int bitsCount)`.
fn init_bit_set_array(length: i32, bits_count: i32) -> Box<[BitSet]> {
	// Java `new BitSet[length]` throws NegativeArraySizeException for length < 0.
	if length < 0 {
		panic!("NegativeArraySizeException: {}", length);
	}
	let mut array: Vec<BitSet> = Vec::with_capacity(length as usize);
	let mut i = 0;
	while i < length {
		array.push(BitSet::new_int(bits_count));
		i += 1;
	}
	array.into_boxed_slice()
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::exceptions::{java_try, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION};

	fn aioobe_msg<T>(f: impl FnOnce() -> T) -> String {
		let e = java_try(|| {
			f();
			Ok(())
		})
		.unwrap_err();
		assert!(e.is_instance_of(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION));
		e.get_message().unwrap().to_string()
	}

	/// `assignBlocks[regNum]` / `liveIn[blockId]` are `BitSet[]` reads (LiveVarAnalysis.java:41, 49);
	/// `isLive` checks only the upper bound.
	#[test]
	fn bitset_array_reads_are_aioobe() {
		let mut lva = LiveVarAnalysis::new(MethodId(0));
		lva.assign_blocks = Some(init_bit_set_array(3, 4));
		lva.live_in = Some(init_bit_set_array(2, 4));
		assert!(!lva.get_assign_blocks(2).get_int(0));
		assert_eq!(aioobe_msg(|| lva.get_assign_blocks(3).get_int(0)), "Index 3 out of bounds for length 3");
		assert!(!lva.is_live_int_int(5, 0));
		assert_eq!(aioobe_msg(|| lva.is_live_int_int(-1, 0)), "Index -1 out of bounds for length 2");
	}
}
