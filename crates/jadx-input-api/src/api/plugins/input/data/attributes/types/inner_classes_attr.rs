// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/InnerClassesAttr.java

use std::fmt;

use jadx_java::java::util::HashMap;
use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;
use crate::api::plugins::input::data::attributes::types::inner_cls_info::InnerClsInfo;

/// Java `public class InnerClassesAttr extends PinnedAttribute`.
///
/// Class with one `private final Map<String, InnerClsInfo> map` (OWNERSHIP.tsv: `Map<String,
/// InnerClsInfo>`, Rust `java_util::HashMap<JStr, InnerClsInfo>`, so `java::util::HashMap`). The
/// map is non-null, so it is not `Option`. The superclass `PinnedAttribute` has no fields, so it
/// adds nothing to the struct. Stored as `AttrRef<InnerClassesAttr>` (TYPES.tsv: equality
/// `identity`, no `equals`/`hashCode` override, so no `PartialEq` is derived).
pub struct InnerClassesAttr {
	map: HashMap<JStr, InnerClsInfo>,
}

jadx_java::java_object!(InnerClassesAttr, "jadx.api.plugins.input.data.attributes.types.InnerClassesAttr");

impl InnerClassesAttr {
	/// Java `public InnerClassesAttr(Map<String, InnerClsInfo> map)`. Single constructor, so the
	/// name is `new`. The map is taken by value: the only caller passes
	/// `Collections.singletonMap(cls, innerClsInfo)` and never touches the map afterwards.
	pub fn new(map: HashMap<JStr, InnerClsInfo>) -> InnerClassesAttr {
		InnerClassesAttr { map }
	}

	/// Java `public Map<String, InnerClsInfo> getMap()`: the internal map (live view), returned by
	/// reference (PORTING.md "getter returning an internal list").
	pub fn get_map(&self) -> &HashMap<JStr, InnerClsInfo> {
		&self.map
	}

	/// Java `public String toString()`: `"INNER_CLASSES:" + map`, where `map` is concatenated
	/// through `AbstractMap.toString()`: `"{" + key=value entries joined by ", " + "}"`, with
	/// `"{}"` for an empty map. Entries iterate in `java::util::HashMap` order, as Java's do.
	/// Keys are `String`s and values are non-null `InnerClsInfo`s (the dex input never puts a
	/// null value), so each entry's `toString` is used directly, with no `"null"` branch.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("INNER_CLASSES:");
		sb.append_char('{' as u16);
		for (i, (key, value)) in self.map.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(key);
			sb.append_char('=' as u16);
			sb.append(&value.to_jstring());
		}
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IJadxAttribute for InnerClassesAttr {
	/// Java `public IJadxAttrType<InnerClassesAttr> getAttrType() { return JadxAttrType.INNER_CLASSES; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::INNER_CLASSES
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

impl fmt::Display for InnerClassesAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
