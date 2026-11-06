// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/SpecialEdgeAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::ir::sweep::Trace;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::ids::BlockId;
use crate::java::object::JavaObject;
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder};

/// Java `public enum SpecialEdgeAttr.SpecialEdgeType` (nested, so it lives in this file).
/// Equality is Java enum identity (`==`), i.e. variant equality. Java `hashCode` is identity-based
/// (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpecialEdgeType {
	BACK_EDGE,
	CROSS_EDGE,
}

impl JavaEnum for SpecialEdgeType {
	/// Java `SpecialEdgeType.values()` (declaration order).
	const VALUES: &'static [Self] = &[SpecialEdgeType::BACK_EDGE, SpecialEdgeType::CROSS_EDGE];

	/// Java `Enum.ordinal()`.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl SpecialEdgeType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			SpecialEdgeType::BACK_EDGE => "BACK_EDGE",
			SpecialEdgeType::CROSS_EDGE => "CROSS_EDGE",
		}
	}

	/// Java `Enum.toString()` (not overridden, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(SpecialEdgeType);

/// Java `public class SpecialEdgeAttr implements IJadxAttribute`.
///
/// Fields (OWNERSHIP.tsv, all `final`, owner scope `attr`):
/// - `type` -> `type_: SpecialEdgeType` (value, `Copy`; `type` is a Rust keyword).
/// - `start`, `end` -> `BlockNode`, body-scope arena objects, so `BlockId`.
///
/// No superclass, so `keepLoaded()` is the interface default (`false`). Stored as
/// `AttrRef<SpecialEdgeAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode` override, so
/// no `PartialEq` is derived).
pub struct SpecialEdgeAttr {
	type_: SpecialEdgeType,
	start: BlockId,
	end: BlockId,
}

impl SpecialEdgeAttr {
	/// Java `public SpecialEdgeAttr(SpecialEdgeType type, BlockNode start, BlockNode end)`.
	/// Single constructor, so the name is `new`.
	pub fn new(type_: SpecialEdgeType, start: BlockId, end: BlockId) -> SpecialEdgeAttr {
		SpecialEdgeAttr { type_, start, end }
	}

	/// Java `public SpecialEdgeType getType()`.
	pub fn get_type(&self) -> SpecialEdgeType {
		self.type_
	}

	/// Java `public BlockNode getStart()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_start(&self) -> BlockId {
		self.start
	}

	/// Java `public BlockNode getEnd()`. The body-scope object is returned as its ID (`Copy`).
	pub fn get_end(&self) -> BlockId {
		self.end
	}

	/// Java `public AType<AttrList<SpecialEdgeAttr>> getAttrType()`: `return AType.SPECIAL_EDGE;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::SPECIAL_EDGE
	}

	/// Java `public String toString()`: `type + ": " + start + " -> " + end`.
	///
	/// The enum `type` renders as its `name()`. `start` and `end` are `BlockNode`s, whose
	/// `toString()` reads body-scope data, so they are rendered through `BlockNode::to_jstring(cx,
	/// id)` as in `TmpEdgeAttr`. The string concatenation is the same as in Java.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.type_.to_jstring());
		sb.append_str(": ");
		sb.append(&BlockNode::to_jstring(cx, self.start));
		sb.append_str(" -> ");
		sb.append(&BlockNode::to_jstring(cx, self.end));
		sb.build()
	}
}

/// `toString()` through a generic `T` (`AttrList<SpecialEdgeAttr>` rendering) needs `cx`.
impl JavaToString for SpecialEdgeAttr {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl IJadxAttribute for SpecialEdgeAttr {
	/// Java `@Override public AType<AttrList<SpecialEdgeAttr>> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		SpecialEdgeAttr::get_attr_type(self)
	}

	// JAVA: inherited `IJadxAttribute.toAttrString()` default delegates to `this.toString()`;
	// per PORTING rule 17a core attributes do not override the cx-free `to_attr_string`, the text
	// lives in `impl Attr::to_attr_string_cx` below.
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` -> `this.toString()` with `cx`.
impl Attr for SpecialEdgeAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		Trace::trace(self, m);
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `getClass().getName()` for the core attribute view (no identity hash: `hashCode` is never
/// called on this attribute).
impl JavaObject for SpecialEdgeAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.SpecialEdgeAttr"
	}
}

/// PORTING.md 25 L1: blocks are never swept; listed for the trace audit.
impl crate::ir::sweep::Trace for SpecialEdgeAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		self.start.trace(m);
		self.end.trace(m);
	}
}
