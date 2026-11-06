// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/RegDebugInfoAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::ir::context::{Attr, Ctx};
use crate::java::hash::objects_hash;
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public class RegDebugInfoAttr implements IJadxAttribute`.
///
/// Value type: TYPES.tsv gives equality `java` (the class overrides `equals` and `hashCode`), so
/// `PartialEq` + `Eq` + `JavaHash` are implemented below with Java's logic. Stored as
/// `AttrRef<RegDebugInfoAttr>` in `AttributeStorage`.
///
/// Fields per OWNERSHIP.tsv (both `final`):
/// - `type: ArgType` -> `ArgType`.
/// - `name: String` -> `Option<JStr>` (real null, OWNERSHIP.tsv:571, DebugInfoAttachVisitor.java:110).
pub struct RegDebugInfoAttr {
	r#type: ArgType,
	name: Option<JStr>,
}

crate::java_object!(RegDebugInfoAttr, "jadx.core.dex.attributes.nodes.RegDebugInfoAttr");

impl RegDebugInfoAttr {
	/// Java `public RegDebugInfoAttr(ArgType type, String name)`. Single constructor, so the name
	/// is `new`.
	pub fn new(r#type: ArgType, name: Option<JStr>) -> RegDebugInfoAttr {
		RegDebugInfoAttr { r#type, name }
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `public ArgType getRegType()`. `ArgType` is an `Arc` handle, so this returns a clone
	/// of the handle (same object, `ArgType::same` holds).
	pub fn get_reg_type(&self) -> ArgType {
		self.r#type.clone()
	}

	/// Java `public AType<RegDebugInfoAttr> getAttrType()`: `return AType.REG_DEBUG_INFO;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::REG_DEBUG_INFO
	}

	/// Java `public String toString()`: `"D('" + name + "' " + type + ')'`.
	///
	/// `ArgType.toString()` is cx-free (`ArgType::to_jstring`), so no `cx` is needed.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("D('");
		sb.append_nullable(self.name.as_ref());
		sb.append_str("' ");
		sb.append(&self.r#type.to_jstring());
		sb.append_char(')' as u16);
		sb.build()
	}
}

/// Java `public boolean equals(Object o)`: identity, then `getClass()` check (the type is fixed
/// here), then `Objects.equals(type, that.type) && Objects.equals(name, that.name)`.
impl PartialEq for RegDebugInfoAttr {
	fn eq(&self, o: &Self) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		self.r#type == o.r#type && self.name == o.name
	}
}

impl Eq for RegDebugInfoAttr {}

/// Java `public int hashCode()`: `Objects.hash(type, name)`.
impl JavaHash for RegDebugInfoAttr {
	fn java_hash(&self) -> i32 {
		objects_hash(&[self.r#type.java_hash(), self.name.java_hash()])
	}
}

impl IJadxAttribute for RegDebugInfoAttr {
	/// Java `@Override public AType<RegDebugInfoAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		RegDebugInfoAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class
	/// overrides (`to_jstring`). No `cx` needed, so the cx-free trait method applies.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` has no IR to render, so it
/// delegates to the overridden `toString()` (`to_jstring`).
impl Attr for RegDebugInfoAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(RegDebugInfoAttr);

impl std::fmt::Display for RegDebugInfoAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
