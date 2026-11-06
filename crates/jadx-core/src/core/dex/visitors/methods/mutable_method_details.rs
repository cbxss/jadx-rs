// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/methods/MutableMethodDetails.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::ir::MethodInfoId;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public class MutableMethodDetails implements IMethodDetails`.
///
/// TYPES.tsv: scope `attr`, Rust type `AttrRef<MutableMethodDetails>`, equality `identity` (no
/// `equals` / `hashCode` override, so no `PartialEq`). Held in `MethodDetails::Mutable(..)`
/// (`IMethodDetails` ref-enum).
///
/// Fields per OWNERSHIP.tsv. The list fields are Java `List`s (PORTING.md: `List` field ->
/// `JList<T>`); the constructor wraps them with `Collections.unmodifiableList` (`JList::unmodifiable`),
/// the setters store the caller's list (taken by ownership).
pub struct MutableMethodDetails {
	mth_info: MethodInfoId,
	ret_type: ArgType,
	arg_types: JList<ArgType>,
	type_params: JList<ArgType>,
	throw_types: JList<ArgType>,
	var_arg: bool,
	acc_flags: i32,
}

impl MutableMethodDetails {
	/// Java `public MutableMethodDetails(IMethodDetails base)`. Single constructor: `new`.
	/// `IMethodDetails` getters dispatch on the ref-enum; the `Mth` variant reads the `MethodNode`
	/// in the root arenas, so `root` is passed.
	// JAVA: Collections.unmodifiableList(..) is a read-only view of base's list; here it is an
	// unmodifiable copy (base lists are replaced, not mutated in place, by their owners).
	pub fn new(root: &RootNode, base: &MethodDetails) -> MutableMethodDetails {
		let mth_info = i_method_details::get_method_info(root, base);
		let ret_type = i_method_details::get_return_type(root, base);
		let arg_types = JList::unmodifiable(i_method_details::get_arg_types(root, base));
		let type_params = JList::unmodifiable(i_method_details::get_type_parameters(root, base));
		let throw_types = JList::unmodifiable(i_method_details::get_throws(root, base));
		let var_arg = i_method_details::is_var_arg(root, base);
		let acc_flags = i_method_details::get_raw_access_flags(root, base);
		MutableMethodDetails {
			mth_info,
			ret_type,
			arg_types,
			type_params,
			throw_types,
			var_arg,
			acc_flags,
		}
	}

	/// Java `@Override public MethodInfo getMethodInfo()`.
	pub fn get_method_info(&self) -> MethodInfoId {
		self.mth_info
	}

	/// Java `@Override public ArgType getReturnType()`.
	pub fn get_return_type(&self) -> ArgType {
		self.ret_type.clone()
	}

	/// Java `@Override public List<ArgType> getArgTypes()`.
	// JAVA: returns the stored (unmodifiable) list; here an owned snapshot, because the object lives
	// behind an `AttrRef` (`Shared`) guard that a borrow cannot outlive (see i_method_details.rs
	// `get_arg_types`). The setters replace the list, so the snapshot matches Java's view.
	pub fn get_arg_types(&self) -> Vec<ArgType> {
		self.arg_types.to_vec()
	}

	/// Java `@Override public List<ArgType> getTypeParameters()`.
	pub fn get_type_parameters(&self) -> Vec<ArgType> {
		self.type_params.to_vec()
	}

	/// Java `@Override public List<ArgType> getThrows()`.
	pub fn get_throws(&self) -> Vec<ArgType> {
		self.throw_types.to_vec()
	}

	/// Java `@Override public boolean isVarArg()`.
	pub fn is_var_arg(&self) -> bool {
		self.var_arg
	}

	/// Java `public void setRetType(ArgType retType)`.
	pub fn set_ret_type(&mut self, ret_type: ArgType) {
		self.ret_type = ret_type;
	}

	/// Java `public void setArgTypes(List<ArgType> argTypes)`.
	pub fn set_arg_types(&mut self, arg_types: JList<ArgType>) {
		self.arg_types = arg_types;
	}

	/// Java `public void setTypeParams(List<ArgType> typeParams)`.
	pub fn set_type_params(&mut self, type_params: JList<ArgType>) {
		self.type_params = type_params;
	}

	/// Java `public void setThrowTypes(List<ArgType> throwTypes)`.
	pub fn set_throw_types(&mut self, throw_types: JList<ArgType>) {
		self.throw_types = throw_types;
	}

	/// Java `public void setVarArg(boolean varArg)`.
	pub fn set_var_arg(&mut self, var_arg: bool) {
		self.var_arg = var_arg;
	}

	/// Java `@Override public int getRawAccessFlags()`.
	pub fn get_raw_access_flags(&self) -> i32 {
		self.acc_flags
	}

	/// Java `public void setRawAccessFlags(int accFlags)`.
	pub fn set_raw_access_flags(&mut self, acc_flags: i32) {
		self.acc_flags = acc_flags;
	}

	/// Inherited `IMethodDetails.getAttrType()` default: `return AType.METHOD_DETAILS;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::METHOD_DETAILS
	}

	/// Java `@Override public String toAttrString()`:
	/// `IMethodDetails.super.toAttrString() + " (mut)"`.
	pub fn to_attr_string(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.i_method_details_to_attr_string());
		sb.append_str(" (mut)");
		sb.build()
	}

	/// `IMethodDetails.super.toAttrString()`: the interface default body (IMethodDetails.java
	/// `default String toAttrString()`) evaluated against this object's getters.
	// JAVA: interface default body applied to `this`; the guide has no shared form for calling an
	// interface default from an override (see guide_gaps).
	fn i_method_details_to_attr_string(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("MD:");
		let type_params = self.get_type_parameters();
		if utils::not_empty_collection(Some(&type_params)) {
			sb.append_char('<' as u16);
			sb.append(&utils::list_to_string_iterable_function(&type_params, |t: &ArgType| t.to_jstring()));
			sb.append_str(">:");
		}
		sb.append_char('(' as u16);
		sb.append(&utils::list_to_string_iterable_function(&self.get_arg_types(), |t: &ArgType| t.to_jstring()));
		sb.append_str("):");
		sb.append(&self.get_return_type().to_jstring());
		if self.is_var_arg() {
			sb.append_str(" VARARG");
		}
		let throws_list = self.get_throws();
		if utils::not_empty_collection(Some(&throws_list)) {
			sb.append_str(" throws ");
			sb.append(&utils::list_to_string_iterable_function(&throws_list, |t: &ArgType| t.to_jstring()));
		}
		sb.build()
	}

	/// Java `@Override public String toString()`: `"Mutable" + toAttrString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Mutable");
		sb.append(&self.to_attr_string());
		sb.build()
	}
}

impl IJadxAttribute for MutableMethodDetails {
	/// Inherited `IMethodDetails.getAttrType()` default.
	fn get_attr_type(&self) -> AttrTypeKey {
		MutableMethodDetails::get_attr_type(self)
	}

	/// Java `@Override public String toAttrString()`; renders no IR, so the cx-free method applies.
	fn to_attr_string(&self) -> JStr {
		MutableMethodDetails::to_attr_string(self)
	}
}

crate::java_object!(MutableMethodDetails, "jadx.core.dex.visitors.methods.MutableMethodDetails");

/// Core attribute view (`ir/context.rs` `Attr`): `toAttrString()` reads no context.
impl Attr for MutableMethodDetails {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		let _ = cx;
		MutableMethodDetails::to_attr_string(self)
	}
}

crate::java_to_string_no_cx!(MutableMethodDetails);

impl std::fmt::Display for MutableMethodDetails {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
