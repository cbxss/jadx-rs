// Ported from jadx-core/src/main/java/jadx/core/dex/info/MethodInfo.java

use std::cmp::Ordering;

use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;

use crate::core::codegen::type_gen;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::info_storage::MethodInfoKey;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ir::{ClassInfoId, MethodInfoId};
use crate::java::{JList, JStr, JStrBuilder};

/// Root-scope arena object, addressed by `MethodInfoId` (TYPES.tsv); stored in
/// `root.arenas.method_infos`.
pub struct MethodInfo {
	name: JStr,
	ret_type: ArgType,
	// Java List field. Only read as a slice, so the exact-length boxed slice of the `JList` the
	// constructor gets (PORTING.md 25 L4: 16 B instead of 32 B, no spare capacity).
	arg_types: Box<[ArgType]>,
	decl_class: ClassInfoId,
	short_id: JStr,
	raw_full_id: JStr,
	hash: i32,

	alias: JStr,
}

const _: () = assert!(std::mem::size_of::<MethodInfo>() == 96);

impl MethodInfo {
	fn new(
		root: &mut RootNode,
		decl_class: ClassInfoId,
		name: JStr,
		args: JList<ArgType>,
		ret_type: ArgType,
		// Java `this.shortId = makeShortId(name, argTypes, retType)`: computed once by the caller,
		// which also uses it for the InfoStorage key (one shared string, not two copies).
		short_id: JStr,
	) -> MethodInfoId {
		let raw_cls_name = ClassInfo::make_raw_full_name(root, decl_class);
		// `declClass.makeRawFullName() + '.' + shortId`, concatenated in one exact-size buffer.
		let mut units = Vec::with_capacity(raw_cls_name.len_utf16() + 1 + short_id.len_utf16());
		units.extend_from_slice(raw_cls_name.as_utf16());
		units.push('.' as u16);
		units.extend_from_slice(short_id.as_utf16());
		let raw_full_id = JStr::from_utf16(&units);
		// from_ref and from_details look up in InfoStorage before calling this, so every slot is
		// a kept, unique MethodInfo (PORTING.md 22f item 2, 23g M6).
		let this = root.arenas.method_infos.alloc(MethodInfo {
			name: name.clone(),
			alias: name,
			decl_class,
			arg_types: args.into_items().into_boxed_slice(),
			ret_type,
			short_id,
			raw_full_id,
			// Java assigns the cached hash in the last constructor statement (calcHashCode()).
			hash: 0,
		});
		let hash = MethodInfo::calc_hash_code(root, this);
		root.arenas.method_infos[this].hash = hash;
		this
	}
}

pub fn from_ref(root: &mut RootNode, method_ref: &mut dyn IMethodRef) -> MethodInfoId {
	// InfoStorage infoStorage = root.getInfoStorage(): re-fetched at each use instead of holding
	// a root borrow across ClassInfo.fromType, which also updates the same storage.
	let uniq_id = method_ref.get_uniq_id();
	if uniq_id != 0 {
		let prev_mth = root.get_info_storage().get_by_uniq_id(uniq_id);
		if let Some(prev_mth) = prev_mth {
			return prev_mth;
		}
	}
	method_ref.load();
	let parent_cls_type = arg_type::parse_string(&method_ref.get_parent_class_type());
	let parent_class = class_info::from_type(root, &parent_cls_type);
	let return_type = arg_type::parse_string(&method_ref.get_return_type());
	let args = utils::collection_map(method_ref.get_arg_types(), |t| arg_type::parse_string(t));
	let name = method_ref.get_name();
	// Java `new MethodInfo(...)` + `InfoStorage.putMethod(newMth)`. As in from_details: uniqueMethods
	// is keyed by MethodInfo.equals/hashCode (shortId + declClass), which only read the
	// constructor arguments, so look up first and allocate the arena slot only on a miss. Java's
	// discarded duplicate has no observable effect (PORTING.md 23g M6).
	let short_id = make_short_id(&name, &args, Some(&return_type));
	let new_mth_key = MethodInfoKey::new(short_id.clone(), ClassInfo::get_type(root, parent_class).clone());
	let uniq_mth = match root.get_info_storage().find_method(&new_mth_key) {
		Some(prev) => prev,
		None => {
			let new_mth = MethodInfo::new(root, parent_class, name, args, return_type, short_id);
			root.get_info_storage_mut().put_method(new_mth, new_mth_key)
		}
	};
	if uniq_id != 0 {
		root.get_info_storage_mut().put_by_uniq_id(uniq_id, uniq_mth);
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
	// Java `new MethodInfo(...)` + `InfoStorage.putMethod(newMth)`. uniqueMethods is keyed by
	// MethodInfo's equals/hashCode (shortId + declClass), which only read the constructor
	// arguments, so the lookup runs on them first and the arena slot is allocated only on a
	// miss. Java's discarded duplicate object has no observable effect; the returned object and
	// the relative order of kept slots are unchanged (PORTING.md 22f item 2).
	let short_id = make_short_id(&name, &args, Some(&ret_type));
	let new_mth_key = MethodInfoKey::new(short_id.clone(), ClassInfo::get_type(root, decl_class).clone());
	if let Some(prev) = root.get_info_storage().find_method(&new_mth_key) {
		return prev;
	}
	let new_mth = MethodInfo::new(root, decl_class, name, args, ret_type, short_id);
	root.get_info_storage_mut().put_method(new_mth, new_mth_key)
}

pub fn from_method_proto(
	root: &mut RootNode,
	decl_class: ClassInfoId,
	name: JStr,
	proto: &dyn IMethodProto,
) -> MethodInfoId {
	let args = utils::collection_map(proto.get_arg_types(), |t| arg_type::parse_string(t));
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
		let m = &root.arenas.method_infos[this];
		make_short_id(
			if use_alias { &m.alias } else { &m.name },
			&m.arg_types,
			if include_ret_type { Some(&m.ret_type) } else { None },
		)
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
		let m = &root.arenas.method_infos[this];
		let other = &root.arenas.method_infos[other_mth_info];
		m.arg_types.len() == other.arg_types.len() && m.name == other.name && m.short_id != other.short_id
	}

	pub fn get_name(root: &RootNode, this: MethodInfoId) -> JStr {
		root.arenas.method_infos[this].name.clone()
	}

	pub fn get_full_name(root: &RootNode, this: MethodInfoId) -> JStr {
		let decl_class = root.arenas.method_infos[this].decl_class;
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&root.arenas.method_infos[this].name);
		sb.build()
	}

	pub fn get_alias_full_name(root: &RootNode, this: MethodInfoId) -> JStr {
		let decl_class = root.arenas.method_infos[this].decl_class;
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_alias_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&root.arenas.method_infos[this].alias);
		sb.build()
	}

	pub fn get_full_id(root: &RootNode, this: MethodInfoId) -> JStr {
		let decl_class = root.arenas.method_infos[this].decl_class;
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_full_name(root, decl_class));
		sb.append_char('.' as u16);
		sb.append(&root.arenas.method_infos[this].short_id);
		sb.build()
	}

	pub fn get_raw_full_id(root: &RootNode, this: MethodInfoId) -> JStr {
		root.arenas.method_infos[this].raw_full_id.clone()
	}

	/// Method name and signature
	/// Borrowed from the root-scoped `MethodInfo`; owned callers clone.
	pub fn get_short_id(root: &RootNode, this: MethodInfoId) -> &JStr {
		&root.arenas.method_infos[this].short_id
	}

	pub fn get_decl_class(root: &RootNode, this: MethodInfoId) -> ClassInfoId {
		root.arenas.method_infos[this].decl_class
	}

	pub fn get_return_type(root: &RootNode, this: MethodInfoId) -> ArgType {
		root.arenas.method_infos[this].ret_type.clone()
	}

	pub fn get_arguments_types(root: &RootNode, this: MethodInfoId) -> &[ArgType] {
		&root.arenas.method_infos[this].arg_types
	}

	pub fn get_args_count(root: &RootNode, this: MethodInfoId) -> i32 {
		root.arenas.method_infos[this].arg_types.len() as i32
	}

	pub fn is_constructor(root: &RootNode, this: MethodInfoId) -> bool {
		root.arenas.method_infos[this].name == "<init>"
	}

	pub fn is_class_init(root: &RootNode, this: MethodInfoId) -> bool {
		root.arenas.method_infos[this].name == "<clinit>"
	}

	pub fn get_alias(root: &RootNode, this: MethodInfoId) -> JStr {
		root.arenas.method_infos[this].alias.clone()
	}

	pub fn set_alias(root: &mut RootNode, this: MethodInfoId, alias: JStr) {
		root.arenas.method_infos[this].alias = alias;
	}

	pub fn remove_alias(root: &mut RootNode, this: MethodInfoId) {
		let m = &mut root.arenas.method_infos[this];
		m.alias = m.name.clone();
	}

	pub fn has_alias(root: &RootNode, this: MethodInfoId) -> bool {
		let m = &root.arenas.method_infos[this];
		m.name != m.alias
	}

	pub fn calc_hash_code(root: &RootNode, this: MethodInfoId) -> i32 {
		let m = &root.arenas.method_infos[this];
		m.short_id
			.java_hash()
			.wrapping_add(31i32.wrapping_mul(ClassInfo::java_hash(root, m.decl_class)))
	}

	/// Java hashCode(): the hash cached by the constructor.
	pub fn java_hash(root: &RootNode, this: MethodInfoId) -> i32 {
		root.arenas.method_infos[this].hash
	}

	/// Java equals(Object). `None` = null (InvokeCustomNode.equals passes a nullable implMthInfo).
	pub fn java_equals(root: &RootNode, this: MethodInfoId, obj: Option<MethodInfoId>) -> bool {
		if Some(this) == obj {
			return true;
		}
		let other = match obj {
			Some(other) => other,
			None => return false,
		};
		let m = &root.arenas.method_infos[this];
		let o = &root.arenas.method_infos[other];
		m.short_id == o.short_id && ClassInfo::java_equals(root, m.decl_class, Some(o.decl_class))
	}

	pub fn compare_to(root: &RootNode, this: MethodInfoId, other: MethodInfoId) -> Ordering {
		let m = &root.arenas.method_infos[this];
		let o = &root.arenas.method_infos[other];
		let cls_cmp = ClassInfo::compare_to(root, m.decl_class, o.decl_class);
		if cls_cmp != Ordering::Equal {
			return cls_cmp;
		}
		m.short_id.java_cmp(&o.short_id)
	}

	pub fn to_jstring(root: &RootNode, this: MethodInfoId) -> JStr {
		let m = &root.arenas.method_infos[this];
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::get_full_name(root, m.decl_class));
		sb.append_char('.' as u16);
		sb.append(&m.name);
		sb.append_char('(' as u16);
		// Utils.listToString(argTypes): no Ctx here; ArgType.toString() is context-free, so use the
		// Function overload with Objects::toString (equal to toString() for non-null elements).
		sb.append(&utils::list_to_string_iterable_function(m.arg_types.iter(), |t: &ArgType| t.to_jstring()));
		sb.append_str("):");
		sb.append(&m.ret_type.to_jstring());
		sb.build()
	}
}
