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
	// Java `rawFullId = declClass.makeRawFullName() + '.' + shortId`, kept as its two parts (not
	// Java; PORTING.md 26 B2): the class part is the value `makeRawFullName()` returned when this
	// object was built, interned per declaring class (`RootArenas.class_raw_name`), so the
	// methods of one class share one string; `get_raw_full_id` joins the parts.
	raw_cls_name: JStr,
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
		let raw_cls_name = intern_raw_cls_name(root, decl_class, ClassInfo::make_raw_full_name(root, decl_class));
		// from_ref and from_details look up in InfoStorage before calling this, so every slot is
		// a kept, unique MethodInfo (PORTING.md 22f item 2, 23g M6).
		let this = root.arenas.method_infos.alloc(MethodInfo {
			name: name.clone(),
			alias: name,
			decl_class,
			arg_types: args.into_items().into_boxed_slice(),
			ret_type,
			short_id,
			raw_cls_name,
			// Java assigns the cached hash in the last constructor statement (calcHashCode()).
			hash: 0,
		});
		let hash = MethodInfo::calc_hash_code(root, this);
		root.arenas.method_infos[this].hash = hash;
		this
	}
}

/// Not Java (PORTING.md 26 B2): the shared copy of `raw` (a `makeRawFullName()` value of
/// `decl_class`) in `RootArenas.class_raw_name`. The column holds the last value seen for the class;
/// a different value (the class info was renamed in between) replaces it, so every `MethodInfo`
/// keeps exactly the string Java's constructor would have used.
fn intern_raw_cls_name(root: &mut RootNode, decl_class: ClassInfoId, raw: JStr) -> JStr {
	let slot = root.arenas.class_raw_name.slot_or_default(decl_class);
	match slot {
		Some(prev) if *prev == raw => prev.clone(),
		_ => {
			*slot = Some(raw.clone());
			raw
		}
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
			drop(new_mth_key);
			alloc_new(root, parent_class, name, args, return_type, short_id)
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
	drop(new_mth_key);
	alloc_new(root, decl_class, name, args, ret_type, short_id)
}

/// The miss path of `from_ref` / `from_details`: Java `new MethodInfo(...)` +
/// `InfoStorage.putMethod(newMth)`. The name and short id are interned first (not Java; PORTING.md
/// 26 B2), so the object and its storage key share one copy of each string with every equal one.
fn alloc_new(
	root: &mut RootNode,
	decl_class: ClassInfoId,
	name: JStr,
	args: JList<ArgType>,
	ret_type: ArgType,
	short_id: JStr,
) -> MethodInfoId {
	let storage = root.get_info_storage_mut();
	let name = storage.intern_str(name);
	let short_id = storage.intern_str(short_id);
	let key = MethodInfoKey::new(short_id.clone(), ClassInfo::get_type(root, decl_class).clone());
	let new_mth = MethodInfo::new(root, decl_class, name, args, ret_type, short_id);
	root.get_info_storage_mut().put_method(new_mth, key)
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
		let m = &root.arenas.method_infos[this];
		let mut units = Vec::with_capacity(m.raw_cls_name.len_utf16() + 1 + m.short_id.len_utf16());
		units.extend_from_slice(m.raw_cls_name.as_utf16());
		units.push('.' as u16);
		units.extend_from_slice(m.short_id.as_utf16());
		JStr::from_utf16(&units)
	}

	/// `getRawFullId().equals(s)` without building the joined string (not Java; PORTING.md 26 B2).
	pub fn raw_full_id_equals(root: &RootNode, this: MethodInfoId, s: &str) -> bool {
		let m = &root.arenas.method_infos[this];
		let cls = m.raw_cls_name.as_utf16();
		let short = m.short_id.as_utf16();
		let mut it = s.encode_utf16();
		cls.iter().all(|&u| it.next() == Some(u))
			&& it.next() == Some('.' as u16)
			&& short.iter().all(|&u| it.next() == Some(u))
			&& it.next().is_none()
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
