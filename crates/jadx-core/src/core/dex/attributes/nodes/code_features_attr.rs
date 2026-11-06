// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/CodeFeaturesAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, MethodId};
use crate::java::util::{EnumSet, JavaEnum};
use crate::java::{JStr, JStrBuilder};

/// Java `public enum CodeFeature` (nested in `CodeFeaturesAttr`).
///
/// Equality is Java enum identity (`==`), i.e. variant equality. Java `hashCode` is identity-based
/// (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CodeFeature {
	/// Java `SWITCH`: code contains switch instruction.
	SWITCH,

	/// Java `NEW_ARRAY`: code contains new-array instruction.
	NEW_ARRAY,
}

impl JavaEnum for CodeFeature {
	/// Java `CodeFeature.values()` (declaration order).
	const VALUES: &'static [Self] = &[CodeFeature::SWITCH, CodeFeature::NEW_ARRAY];

	/// Java `Enum.ordinal()`.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl CodeFeature {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			CodeFeature::SWITCH => "SWITCH",
			CodeFeature::NEW_ARRAY => "NEW_ARRAY",
		}
	}

	/// Java `Enum.toString()` (not overridden in CodeFeature, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(CodeFeature);

impl std::fmt::Display for CodeFeature {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}

/// Java `public class CodeFeaturesAttr implements IJadxAttribute`.
///
/// Stored as `AttrRef<CodeFeaturesAttr>` (TYPES.tsv: equality `identity`, no `equals` / `hashCode`
/// override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv: `codeFeatures: Set<CodeFeature>` (final, never null, `EnumSet`).
pub struct CodeFeaturesAttr {
	code_features: EnumSet<CodeFeature>,
}

crate::java_object!(CodeFeaturesAttr, "jadx.core.dex.attributes.nodes.CodeFeaturesAttr");

impl CodeFeaturesAttr {
	/// Java implicit constructor (field initializer `codeFeatures = EnumSet.noneOf(..)`).
	pub fn new() -> CodeFeaturesAttr {
		CodeFeaturesAttr {
			code_features: EnumSet::none_of(),
		}
	}

	/// Java `public Set<CodeFeature> getCodeFeatures()`: the internal set (live view), returned by
	/// reference (PORTING.md "getter returning an internal list").
	pub fn get_code_features(&self) -> &EnumSet<CodeFeature> {
		&self.code_features
	}

	/// `_mut` twin of `getCodeFeatures()`: `add` mutates the returned set in Java.
	pub fn get_code_features_mut(&mut self) -> &mut EnumSet<CodeFeature> {
		&mut self.code_features
	}

	/// Java `@Override public AType<CodeFeaturesAttr> getAttrType()`: `return AType.METHOD_CODE_FEATURES;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::METHOD_CODE_FEATURES
	}

	/// Java `@Override public String toAttrString()`: `"CodeFeatures{" + codeFeatures + '}'`.
	/// The set is concatenated through `AbstractCollection.toString()`: `"[" + elements joined by
	/// ", " + "]"`, in ordinal order; each enum element renders as its `name()`.
	pub fn to_attr_string_jstr(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CodeFeatures{");
		sb.append_char('[' as u16);
		for (i, feature) in self.code_features.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&feature.to_jstring());
		}
		sb.append_char(']' as u16);
		sb.append_char('}' as u16);
		sb.build()
	}

	/// Java `@Override public String toString()`: `return toAttrString();`.
	pub fn to_jstring(&self) -> JStr {
		self.to_attr_string_jstr()
	}
}

/// Java `public static boolean contains(MethodNode mth, CodeFeature feature)`.
pub fn contains(root: &RootNode, mth: MethodId, feature: CodeFeature) -> bool {
	let code_features_attr: Option<AttrRef<CodeFeaturesAttr>> =
		root.arenas.methods[mth].get::<CodeFeaturesAttr>(&a_type::METHOD_CODE_FEATURES);
	let Some(code_features_attr) = code_features_attr else {
		return false;
	};
	code_features_attr.get().get_code_features().contains(feature)
}

/// Java `public static void add(MethodNode mth, CodeFeature feature)`.
pub fn add(root: &mut RootNode, mth: MethodId, feature: CodeFeature) {
	let mut code_features_attr: Option<AttrRef<CodeFeaturesAttr>> =
		root.arenas.methods[mth].get::<CodeFeaturesAttr>(&a_type::METHOD_CODE_FEATURES);
	if code_features_attr.is_none() {
		let new_attr: AttrRef<CodeFeaturesAttr> = AttrRef::new(CodeFeaturesAttr::new());
		root.arenas.methods[mth].add_attr_i_jadx_attribute(new_attr.clone().upcast(|a| a as _));
		code_features_attr = Some(new_attr);
	}
	let code_features_attr: AttrRef<CodeFeaturesAttr> =
		code_features_attr.expect("attr assigned above");
	code_features_attr.get().get_code_features_mut().add(feature);
}

impl IJadxAttribute for CodeFeaturesAttr {
	/// Java `@Override public AType<CodeFeaturesAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		CodeFeaturesAttr::get_attr_type(self)
	}

	/// Java `@Override public String toAttrString()`. Overridden in Java, so the body lives in
	/// `CodeFeaturesAttr::to_attr_string_jstr`. The rendering needs no `cx`.
	fn to_attr_string(&self) -> JStr {
		self.to_attr_string_jstr()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): Java `toAttrString()`; the rendering needs no IR,
/// so `cx` is unused.
impl Attr for CodeFeaturesAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_attr_string_jstr()
	}
}

crate::java_to_string_no_cx!(CodeFeaturesAttr);

impl std::fmt::Display for CodeFeaturesAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
