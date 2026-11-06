// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/LocalVarsDebugInfoAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;

use crate::core::dex::attributes::a_type;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::java::{JStr, JStrBuilder};

/// Java `public class LocalVarsDebugInfoAttr implements IJadxAttribute`.
///
/// One `private final List<ILocalVar> localVars` (OWNERSHIP.tsv: final, attr scope, non-null), held
/// as `Vec<Box<dyn ILocalVar>>` (`i_local_var.rs`: owned lists of `ILocalVar` are boxed trait
/// objects). No superclass, so `keepLoaded()` is the interface default (`false`). Stored as
/// `AttrRef<LocalVarsDebugInfoAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode`
/// override, so no `PartialEq` is derived).
pub struct LocalVarsDebugInfoAttr {
	local_vars: Vec<Box<dyn ILocalVar>>,
}

crate::java_object!(LocalVarsDebugInfoAttr, "jadx.core.dex.attributes.nodes.LocalVarsDebugInfoAttr");

impl LocalVarsDebugInfoAttr {
	/// Java `public LocalVarsDebugInfoAttr(List<ILocalVar> localVars)`. Single constructor, so the
	/// name is `new`. The list is taken by value (see `IDebugInfo::into_local_vars`).
	pub fn new(local_vars: Vec<Box<dyn ILocalVar>>) -> LocalVarsDebugInfoAttr {
		LocalVarsDebugInfoAttr { local_vars }
	}

	/// Java `public List<ILocalVar> getLocalVars()`: the internal list (live view), returned by
	/// reference (PORTING.md "getter returning an internal list").
	pub fn get_local_vars(&self) -> &[Box<dyn ILocalVar>] {
		&self.local_vars
	}

	/// Java `public AType<LocalVarsDebugInfoAttr> getAttrType()`: `return AType.LOCAL_VARS_DEBUG_INFO;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::LOCAL_VARS_DEBUG_INFO
	}

	/// Java `public String toString()`: `"Debug Info:\n  " + Utils.listToString(localVars, "\n  ")`.
	///
	/// Each element is rendered by its implementor's `toString()` (`ILocalVar::to_jstring`), which
	/// needs no `cx`, so this method is cx-free.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Debug Info:\n  ");
		sb.append(&utils::list_to_string_iterable_string_function(
			self.local_vars.as_slice(),
			&JStr::from("\n  "),
			|e: &Box<dyn ILocalVar>| e.to_jstring(),
		));
		sb.build()
	}
}

impl IJadxAttribute for LocalVarsDebugInfoAttr {
	/// Java `@Override public AType<LocalVarsDebugInfoAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		LocalVarsDebugInfoAttr::get_attr_type(self)
	}

	/// Inherited `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class
	/// overrides (`to_jstring`). The rendering needs no `cx`, so the cx-free trait method applies.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` is the inherited default
/// (`this.toString()`), which needs no IR, so `cx` is unused.
impl Attr for LocalVarsDebugInfoAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		self.to_jstring()
	}
}

crate::java_to_string_no_cx!(LocalVarsDebugInfoAttr);

impl std::fmt::Display for LocalVarsDebugInfoAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
