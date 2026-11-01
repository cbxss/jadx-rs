// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/MethodParametersAttr.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::access_flags;
use crate::api::plugins::input::data::access_flags_scope::AccessFlagsScope;
use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public static class Info` (nested in `MethodParametersAttr`, kept in the same file per
/// PORTING.md "nested classes stay in it").
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` is derived. Fields: both `final`; `int accFlags` -> `i32`, `String name` ->
/// `Option<JStr>` (nullable: class-file `MethodParameters` entries may have no name, index 0).
pub struct Info {
	acc_flags: i32,
	name: Option<JStr>,
}

impl Info {
	/// Java `public Info(int accFlags, String name)`. Single constructor, so the name is `new`.
	pub fn new(acc_flags: i32, name: Option<JStr>) -> Info {
		Info { acc_flags, name }
	}

	/// Java `public int getAccFlags()`.
	pub fn get_acc_flags(&self) -> i32 {
		self.acc_flags
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `public String toString()`: `AccessFlags.format(accFlags, AccessFlagsScope.METHOD) + name`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&access_flags::format(self.acc_flags, AccessFlagsScope::METHOD));
		// JAVA: String concatenation renders a null `name` as "null".
		match &self.name {
			Some(n) => {
				sb.append(n);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

impl fmt::Display for Info {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}

/// Java `public class MethodParametersAttr extends PinnedAttribute`.
///
/// Class with one `private final List<Info> list` (OWNERSHIP.tsv: `Vec<Info>`, the caller's list
/// is taken by value). The superclass `PinnedAttribute` has no fields, so it adds nothing to the
/// struct. Stored as `AttrRef<MethodParametersAttr>` (TYPES.tsv: equality `identity`, no
/// `equals`/`hashCode` override, so no `PartialEq` is derived).
pub struct MethodParametersAttr {
	list: Vec<Info>,
}

jadx_java::java_object!(MethodParametersAttr, "jadx.api.plugins.input.data.attributes.types.MethodParametersAttr");

impl MethodParametersAttr {
	/// Java `public MethodParametersAttr(List<Info> list)`. Single constructor, so the name is `new`.
	pub fn new(list: Vec<Info>) -> MethodParametersAttr {
		MethodParametersAttr { list }
	}

	/// Java `public List<Info> getList()`: the internal list (live view), returned as a slice
	/// (PORTING.md rule 6 / getters returning an internal list).
	pub fn get_list(&self) -> &[Info] {
		&self.list
	}

	/// Java `public String toString()`: `"METHOD_PARAMETERS: " + list`, where `list` is concatenated
	/// through `AbstractCollection.toString()`: `"[" + elements joined by ", " + "]"`, each element
	/// rendered by `String.valueOf(e)` (that is, `Info.toString()`). `Info` values are non-null
	/// (OWNERSHIP.tsv `list` has no nullability marker), so no `"null"` branch is needed.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("METHOD_PARAMETERS: ");
		sb.append_char('[' as u16);
		for (i, info) in self.list.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&info.to_jstring());
		}
		sb.append_char(']' as u16);
		sb.build()
	}
}

impl IJadxAttribute for MethodParametersAttr {
	/// Java `public IJadxAttrType<MethodParametersAttr> getAttrType() { return JadxAttrType.METHOD_PARAMETERS; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::METHOD_PARAMETERS
	}

	/// Inherited `final` `PinnedAttribute.keepLoaded()` (returns `true`), delegated per the
	/// `PinnedAttribute` port.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Java `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class overrides.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

impl fmt::Display for MethodParametersAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
