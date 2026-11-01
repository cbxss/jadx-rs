// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/Edge.java

//! Java `public class Edge extends AttrNode`.
//!
//! Two `final` fields of type `BlockNode` (OWNERSHIP.tsv: non-null, scope `body-value`, so
//! `BlockId`). `BlockNode` equality is Java `cid` equality (`BlockNode::java_equals(cx, ..)`) and
//! its `hashCode` is `cid` (`BlockNode::hash_code(cx, ..)`); both need `cx`, so `Edge`'s
//! `equals`, `hashCode` and `toString` take `cx` (TYPES.tsv: equality `java`).
//!
//! No subclasses (TYPES.tsv implementors: none), so `getClass() != o.getClass()` is a static fact.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_node::{forward_attribute_node, AttrNode};
use crate::core::dex::nodes::block_node::BlockNode;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::ids::BlockId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class Edge extends AttrNode`.
pub struct Edge {
	/// Java `extends AttrNode` (embedded base; `IAttributeNode` is forwarded through it).
	pub(crate) attr_node: AttrNode,
	/// Java `private final BlockNode source;`.
	source: BlockId,
	/// Java `private final BlockNode target;`.
	target: BlockId,
}

impl Edge {
	/// Java `public Edge(BlockNode source, BlockNode target)` -> `this(source, target, false)`.
	pub fn new_block_node_block_node(source: BlockId, target: BlockId) -> Edge {
		Edge::new_block_node_block_node_boolean(source, target, false)
	}

	/// Java `public Edge(BlockNode source, BlockNode target, boolean isSynthetic)`.
	pub fn new_block_node_block_node_boolean(source: BlockId, target: BlockId, is_synthetic: bool) -> Edge {
		// Java: super() (AttrNode field initializers) runs first.
		let mut edge = Edge {
			attr_node: AttrNode::new(),
			source,
			target,
		};
		if is_synthetic {
			// Java: this.add(AFlag.SYNTHETIC); (AttrNode.add, not overridden by Edge)
			edge.attr_node.add_a_flag(AFlag::SYNTHETIC);
		}
		edge
	}

	/// Java `public BlockNode getSource()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_source(&self) -> BlockId {
		self.source
	}

	/// Java `public BlockNode getTarget()`.
	pub fn get_target(&self) -> BlockId {
		self.target
	}

	/// Java `public boolean isSynthetic()`: `return this.contains(AFlag.SYNTHETIC);`.
	pub fn is_synthetic(&self) -> bool {
		self.attr_node.contains_a_flag(AFlag::SYNTHETIC)
	}

	/// Java `@Override public boolean equals(Object o)`.
	/// `o` is statically an `Edge` (callers pass Edge; the `o == null` and `getClass()` branches
	/// cannot be taken with `o: &Edge` and no subclasses exist).
	/// `source.equals(edge.source)` is `BlockNode.equals` (cid equality) -> `BlockNode::java_equals`.
	pub fn java_equals(&self, cx: &Ctx<'_>, o: &Edge) -> bool {
		// Java: this == o
		if std::ptr::eq(self, o) {
			return true;
		}
		// JAVA: o == null unreachable — parameter is `&Edge` (never null)
		// JAVA: getClass() != o.getClass() unreachable — Edge has no subclasses (TYPES.tsv)
		BlockNode::java_equals(cx, self.source, o.source) && BlockNode::java_equals(cx, self.target, o.target)
	}

	/// Java `@Override public int hashCode()`: `source.hashCode() + 31 * target.hashCode()`.
	pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		BlockNode::hash_code(cx, self.source).wrapping_add(31i32.wrapping_mul(BlockNode::hash_code(cx, self.target)))
	}

	/// Java `@Override public String toString()`: `"Edge: " + source + " -> " + target`.
	/// Takes `cx` because `BlockNode.toString()` reads body-scope data.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Edge: ");
		sb.append(&BlockNode::to_jstring(cx, self.source));
		sb.append_str(" -> ");
		sb.append(&BlockNode::to_jstring(cx, self.target));
		sb.build()
	}
}

/// `toString()` through a generic `T` (`"" + obj`, `JList<T>` rendering) needs `cx`.
impl JavaToString for Edge {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

forward_attribute_node!(Edge, attr_node);
