// Ported from jadx-core/src/main/java/jadx/core/clsp/ClspMethod.java

use std::cmp::Ordering;

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ClspMethodId, MethodInfoId};
use crate::java::{JStr, JStrBuilder};

/// Method node in classpath graph.
///
/// Root-scope arena object, addressed by `ClspMethodId` (TYPES.tsv); stored in
/// `root.arenas.clsp_methods`. Implements `IMethodDetails` via `MethodDetails::Clsp(ClspMethodId)`.
pub struct ClspMethod {
	method_info: MethodInfoId,
	arg_types: Vec<ArgType>,
	return_type: ArgType,
	type_parameters: Vec<ArgType>,
	throw_list: Vec<ArgType>,
	acc_flags: i32,
}

impl ClspMethod {
	pub fn new(
		method_info: MethodInfoId,
		arg_types: Vec<ArgType>,
		return_type: ArgType,
		type_parameters: Vec<ArgType>,
		throw_list: Vec<ArgType>,
		acc_flags: i32,
	) -> ClspMethod {
		ClspMethod {
			method_info,
			arg_types,
			return_type,
			type_parameters,
			throw_list,
			acc_flags,
		}
	}

	// @Override
	pub fn get_method_info(root: &RootNode, this: ClspMethodId) -> MethodInfoId {
		root.arenas.clsp_methods[this].method_info
	}

	// @Override
	pub fn get_return_type(root: &RootNode, this: ClspMethodId) -> ArgType {
		root.arenas.clsp_methods[this].return_type.clone()
	}

	// @Override
	pub fn get_arg_types(root: &RootNode, this: ClspMethodId) -> &[ArgType] {
		&root.arenas.clsp_methods[this].arg_types
	}

	pub fn contains_generic_args(root: &RootNode, this: ClspMethodId) -> bool {
		let m = &root.arenas.clsp_methods[this];
		// Objects.equals(List, List) -> List.equals (element-wise ArgType.equals)
		m.arg_types[..] != *MethodInfo::get_arguments_types(root, m.method_info)
	}

	pub fn get_args_count(root: &RootNode, this: ClspMethodId) -> i32 {
		root.arenas.clsp_methods[this].arg_types.len() as i32
	}

	// @Override
	pub fn get_type_parameters(root: &RootNode, this: ClspMethodId) -> &[ArgType] {
		&root.arenas.clsp_methods[this].type_parameters
	}

	// @Override
	pub fn get_throws(root: &RootNode, this: ClspMethodId) -> &[ArgType] {
		&root.arenas.clsp_methods[this].throw_list
	}

	// @Override
	pub fn is_var_arg(root: &RootNode, this: ClspMethodId) -> bool {
		(root.arenas.clsp_methods[this].acc_flags & access_flags::VARARGS) != 0
	}

	// @Override
	pub fn get_raw_access_flags(root: &RootNode, this: ClspMethodId) -> i32 {
		root.arenas.clsp_methods[this].acc_flags
	}

	/// Java `equals(Object o)`. Callers pass a `ClspMethod`; the `instanceof ClspMethod` check is
	/// carried by the type (`MethodDetails` dispatch compares kinds before calling this).
	pub fn java_equals(root: &RootNode, this: ClspMethodId, o: ClspMethodId) -> bool {
		if this == o {
			return true;
		}
		// JAVA: !(o instanceof ClspMethod) -> false; unreachable for a ClspMethodId argument
		let other = o;
		let this_info = root.arenas.clsp_methods[this].method_info;
		let other_info = root.arenas.clsp_methods[other].method_info;
		MethodInfo::java_equals(root, this_info, Some(other_info))
	}

	/// Java `hashCode()`.
	pub fn java_hash(root: &RootNode, this: ClspMethodId) -> i32 {
		MethodInfo::java_hash(root, root.arenas.clsp_methods[this].method_info)
	}

	/// Java `compareTo(ClspMethod other)`.
	pub fn compare_to(root: &RootNode, this: ClspMethodId, other: ClspMethodId) -> Ordering {
		let this_info = root.arenas.clsp_methods[this].method_info;
		let other_info = root.arenas.clsp_methods[other].method_info;
		MethodInfo::compare_to(root, this_info, other_info)
	}

	/// Java `toAttrString()` override: `IMethodDetails.super.toAttrString() + " (c)"`.
	pub fn to_attr_string_cx(cx: &Ctx<'_>, this: ClspMethodId) -> JStr {
		let mut sb = JStrBuilder::new();
		// JAVA: IMethodDetails.super.toAttrString()
		sb.append(&i_method_details::to_attr_string(cx, &MethodDetails::Clsp(this)));
		sb.append_str(" (c)");
		sb.build()
	}

	/// Java `toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: ClspMethodId) -> JStr {
		let root: &RootNode = &*cx.root;
		let mut sb = JStrBuilder::new();
		sb.append_str("ClspMth{");
		if utils::not_empty_collection(Some(ClspMethod::get_type_parameters(root, this))) {
			sb.append_char('<' as u16);
			sb.append(&utils::list_to_string_iterable(cx, ClspMethod::get_type_parameters(root, this)));
			sb.append_str("> ");
		}
		sb.append(&MethodInfo::get_full_name(root, ClspMethod::get_method_info(root, this)));
		sb.append_char('(' as u16);
		sb.append(&utils::list_to_string_iterable(cx, ClspMethod::get_arg_types(root, this)));
		sb.append_str("):");
		sb.append(&ClspMethod::get_return_type(root, this).to_jstring());
		if ClspMethod::is_var_arg(root, this) {
			sb.append_str(" VARARG");
		}
		let throws_list: &[ArgType] = ClspMethod::get_throws(root, this);
		if utils::not_empty_collection(Some(throws_list)) {
			sb.append_str(" throws ").append(&utils::list_to_string_iterable(cx, throws_list));
		}
		sb.append_char('}' as u16);
		sb.build()
	}
}
