// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/ClassTypeVarsAttr.java

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, Shared};
use crate::java::util::HashMap;
use crate::java::{JStr, JStrBuilder};

/// Java `public static final ClassTypeVarsAttr EMPTY = new ClassTypeVarsAttr(Collections.emptyList(),
/// Collections.emptyMap());`
// JAVA: Collections.emptyList() / Collections.emptyMap() are immutable; core has no immutable
// Vec/HashMap, so the empty containers are plain empty values (no Java caller mutates them).
pub static EMPTY: LazyLock<AttrRef<ClassTypeVarsAttr>> = LazyLock::new(|| {
	Shared::new(ClassTypeVarsAttr {
		type_vars: Vec::new(),
		super_type_maps: HashMap::new(),
	})
});

/// Shared empty map returned by `getTypeVarsMapFor` for a missing entry (Java
/// `Collections.emptyMap()`). Read-only at every call site.
static EMPTY_TYPE_MAP: LazyLock<HashMap<ArgType, ArgType>> = LazyLock::new(HashMap::new);

/// Java `public class ClassTypeVarsAttr implements IJadxAttribute`.
///
/// Stored as `AttrRef<ClassTypeVarsAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv (both `final`, never null):
/// - `typeVars` is `List<ArgType>` -> `Vec<ArgType>`.
/// - `superTypeMaps` is `Map<String, Map<ArgType, ArgType>>` -> `HashMap<JStr, HashMap<ArgType, ArgType>>`.
pub struct ClassTypeVarsAttr {
	/// Type vars defined in current class.
	type_vars: Vec<ArgType>,
	/// Type vars mapping in current and super types:
	/// TypeRawObj -> (TypeVarInSuperType -> TypeVarFromThisClass).
	super_type_maps: HashMap<JStr, HashMap<ArgType, ArgType>>,
}

crate::java_object!(ClassTypeVarsAttr, "jadx.core.dex.attributes.nodes.ClassTypeVarsAttr");

impl ClassTypeVarsAttr {
	/// Java `public ClassTypeVarsAttr(List<ArgType> typeVars, Map<String, Map<ArgType, ArgType>> superTypeMaps)`.
	/// Single constructor, so the name is `new`. Both containers are taken by ownership.
	pub fn new(
		type_vars: Vec<ArgType>,
		super_type_maps: HashMap<JStr, HashMap<ArgType, ArgType>>,
	) -> ClassTypeVarsAttr {
		ClassTypeVarsAttr {
			type_vars,
			super_type_maps,
		}
	}

	/// Java `public List<ArgType> getTypeVars()`: the internal list (live view), returned by
	/// reference (PORTING.md "getter returning an internal list").
	pub fn get_type_vars(&self) -> &[ArgType] {
		&self.type_vars
	}

	/// Java `public Map<ArgType, ArgType> getTypeVarsMapFor(ArgType type)`.
	/// Returns the internal map (live view) when present, otherwise `Collections.emptyMap()`.
	pub fn get_type_vars_map_for(&self, ty: &ArgType) -> &HashMap<ArgType, ArgType> {
		let key = {
			jadx_java::jframe!("jadx.core.dex.attributes.nodes.ClassTypeVarsAttr", "getTypeVarsMapFor", "ClassTypeVarsAttr.java", 35; "get", "getObject");
			ty.get_object()
		};
		match self.super_type_maps.get(&key) {
			None => &EMPTY_TYPE_MAP,
			Some(type_map) => type_map,
		}
	}

	/// Java `@Override public AType<ClassTypeVarsAttr> getAttrType()`: `return AType.CLASS_TYPE_VARS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::CLASS_TYPE_VARS
	}

	/// Java `@Override public String toString()`:
	/// `"ClassTypeVarsAttr{" + typeVars + ", super maps: " + superTypeMaps + '}'`.
	///
	/// `typeVars` is concatenated through `AbstractCollection.toString()`: `"[" + elements joined by
	/// ", " + "]"`. `superTypeMaps` is concatenated through `AbstractMap.toString()`:
	/// `"{" + key=value entries joined by ", " + "}"`, where each value is a nested map rendered the
	/// same way. Both use the container's own iteration order.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ClassTypeVarsAttr{");
		sb.append_char('[' as u16);
		for (i, type_var) in self.type_vars.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&type_var.to_jstring());
		}
		sb.append_char(']' as u16);
		sb.append_str(", super maps: ");
		sb.append_char('{' as u16);
		for (i, (key, type_map)) in self.super_type_maps.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(key);
			sb.append_char('=' as u16);
			sb.append_char('{' as u16);
			for (j, (k, v)) in type_map.iter().enumerate() {
				if j > 0 {
					sb.append_str(", ");
				}
				sb.append(&k.to_jstring());
				sb.append_char('=' as u16);
				sb.append(&v.to_jstring());
			}
			sb.append_char('}' as u16);
		}
		sb.append_char('}' as u16);
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IJadxAttribute for ClassTypeVarsAttr {
	/// Java `@Override public AType<ClassTypeVarsAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		ClassTypeVarsAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.keepLoaded()` default: `false`. Not overridden in Java, so the
	/// trait default is kept.
	fn keep_loaded(&self) -> bool {
		false
	}

	/// Inherited `IJadxAttribute.toAttrString()` default delegates to `this.toString()`, which this
	/// class overrides (`to_jstring`).
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` has no IR to render, so it
/// delegates to the overridden `toString()` (`to_jstring`).
impl Attr for ClassTypeVarsAttr {
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(ClassTypeVarsAttr);

impl std::fmt::Display for ClassTypeVarsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
