// Ported from jadx-core/src/main/java/jadx/core/utils/blocks/BlockPair.java

use crate::core::dex::nodes::block_node::BlockNode;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::java::{JStr, JStrBuilder};

#[derive(Clone, Debug)]
pub struct BlockPair {
    first: BlockId,
    second: BlockId,
}

impl BlockPair {
    pub fn new(first: BlockId, second: BlockId) -> BlockPair {
        BlockPair { first, second }
    }

    pub fn get_first(&self) -> BlockId {
        self.first
    }

    pub fn get_second(&self) -> BlockId {
        self.second
    }

    /// Java `equals(Object o)`: `o instanceof BlockPair` is the parameter type, so the Rust
    /// signature only accepts a `BlockPair` (no caller passes another type or null).
    pub fn java_equals(&self, cx: &Ctx<'_>, o: &BlockPair) -> bool {
        if std::ptr::eq(self, o) {
            return true;
        }
        BlockNode::java_equals(cx, self.first, o.first) && BlockNode::java_equals(cx, self.second, o.second)
    }

    /// Java `hashCode()`: `first.hashCode() + 31 * second.hashCode()`.
    pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
        BlockNode::hash_code(cx, self.first).wrapping_add(31i32.wrapping_mul(BlockNode::hash_code(cx, self.second)))
    }

    /// Java `toString()`: `"(" + first + ", " + second + ')'`.
    pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
        let mut sb = JStrBuilder::new();
        sb.append_str("(");
        sb.append(&BlockNode::to_jstring(cx, self.first));
        sb.append_str(", ");
        sb.append(&BlockNode::to_jstring(cx, self.second));
        sb.append_char(')' as u16);
        sb.build()
    }
}
