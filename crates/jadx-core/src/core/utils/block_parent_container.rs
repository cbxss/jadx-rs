// Ported from jadx-core/src/main/java/jadx/core/utils/BlockParentContainer.java

//! Java `public class BlockParentContainer`: a pair of (`IContainer` parent, `IBlock` block).
//!
//! Both fields are `final` and `Objects.requireNonNull`-checked in the constructor, and
//! OWNERSHIP.tsv marks them as value fields of ref-enum types (`Container`, `BlockRef`). They are
//! never null, so they are not `Option`, and the constructor has no null check to port.

use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::ir::context::{Ctx, JavaToString};
use crate::java::{JStr, JStrBuilder};

/// Java `public class BlockParentContainer`.
pub struct BlockParentContainer {
	/// Java `private final IContainer parent;`
	parent: Container,
	/// Java `private final IBlock block;`
	block: BlockRef,
}

impl BlockParentContainer {
	/// Java `public BlockParentContainer(IContainer parent, IBlock block)`.
	pub fn new(parent: Container, block: BlockRef) -> BlockParentContainer {
		BlockParentContainer { parent, block }
	}

	/// Java `public IBlock getBlock()`.
	pub fn get_block(&self) -> BlockRef {
		self.block.clone()
	}

	/// Java `public IContainer getParent()`.
	pub fn get_parent(&self) -> Container {
		self.parent.clone()
	}

	/// Java `@Override public String toString()`:
	/// `"BlockParentContainer{" + block + ", parent=" + parent + '}'`.
	/// Both operands are rendered through their `toString()`, which needs `cx`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("BlockParentContainer{");
		sb.append(&self.block.java_to_string(cx));
		sb.append_str(", parent=");
		sb.append(&self.parent.java_to_string(cx));
		sb.append_char('}' as u16);
		sb.build()
	}
}

/// Java `Object.toString()` on a BlockParentContainer held generically (`"" + obj`).
impl JavaToString for BlockParentContainer {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
