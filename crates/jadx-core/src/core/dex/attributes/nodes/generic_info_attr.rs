// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/GenericInfoAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::ir::context::{Attr, Ctx};
use crate::java::{JStr, JStrBuilder};

/// Java `public class GenericInfoAttr implements IJadxAttribute`.
///
/// Stored as `AttrRef<GenericInfoAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv:
/// - `genericTypes` is `List<ArgType>` (final, borrowed) -> `Vec<ArgType>`.
/// - `explicit` is `boolean` -> `bool` (Java default `false`).
pub struct GenericInfoAttr {
	generic_types: Vec<ArgType>,
	explicit: bool,
}

crate::java_object!(GenericInfoAttr, "jadx.core.dex.attributes.nodes.GenericInfoAttr");

impl GenericInfoAttr {
	/// Java `public GenericInfoAttr(List<ArgType> genericTypes)`. Single constructor, so the name
	/// is `new`.
	pub fn new(generic_types: Vec<ArgType>) -> GenericInfoAttr {
		GenericInfoAttr {
			generic_types,
			explicit: false,
		}
	}

	/// Java `public List<ArgType> getGenericTypes()`: the internal list (live view), returned by
	/// reference (PORTING.md "getter returning an internal list").
	pub fn get_generic_types(&self) -> &[ArgType] {
		&self.generic_types
	}

	/// Java `public boolean isExplicit()`.
	pub fn is_explicit(&self) -> bool {
		self.explicit
	}

	/// Java `public void setExplicit(boolean explicit)`.
	pub fn set_explicit(&mut self, explicit: bool) {
		self.explicit = explicit;
	}

	/// Java `public AType<GenericInfoAttr> getAttrType()`: `return AType.GENERIC_INFO;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::GENERIC_INFO
	}

	/// Java `@Override public String toString()`:
	/// `"GenericInfoAttr{" + genericTypes + ", explicit=" + explicit + '}'`.
	///
	/// The list is concatenated through `AbstractCollection.toString()`: `"[" + elements joined by
	/// ", " + "]"`, each element rendered by `String.valueOf(e)` (`ArgType.toString()`, cx-free).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("GenericInfoAttr{");
		sb.append_char('[' as u16);
		for (i, t) in self.generic_types.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&t.to_jstring());
		}
		sb.append_char(']' as u16);
		sb.append_str(", explicit=");
		sb.append_str(if self.explicit { "true" } else { "false" });
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IJadxAttribute for GenericInfoAttr {
	/// Java `@Override public AType<GenericInfoAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		GenericInfoAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class
	/// overrides (`to_jstring`). The rendering needs no `cx`, so the cx-free trait method applies.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` = `toString()`, which needs no
/// IR, so `cx` is unused.
impl Attr for GenericInfoAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(GenericInfoAttr);

impl std::fmt::Display for GenericInfoAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
