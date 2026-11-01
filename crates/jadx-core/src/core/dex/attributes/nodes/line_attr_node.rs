// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/LineAttrNode.java

//! Java `public abstract class LineAttrNode extends AttrNode implements ILineAttributeNode`.
//!
//! Abstract base with subclasses (`NotificationAttrNode`, `InsnNode`, `ClassNode`, ...). Like
//! `AttrNode`, it is an embeddable base struct: subclasses hold a `line_attr_node: LineAttrNode`
//! field and reach these members through it. TYPES.tsv scope `value`, equality `identity`/`java`:
//! methods take `&self` / `&mut self` and need no `cx`/`root` (they touch only `int` fields).

use crate::core::dex::attributes::attr_node::{forward_attribute_node, AttrNode};
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;

/// Java `public abstract class LineAttrNode extends AttrNode implements ILineAttributeNode`.
pub struct LineAttrNode {
	/// Java `extends AttrNode` (embedded base; `IAttributeNode` is forwarded through it).
	pub(crate) attr_node: AttrNode,
	/// Java `private int sourceLine;` (implicit default 0).
	source_line: i32,
	/// Java `private int defPosition;` (implicit default 0).
	/// Position where a node declared at in decompiled code.
	def_position: i32,
}

impl Default for LineAttrNode {
	fn default() -> Self {
		LineAttrNode::new()
	}
}

impl LineAttrNode {
	/// Java implicit constructor: `super()` then field defaults `sourceLine = 0`, `defPosition = 0`.
	pub fn new() -> LineAttrNode {
		LineAttrNode {
			attr_node: AttrNode::new(),
			source_line: 0,
			def_position: 0,
		}
	}

	/// Java `public void addSourceLineFrom(LineAttrNode lineAttrNode)`.
	pub fn add_source_line_from(&mut self, line_attr_node: &LineAttrNode) {
		if self.get_source_line() == 0 {
			self.set_source_line(line_attr_node.get_source_line());
		}
	}

	/// Java `public void copyLines(LineAttrNode lineAttrNode)`.
	pub fn copy_lines(&mut self, line_attr_node: &LineAttrNode) {
		self.set_source_line(line_attr_node.get_source_line());
		self.set_def_position(line_attr_node.get_def_position());
	}
}

/// Java `@Override public int getSourceLine()`.
/// Java `@Override public void setSourceLine(int sourceLine)`.
/// Java `@Override public int getDefPosition()`.
/// Java `@Override public void setDefPosition(int defPosition)`.
impl ILineAttributeNode for LineAttrNode {
	fn get_source_line(&self) -> i32 {
		self.source_line
	}

	fn set_source_line(&mut self, source_line: i32) {
		self.source_line = source_line;
	}

	fn get_def_position(&self) -> i32 {
		self.def_position
	}

	fn set_def_position(&mut self, pos: i32) {
		self.def_position = pos;
	}
}

// LineAttrNode extends AttrNode, so it inherits AttrNode's IAttributeNode implementation.
forward_attribute_node!(LineAttrNode, attr_node);
