// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/EdgeInsnAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::edge::Edge;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::sweep::Trace;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::{BlockId, InsnId};
use crate::java::hash::objects_hash;
use crate::java::{JStr, JStrBuilder};

/// Java `public class EdgeInsnAttr implements IJadxAttribute`.
///
/// Fields (OWNERSHIP.tsv, all `final`, owner scope `attr-value`):
/// - `start`, `end` -> `BlockNode`, body-scope arena objects, so `BlockId`.
/// - `insn` -> `InsnNode`, body-scope arena object, so `InsnId`.
///
/// No superclass, so `keepLoaded()` is the interface default (`false`). Java stores one shared
/// object in both block lists (`addEdgeInsn`); here the value is cloned into the second list. All
/// fields are final `Copy` IDs, so the clone is observably the same object.
#[derive(Clone)]
pub struct EdgeInsnAttr {
	start: BlockId,
	end: BlockId,
	insn: InsnId,
}

crate::java_object!(EdgeInsnAttr, "jadx.core.dex.attributes.nodes.EdgeInsnAttr");

impl EdgeInsnAttr {
	/// Java `private EdgeInsnAttr(BlockNode start, BlockNode end, InsnNode insn)`.
	/// Single constructor, so the name is `new` (private in Java, so not `pub`).
	fn new(start: BlockId, end: BlockId, insn: InsnId) -> EdgeInsnAttr {
		EdgeInsnAttr { start, end, insn }
	}

	/// Java `public BlockNode getStart()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_start(&self) -> BlockId {
		self.start
	}

	/// Java `public BlockNode getEnd()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_end(&self) -> BlockId {
		self.end
	}

	/// Java `public InsnNode getInsn()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_insn(&self) -> InsnId {
		self.insn
	}

	/// Java `@Override public AType<AttrList<EdgeInsnAttr>> getAttrType()`: `return AType.EDGE_INSN;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::EDGE_INSN
	}

	/// Java `@Override public boolean equals(Object o)`.
	/// `o` is statically an `EdgeInsnAttr` (callers pass it; the `o == null` and `getClass()` branches
	/// cannot be taken with `o: &EdgeInsnAttr` and no subclasses exist).
	/// `start.equals(that.start)` is `BlockNode.equals` (cid equality) -> `BlockNode::java_equals`.
	/// `insn.isDeepEquals(that.insn)` -> `InsnNode::is_deep_equals`.
	pub fn java_equals(&self, cx: &Ctx<'_>, o: &EdgeInsnAttr) -> bool {
		// Java: this == o
		if std::ptr::eq(self, o) {
			return true;
		}
		// JAVA: o == null unreachable — parameter is `&EdgeInsnAttr` (never null)
		// JAVA: getClass() != o.getClass() unreachable — EdgeInsnAttr has no subclasses (TYPES.tsv)
		BlockNode::java_equals(cx, self.start, o.start)
			&& BlockNode::java_equals(cx, self.end, o.end)
			&& InsnNode::is_deep_equals(cx, self.insn, o.insn)
	}

	/// Java `@Override public int hashCode()`: `Objects.hash(start, end, insn)`.
	/// `Objects.hash` is `Arrays.hashCode(Object[])`, i.e. `objects_hash` over the element hashes.
	pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		objects_hash(&[
			BlockNode::hash_code(cx, self.start),
			BlockNode::hash_code(cx, self.end),
			InsnNode::hash_code(cx, self.insn),
		])
	}

	/// Java `@Override public String toString()`: `"EDGE_INSN: " + start + "->" + end + ' ' + insn`.
	///
	/// Takes `cx` because `BlockNode.toString()` and `InsnNode.toString()` read body-scope data, so
	/// they are rendered through their `cx`-taking `to_jstring(cx, id)`. The string concatenation is
	/// the same as in Java (`' '` is a `char` operand, appended as one UTF-16 unit).
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("EDGE_INSN: ");
		sb.append(&BlockNode::to_jstring(cx, self.start));
		sb.append_str("->");
		sb.append(&BlockNode::to_jstring(cx, self.end));
		sb.append_char(' ' as u16);
		sb.append(&InsnNode::to_jstring(cx, self.insn));
		sb.build()
	}
}

/// `toString()` through a generic `T` (`AttrList<EdgeInsnAttr>` rendering) needs `cx`.
impl JavaToString for EdgeInsnAttr {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl IJadxAttribute for EdgeInsnAttr {
	/// Java `@Override public AType<AttrList<EdgeInsnAttr>> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		EdgeInsnAttr::get_attr_type(self)
	}

	// Inherited `IJadxAttribute.toAttrString()` default delegates to `this.toString()`, which this
	// class overrides and which needs `cx`. Per PORTING resolved question 17a, core attribute classes
	// never implement the cx-free `to_attr_string`; the text lives in `impl Attr` below
	// (`to_attr_string_cx`), which is what `AttributeStorage` calls.
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` -> `this.toString()` with `cx`.
impl Attr for EdgeInsnAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		self.start.trace(m);
		self.end.trace(m);
		self.insn.trace(m);
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// Java `public static void addEdgeInsn(Edge edge, InsnNode insn)`.
/// Static method -> free function (PORTING.md). Overload name from OVERLOADS.tsv.
pub fn add_edge_insn_edge_insn_node(cx: &mut Ctx<'_>, edge: &Edge, insn: InsnId) {
	add_edge_insn_block_node_block_node_insn_node(cx, edge.get_source(), edge.get_target(), insn);
}

/// Java `public static void addEdgeInsn(BlockNode start, BlockNode end, InsnNode insn)`.
/// Static method -> free function (PORTING.md). Overload name from OVERLOADS.tsv.
pub fn add_edge_insn_block_node_block_node_insn_node(cx: &mut Ctx<'_>, start: BlockId, end: BlockId, insn: InsnId) {
	let edge_insn_attr = EdgeInsnAttr::new(start, end, insn);
	if !get_all_contains(cx, start, &edge_insn_attr) {
		cx.body_mut().blocks[start].add_attr_i_jadx_attr_type_t(&a_type::EDGE_INSN, edge_insn_attr.clone());
	}
	if !get_all_contains(cx, end, &edge_insn_attr) {
		cx.body_mut().blocks[end].add_attr_i_jadx_attr_type_t(&a_type::EDGE_INSN, edge_insn_attr);
	}
}

/// Java `start.getAll(AType.EDGE_INSN).contains(edgeInsnAttr)`.
/// `getAll` on a block with no such attribute is Java's `Collections.emptyList()`, so `contains` is
/// false (`None`). `contains` is `o.equals(e)` for each element (`ArrayList.indexOf`).
fn get_all_contains(cx: &Ctx<'_>, block: BlockId, o: &EdgeInsnAttr) -> bool {
	match cx.body().blocks[block].get_all::<EdgeInsnAttr>(&a_type::EDGE_INSN) {
		Some(list) => {
			let guard = list.get_ref();
			guard.get_list().iter().any(|e| o.java_equals(cx, e))
		}
		None => false,
	}
}

/// PORTING.md 25 L1 (`AttrList<EdgeInsnAttr>` elements).
impl crate::ir::sweep::Trace for EdgeInsnAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		self.start.trace(m);
		self.end.trace(m);
		self.insn.trace(m);
	}
}
