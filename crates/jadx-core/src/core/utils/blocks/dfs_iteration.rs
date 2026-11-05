// Ported from jadx-core/src/main/java/jadx/core/utils/blocks/DFSIteration.java

use std::collections::VecDeque;

use crate::core::utils::blocks::block_set::BlockSet;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::ir::MethodId;

/// `Function<BlockNode, List<BlockNode>>`: the successor function reads body data
/// (`getCleanSuccessors`), so it receives `cx`, and returns the block's live list borrowed from
/// it (Java returns the list itself, not a copy; `next` only reads it). PORTING.md 24f C1.
pub type NextFunc = for<'c, 'r> fn(&'c Ctx<'r>, BlockId) -> &'c [BlockId];

pub struct DFSIteration {
    next_func: NextFunc,
    queue: VecDeque<BlockId>,
    visited: BlockSet,
}

impl DFSIteration {
    pub fn new(
        cx: &Ctx<'_>,
        mth: MethodId,
        start_block: BlockId,
        next: NextFunc,
    ) -> DFSIteration {
        let next_func = next;
        let mut queue = VecDeque::new();
        let mut visited = BlockSet::new(cx, mth);
        queue.push_back(start_block);
        visited.add(cx, start_block);
        DFSIteration { next_func, queue, visited }
    }

    pub fn next(&mut self, cx: &Ctx<'_>) -> Option<BlockId> {
        let current = self.queue.pop_back()?;
        let next_blocks = (self.next_func)(cx, current);
        let count = next_blocks.len();
        for i in (0..count).rev() {
            // to preserve order in queue
            let next = next_blocks[i];
            if !self.visited.add_checked(cx, next) {
                self.queue.push_back(next);
            }
        }
        Some(current)
    }
}
