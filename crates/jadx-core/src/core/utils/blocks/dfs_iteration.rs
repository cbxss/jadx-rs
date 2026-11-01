// Ported from jadx-core/src/main/java/jadx/core/utils/blocks/DFSIteration.java

use std::collections::VecDeque;

use crate::core::utils::blocks::block_set::BlockSet;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::ir::MethodId;

pub struct DFSIteration {
    // Function<BlockNode, List<BlockNode>> nextFunc: the successor function reads body data
    // (`getCleanSuccessors`), so it receives `cx`.
    next_func: Box<dyn Fn(&Ctx<'_>, BlockId) -> Vec<BlockId>>,
    queue: VecDeque<BlockId>,
    visited: BlockSet,
}

impl DFSIteration {
    pub fn new(
        cx: &Ctx<'_>,
        mth: MethodId,
        start_block: BlockId,
        next: Box<dyn Fn(&Ctx<'_>, BlockId) -> Vec<BlockId>>,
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
