// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/DecompileModeOverrideAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::api::decompilation_mode::DecompilationMode;
use crate::core::dex::attributes::a_type;
use crate::ir::context::{Attr, Ctx};
use crate::java::{JStr, JStrBuilder};

/// Java `public class DecompileModeOverrideAttr implements IJadxAttribute`.
///
/// Class with one `private final DecompilationMode mode` (OWNERSHIP.tsv: non-null, value type, so
/// the field is the `Copy` enum itself, not `Option`). No superclass, so `keepLoaded()` is the
/// interface default (`false`). Stored as `AttrRef<DecompileModeOverrideAttr>` (TYPES.tsv: equality
/// `identity`, no `equals`/`hashCode` override, so no `PartialEq` is derived).
pub struct DecompileModeOverrideAttr {
	mode: DecompilationMode,
}

crate::java_object!(DecompileModeOverrideAttr, "jadx.core.dex.attributes.nodes.DecompileModeOverrideAttr");

impl DecompileModeOverrideAttr {
	/// Java `public DecompileModeOverrideAttr(DecompilationMode mode)`. Single constructor, so the
	/// name is `new`.
	pub fn new(mode: DecompilationMode) -> DecompileModeOverrideAttr {
		DecompileModeOverrideAttr { mode }
	}

	/// Java `public DecompilationMode getMode()`. The enum is `Copy`, so the value is returned.
	pub fn get_mode(&self) -> DecompilationMode {
		self.mode
	}

	/// Java `public IJadxAttrType<DecompileModeOverrideAttr> getAttrType()`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::DECOMPILE_MODE_OVERRIDE
	}

	/// Java `public String toString()`: `"DECOMPILE_MODE_OVERRIDE: " + mode`.
	///
	/// `mode` is non-null, so the string concatenation renders `Enum.toString()` (the constant name)
	/// without a `"null"` branch.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("DECOMPILE_MODE_OVERRIDE: ");
		sb.append(&self.mode.to_jstring());
		sb.build()
	}
}

impl IJadxAttribute for DecompileModeOverrideAttr {
	/// Java `getAttrType()` (`@Override`): delegates to the inherent method above.
	fn get_attr_type(&self) -> AttrTypeKey {
		DecompileModeOverrideAttr::get_attr_type(self)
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
impl Attr for DecompileModeOverrideAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(DecompileModeOverrideAttr);

impl std::fmt::Display for DecompileModeOverrideAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
