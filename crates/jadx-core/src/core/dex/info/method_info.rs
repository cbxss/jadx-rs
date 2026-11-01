// Ported from jadx-core/src/main/java/jadx/core/dex/info/MethodInfo.java

use std::cmp::Ordering;

use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;

use crate::core::codegen::type_gen;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::info_storage::MethodInfoKey;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassInfoId, MethodInfoId};
use crate::java::{JList, JStr, JStrBuilder};

/// Root-scope arena object, addressed by `MethodInfoId` (TYPES.tsv).
pub struct MethodInfo {
	name: JStr,
	ret_type: ArgType,
	// PORTING.md v2 requires JList for Java List fields, including table rows rendered as Vec.
	arg_types: JList<ArgType>,
	decl_class: ClassInfoId,
	short_id: JStr,
	raw_full_id: JStr,
	hash: i32,

	alias: JStr,
}

impl MethodInfo {
	fn new(
		root: &mut RootNode,
		decl_class: ClassInfoId,
		name: JStr,
		args: JList<ArgType>,
		ret_type: ArgType,
	) -> MethodInfoId {
		let short_id = make_short_id(&name, &args, Some(&ret_type));
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::make_raw_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&short_id);
		let raw_full_id = sb.build();
		let this = MethodInfo::alloc(
			root,
			MethodInfo {
				name: name.clone(),
				alias: name,
				decl_class,
				arg_types: args,
				ret_type,
				short_id,
				raw_full_id,
				// Java assigns the cached hash in the last constructor statement.
				hash: 0,
			},
		);
		let hash = MethodInfo::calc_hash_code(root, this);
		MethodInfo::of_mut(root, this).hash = hash;
		this
	}
}

pub fn from_ref(root: &mut RootNode, method_ref: &mut dyn IMethodRef) -> MethodInfoId {
	// Re-fetch root.getInfoStorage() at each use rather than retaining a root borrow
	// across ClassInfo.fromType, which can update the same storage.
	let uniq_id = method_ref.get_uniq_id();
	if uniq_id != 0 {
		let prev_mth = root.get_info_storage().get_by_uniq_id(uniq_id);
		if let Some(prev_mth) = prev_mth {
			return prev_mth;
		}
	}
	method_ref.load();
	let parent_cls_type = arg_type::parse_string(&method_ref.get_parent_class_type());
	let parent_class = class_info::from_type(root, Some(&parent_cls_type));
	let return_type = arg_type::parse_string(&method_ref.get_return_type());
	// Utils.java:346-354: null or empty input maps to an empty list; otherwise parse in order.
	// The IMethodRef/IMethodProto Rust ports are unavailable: do not assume a non-null getter.
	let args: JList<ArgType> = todo!("MethodInfo.java:51: needs specified nullable IMethodRef.get_arg_types API for Utils.collectionMap (Utils.java:346-354)");
	let new_mth = MethodInfo::new(root, parent_class, method_ref.get_name(), args, return_type);
	// InfoStorage's value key must use Java equality, not MethodInfoId identity.
	let new_mth_key = MethodInfoKey::new(
		MethodInfo::get_short_id(root, new_mth),
		ClassInfo::get_type(root, parent_class),
	);
	let uniq_mth = root.get_info_storage().put_method(new_mth, new_mth_key);
	if uniq_id != 0 {
		root.get_info_storage().put_by_uniq_id(uniq_id, uniq_mth);
	}
	uniq_mth
}

pub fn from_details(
	root: &mut RootNode,
	decl_class: ClassInfoId,
	name: JStr,
	args: JList<ArgType>,
	ret_type: ArgType,
) -> MethodInfoId {
	let new_mth = MethodInfo::new(root, decl_class, name, args, ret_type);
	let new_mth_key = MethodInfoKey::new(
		MethodInfo::get_short_id(root, new_mth),
		ClassInfo::get_type(root, decl_class),
	);
	root.get_info_storage().put_method(new_mth, new_mth_key)
}

pub fn from_method_proto(
	root: &mut RootNode,
	decl_class: ClassInfoId,
	name: JStr,
	proto: &dyn IMethodProto,
) -> MethodInfoId {
	// Utils.java:346-354: null or empty input maps to an empty list; otherwise parse in order.
	// The IMethodProto Rust port is unavailable: do not guess its nullable getter contract.
	let args: JList<ArgType> = todo!("MethodInfo.java:66: needs specified nullable IMethodProto.get_arg_types API for Utils.collectionMap (Utils.java:346-354)");
	let return_type = arg_type::parse_string(&proto.get_return_type());
	from_details(root, decl_class, name, args, return_type)
}

impl MethodInfo {
	pub fn make_signature_boolean(root: &RootNode, this: MethodInfoId, include_ret_type: bool) -> JStr {
		MethodInfo::make_signature_boolean_boolean(root, this, false, include_ret_type)
	}

	pub fn make_signature_boolean_boolean(
		root: &RootNode,
		this: MethodInfoId,
		use_alias: bool,
		include_ret_type: bool,
	) -> JStr {
		let name = if use_alias {
			MethodInfo::of(root, this).alias.clone()
		} else {
			MethodInfo::of(root, this).name.clone()
		};
		let arg_types = MethodInfo::of(root, this).arg_types.clone();
		let ret_type = if include_ret_type {
			Some(MethodInfo::of(root, this).ret_type.clone())
		} else {
			None
		};
		make_short_id(&name, &arg_types, ret_type.as_ref())
	}
}

pub fn make_short_id(name: &JStr, arg_types: &[ArgType], ret_type: Option<&ArgType>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append(name);
	sb.append_char('(' as u16);
	for arg in arg_types {
		sb.append(&type_gen::signature(arg));
	}
	sb.append_char(')' as u16);
	if let Some(ret_type) = ret_type {
		sb.append(&type_gen::signature(ret_type));
	}
	sb.build()
}

impl MethodInfo {
	pub fn is_overloaded_by(root: &RootNode, this: MethodInfoId, other_mth_info: MethodInfoId) -> bool {
		MethodInfo::of(root, this).arg_types.len() == MethodInfo::of(root, other_mth_info).arg_types.len()
			&& MethodInfo::of(root, this).name == MethodInfo::of(root, other_mth_info).name
			&& MethodInfo::of(root, this).short_id != MethodInfo::of(root, other_mth_info).short_id
	}

	pub fn get_name(root: &RootNode, this: MethodInfoId) -> JStr {
		MethodInfo::of(root, this).name.clone()
	}

	pub fn get_full_name(root: &RootNode, this: MethodInfoId) -> JStr {
		let decl_class = MethodInfo::of(root, this).decl_class;
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&MethodInfo::of(root, this).name);
		sb.build()
	}

	pub fn get_alias_full_name(root: &RootNode, this: MethodInfoId) -> JStr {
		let decl_class = MethodInfo::of(root, this).decl_class;
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_alias_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&MethodInfo::of(root, this).alias);
		sb.build()
	}

	pub fn get_full_id(root: &RootNode, this: MethodInfoId) -> JStr {
		let decl_class = MethodInfo::of(root, this).decl_class;
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&MethodInfo::of(root, this).short_id);
		sb.build()
	}

	pub fn get_raw_full_id(root: &RootNode, this: MethodInfoId) -> JStr {
		MethodInfo::of(root, this).raw_full_id.clone()
	}

	/// Method name and signature.
	pub fn get_short_id(root: &RootNode, this: MethodInfoId) -> JStr {
		MethodInfo::of(root, this).short_id.clone()
	}

	pub fn get_decl_class(root: &RootNode, this: MethodInfoId) -> ClassInfoId {
		MethodInfo::of(root, this).decl_class
	}

	pub fn get_return_type(root: &RootNode, this: MethodInfoId) -> ArgType {
		MethodInfo::of(root, this).ret_type.clone()
	}

	pub fn get_arguments_types(root: &RootNode, this: MethodInfoId) -> &JList<ArgType> {
		&MethodInfo::of(root, this).arg_types
	}

	pub fn get_args_count(root: &RootNode, this: MethodInfoId) -> i32 {
		MethodInfo::of(root, this).arg_types.len() as i32
	}

	pub fn is_constructor(root: &RootNode, this: MethodInfoId) -> bool {
		MethodInfo::of(root, this).name == "<init>"
	}

	pub fn is_class_init(root: &RootNode, this: MethodInfoId) -> bool {
		MethodInfo::of(root, this).name == "<clinit>"
	}

	pub fn get_alias(root: &RootNode, this: MethodInfoId) -> JStr {
		MethodInfo::of(root, this).alias.clone()
	}

	pub fn set_alias(root: &mut RootNode, this: MethodInfoId, alias: JStr) {
		MethodInfo::of_mut(root, this).alias = alias;
	}

	pub fn remove_alias(root: &mut RootNode, this: MethodInfoId) {
		let name = MethodInfo::of(root, this).name.clone();
		MethodInfo::of_mut(root, this).alias = name;
	}

	pub fn has_alias(root: &RootNode, this: MethodInfoId) -> bool {
		MethodInfo::of(root, this).name != MethodInfo::of(root, this).alias
	}

	pub fn calc_hash_code(root: &RootNode, this: MethodInfoId) -> i32 {
		let short_id_hash = MethodInfo::of(root, this).short_id.java_hash();
		let decl_class = MethodInfo::of(root, this).decl_class;
		short_id_hash.wrapping_add(31i32.wrapping_mul(ClassInfo::java_hash(root, decl_class)))
	}

	/// Java hashCode(): return the hash cached by the constructor.
	pub fn java_hash(root: &RootNode, this: MethodInfoId) -> i32 {
		MethodInfo::of(root, this).hash
	}

	/// Java equals(Object). `None` represents null or an object not instanceof MethodInfo.
	pub fn java_equals(root: &RootNode, this: MethodInfoId, obj: Option<MethodInfoId>) -> bool {
		if Some(this) == obj {
			return true;
		}
		let other = match obj {
			Some(other) => other,
			None => return false,
		};
		MethodInfo::of(root, this).short_id == MethodInfo::of(root, other).short_id
			&& ClassInfo::java_equals(
				root,
				MethodInfo::of(root, this).decl_class,
				Some(MethodInfo::of(root, other).decl_class),
			)
	}

	pub fn compare_to(root: &RootNode, this: MethodInfoId, other: MethodInfoId) -> Ordering {
		let decl_class = MethodInfo::of(root, this).decl_class;
		let other_decl_class = MethodInfo::of(root, other).decl_class;
		let cls_cmp = ClassInfo::compare_to(root, decl_class, other_decl_class);
		if cls_cmp != Ordering::Equal {
			return cls_cmp;
		}
		MethodInfo::of(root, this).short_id.java_cmp(&MethodInfo::of(root, other).short_id)
	}

	pub fn to_jstring(root: &RootNode, this: MethodInfoId) -> JStr {
		let decl_class = MethodInfo::of(root, this).decl_class;
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&MethodInfo::of(root, this).name);
		sb.append_char('(' as u16);
		// Utils.listToString(argTypes), inlining Utils.java:202-212 with ArgType.toString.
		let arg_types = MethodInfo::of(root, this).arg_types.clone();
		let mut it = arg_types.iter();
		if let Some(arg) = it.next() {
			sb.append(&arg.to_jstring());
		}
		while let Some(arg) = it.next() {
			sb.append_str(", ");
			sb.append(&arg.to_jstring());
		}
		sb.append_str("):");
		let ret_type = MethodInfo::of(root, this).ret_type.clone();
		sb.append(&ret_type.to_jstring());
		sb.build()
	}
}

// Storage-only adapters. The shared core defines Arena and MethodInfoId, but neither
// PORTING.md nor ir/context.rs specifies the RootNode operations that expose this arena.
// Do not invent RootArenas fields or RootNode accessors during the file-by-file port.
impl MethodInfo {
	fn alloc(_root: &mut RootNode, _value: MethodInfo) -> MethodInfoId {
		todo!("MethodInfo.java:27: needs specified root-owned Arena<MethodInfoId, MethodInfo> allocation API")
	}

	fn of(_root: &RootNode, _this: MethodInfoId) -> &MethodInfo {
		todo!("MethodInfo.java:76: needs specified root-owned Arena<MethodInfoId, MethodInfo> lookup API")
	}

	fn of_mut(_root: &mut RootNode, _this: MethodInfoId) -> &mut MethodInfo {
		todo!("MethodInfo.java:157: needs specified root-owned Arena<MethodInfoId, MethodInfo> mutable lookup API")
	}
}
