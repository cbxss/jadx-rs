// Ported from jadx-core/src/main/java/jadx/core/clsp/SimpleMethodDetails.java

use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::MethodInfoId;
use crate::java::{JStr, JStrBuilder};

/// Java `public class SimpleMethodDetails implements IMethodDetails`.
/// Method details build from MethodInfo.
/// Note: some fields have unknown values.
///
/// Attribute object (TYPES.tsv scope `attr`, Rust `AttrRef<SimpleMethodDetails>`, identity
/// equality): stored as an `AttrRef` handle, so no `PartialEq` is derived.
///
/// Field per OWNERSHIP.tsv: `SimpleMethodDetails.methodInfo` is `MethodInfo` (final, root scope)
/// -> `MethodInfoId`.
pub struct SimpleMethodDetails {
	method_info: MethodInfoId,
}

impl SimpleMethodDetails {
	/// Java `public SimpleMethodDetails(MethodInfo methodInfo)`.
	pub fn new(method_info: MethodInfoId) -> Self {
		Self { method_info }
	}

	/// Java `@Override public MethodInfo getMethodInfo()`.
	pub fn get_method_info(&self) -> MethodInfoId {
		self.method_info
	}

	/// Java `@Override public ArgType getReturnType()`: `methodInfo.getReturnType()`.
	pub fn get_return_type(&self, root: &RootNode) -> ArgType {
		MethodInfo::get_return_type(root, self.method_info)
	}

	/// Java `@Override public List<ArgType> getArgTypes()`: `methodInfo.getArgumentsTypes()`
	/// (live view of the root-scope list, returned as a slice).
	pub fn get_arg_types<'a>(&self, root: &'a RootNode) -> &'a [ArgType] {
		MethodInfo::get_arguments_types(root, self.method_info)
	}

	/// Java `@Override public List<ArgType> getTypeParameters()`: `Collections.emptyList()`.
	pub fn get_type_parameters(&self) -> &[ArgType] {
		&[]
	}

	/// Java `@Override public List<ArgType> getThrows()`: `Collections.emptyList()`.
	pub fn get_throws(&self) -> &[ArgType] {
		&[]
	}

	/// Java `@Override public boolean isVarArg()`.
	pub fn is_var_arg(&self) -> bool {
		false
	}

	/// Java `@Override public int getRawAccessFlags()`: `AccessFlags.PUBLIC`.
	pub fn get_raw_access_flags(&self) -> i32 {
		access_flags::PUBLIC
	}

	/// Java `@Override public String toString()`:
	/// `"SimpleMethodDetails{" + methodInfo + '}'`, where `methodInfo` is `MethodInfo.toString()`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("SimpleMethodDetails{");
		sb.append(&MethodInfo::to_jstring(root, self.method_info));
		sb.append_char('}' as u16);
		sb.build()
	}

	/// Java `@Override public String toAttrString()`: `IMethodDetails.super.toAttrString() + " (s)"`.
	/// The cx-free trait method cannot run it (it reads root data); core callers use
	/// `Attr::to_attr_string_cx`, which forwards here.
	fn attr_string(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&i_method_details_to_attr_string(root, self));
		sb.append_str(" (s)");
		sb.build()
	}
}

/// Java `IMethodDetails.super.toAttrString()`: the interface default body (IMethodDetails.java),
/// evaluated through this object's getters. Inlined here because the `IMethodDetails` default is
/// not reachable from `SimpleMethodDetails` without dispatching back to the override above.
fn i_method_details_to_attr_string(root: &RootNode, this: &SimpleMethodDetails) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("MD:");
	let type_params = this.get_type_parameters();
	if utils::not_empty_collection(Some(type_params)) {
		sb.append_char('<' as u16);
		sb.append(&utils::list_to_string_iterable_function(type_params, |t: &ArgType| t.to_jstring()));
		sb.append_str(">:");
	}
	sb.append_char('(' as u16);
	sb.append(&utils::list_to_string_iterable_function(this.get_arg_types(root), |t: &ArgType| t.to_jstring()));
	sb.append_str("):");
	sb.append(&this.get_return_type(root).to_jstring());
	if this.is_var_arg() {
		sb.append_str(" VARARG");
	}
	let throws_list = this.get_throws();
	if utils::not_empty_collection(Some(throws_list)) {
		sb.append_str(" throws ");
		sb.append(&utils::list_to_string_iterable_function(throws_list, |t: &ArgType| t.to_jstring()));
	}
	sb.build()
}

impl IJadxAttribute for SimpleMethodDetails {
	/// Java `IMethodDetails.getAttrType()` default (not overridden here): `AType.METHOD_DETAILS`.
	fn get_attr_type(&self) -> AttrTypeKey {
		a_type::METHOD_DETAILS.clone()
	}

	/// Java `@Override public String toAttrString()` (IJadxAttribute.java:17-19). It reads root data
	/// (`methodInfo`, arg types) and so needs root; the input-API trait is cx-free. Core callers
	/// must use `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"SimpleMethodDetails.java: toAttrString() reads MethodInfo through root data; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

crate::java_object!(SimpleMethodDetails, "jadx.core.clsp.SimpleMethodDetails");

/// Core attribute view (context.rs `Attr`): `toAttrString()` with cx, i.e. `attr_string(root)`.
impl Attr for SimpleMethodDetails {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.attr_string(&*cx.root)
	}
}
