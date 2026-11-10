// Ported from jadx-core/src/main/java/jadx/core/dex/info/InfoStorage.java

use hashbrown::HashTable;

use crate::core::dex::info::package_info::PackageInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::ir::context::RootArenas;
use crate::ir::{ClassInfoId, FieldInfoId, MethodInfoId};
use crate::java::util::HashMap;
use crate::java::{JStr, JavaHash};

pub struct InfoStorage {
	classes: HashMap<ArgType, ClassInfoId>,
	// Java equals/hashCode on arena objects use their immutable key data, not their IDs.
	// PORTING.md §34 F2: `fields`, `uniqueMethods` and `methods` are only looked up and inserted,
	// never iterated, removed from or exposed, so their iteration order cannot reach output. They
	// are open-addressing tables of IDs: an entry's key is read from the arena object it names
	// (`FieldInfo` name/type/declClass type; `MethodInfo` shortId/declClass type; all final), so
	// no key copy and no per-entry node is stored. Lookup = Java's: same `hashCode` (as the table
	// hash), same `equals`.
	fields: HashTable<FieldInfoId>,
	// use only one MethodInfo instance
	unique_methods: HashTable<MethodInfoId>,
	// can contain same method with different ids (from different files)
	methods: HashTable<(i32, MethodInfoId)>,

	packages: HashMap<JStr, PackageInfo>,

	/// Not Java (PORTING.md 26 B2): one shared copy of each distinct `MethodInfo` name and short
	/// id and `FieldInfo` name string (`intern_str`); since PORTING.md §32 D1 also the class names
	/// inside types held by infos and class/field/method nodes, and `ClassInfo` name parts. Strings
	/// only: nothing computed is looked up here. Never iterated, so its order is irrelevant.
	strings: std::collections::HashSet<JStr, std::hash::BuildHasherDefault<StrHasher>>,
}

/// Hasher of the `strings` interner: FxHash-style mixing of the UTF-16 bytes, 8 at a time.
#[derive(Default)]
pub(crate) struct StrHasher(u64);

impl std::hash::Hasher for StrHasher {
	#[inline]
	fn write(&mut self, bytes: &[u8]) {
		const K: u64 = 0xf135_7aea_2e62_a9c5;
		let mut h = self.0;
		let mut chunks = bytes.chunks_exact(8);
		for c in &mut chunks {
			h = (h ^ u64::from_le_bytes(c.try_into().expect("8 bytes"))).wrapping_mul(K).rotate_left(26);
		}
		for &b in chunks.remainder() {
			h = (h ^ u64::from(b)).wrapping_mul(K).rotate_left(26);
		}
		self.0 = h;
	}

	#[inline]
	fn write_usize(&mut self, n: usize) {
		self.0 = (self.0 ^ n as u64).wrapping_mul(0xf135_7aea_2e62_a9c5).rotate_left(26);
	}

	#[inline]
	fn finish(&self) -> u64 {
		self.0
	}
}

impl InfoStorage {
	/// Java's implicit constructor and field initializers.
	pub fn new() -> InfoStorage {
		InfoStorage {
			classes: HashMap::new(),
			fields: HashTable::new(),
			unique_methods: HashTable::new(),
			methods: HashTable::new(),
			packages: HashMap::new(),
			strings: Default::default(),
		}
	}

	/// Not Java (PORTING.md 26 B2): the shared copy of a string equal to `s` (`s` itself the first
	/// time). Strings are immutable values, so sharing one copy is not observable.
	pub(crate) fn intern_str(&mut self, s: JStr) -> JStr {
		if let Some(prev) = self.strings.get(&s) {
			return prev.clone();
		}
		self.strings.insert(s.clone());
		s
	}

	/// Not Java (PORTING.md §32 D1): the class names inside `type_` become the shared copies in
	/// `strings` (`ArgType::dedup_names_in_place`: only type objects that `type_` alone references
	/// are touched, in place, so no type object's identity changes).
	pub(crate) fn dedup_arg_type(&mut self, type_: &mut ArgType) {
		type_.dedup_names_in_place(&mut |s: &JStr| self.intern_str(s.clone()));
	}

	/// `dedup_arg_type` on each element (PORTING.md §32 D1).
	pub(crate) fn dedup_arg_types(&mut self, types: &mut [ArgType]) {
		for t in types {
			self.dedup_arg_type(t);
		}
	}

	/// `intern_str` on an optional string (PORTING.md §32 D1).
	pub(crate) fn intern_opt(&mut self, s: Option<JStr>) -> Option<JStr> {
		s.map(|s| self.intern_str(s))
	}

	pub fn get_cls(&self, type_: &ArgType) -> Option<ClassInfoId> {
		self.classes.get(type_).copied()
	}

	pub fn put_cls(&mut self, cls: ClassInfoId, type_: ArgType) -> ClassInfoId {
		// The caller reads cls.getType() before mutably borrowing this root-owned storage.
		// JAVA: synchronized(classes)
		let prev = self.classes.insert(type_, cls);
		match prev {
			None => cls,
			Some(prev) => prev,
		}
	}

	pub fn get_by_uniq_id(&self, id: i32) -> Option<MethodInfoId> {
		// JAVA: synchronized(methods)
		self.methods.find(table_hash(id), |&(k, _)| k == id).map(|&(_, m)| m)
	}

	pub fn put_by_uniq_id(&mut self, id: i32, mth: MethodInfoId) {
		// JAVA: synchronized(methods) -- `put`: replaces the value of an existing key.
		match self.methods.entry(table_hash(id), |&(k, _)| k == id, |&(k, _)| table_hash(k)) {
			hashbrown::hash_table::Entry::Occupied(mut e) => e.get_mut().1 = mth,
			hashbrown::hash_table::Entry::Vacant(e) => {
				e.insert((id, mth));
			}
		}
	}

	/// The lookup half of Java `putMethod(newMth)`: `method_info::from_details` looks up by
	/// content first and allocates the arena slot only on a miss (PORTING.md 22f item 2).
	pub(crate) fn find_method(&self, key: &MethodInfoKey, arenas: &RootArenas) -> Option<MethodInfoId> {
		// JAVA: synchronized(uniqueMethods)
		self.unique_methods.find(table_hash(key.java_hash()), |&m| method_key_eq(arenas, m, key)).copied()
	}

	/// The insert half of Java `putMethod(newMth)`: `new_mth` is the arena object just built from
	/// the same data as `key` (its cached `hash` is `key.java_hash()`).
	pub(crate) fn put_method(&mut self, new_mth: MethodInfoId, key: MethodInfoKey, arenas: &RootArenas) -> MethodInfoId {
		// JAVA: synchronized(uniqueMethods)
		let h = table_hash(key.java_hash());
		let entry = self.unique_methods.entry(h, |&m| method_key_eq(arenas, m, &key), |&m| {
			table_hash(arenas.method_infos[m].stored_hash())
		});
		match entry {
			hashbrown::hash_table::Entry::Occupied(e) => *e.get(),
			hashbrown::hash_table::Entry::Vacant(e) => {
				e.insert(new_mth);
				new_mth
			}
		}
	}

	/// Java `getField(field)` split in two: the lookup half. `field_info::from`/`from_ref`
	/// look up by content first and allocate the arena slot only on a miss (PORTING.md 22f
	/// item 1), so a hit leaves no throwaway `FieldInfo` slot; the result is the same object.
	pub(crate) fn find_field(&self, key: &FieldInfoKey, arenas: &RootArenas) -> Option<FieldInfoId> {
		// JAVA: synchronized(fields)
		self.fields.find(table_hash(key.java_hash()), |&f| field_key_eq(arenas, f, key)).copied()
	}

	/// The insert half of Java `getField(field)`, called only after `find_field` missed.
	pub(crate) fn put_field(&mut self, field: FieldInfoId, key: FieldInfoKey, arenas: &RootArenas) -> FieldInfoId {
		// JAVA: synchronized(fields)
		let h = table_hash(key.java_hash());
		self.fields.insert_unique(h, field, |&f| table_hash(field_java_hash(arenas, f)));
		field
	}

	pub fn get_pkg(&self, full_name: &JStr) -> Option<&PackageInfo> {
		self.packages.get(full_name)
	}

	pub fn put_pkg(&mut self, pkg: PackageInfo) {
		self.packages.insert(pkg.get_full_name().clone(), pkg);
	}
}

impl Default for InfoStorage {
	fn default() -> Self {
		Self::new()
	}
}

/// PORTING.md §34 F2: table hash from a Java `hashCode` (spreads the 32 bits over the 64-bit
/// hash; equal keys have equal Java hashes, so equal table hashes).
#[inline]
fn table_hash(h: i32) -> u64 {
	(h as u32 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// `MethodInfo.equals` between arena object `m` and `key` (shortId, declClass type).
fn method_key_eq(arenas: &RootArenas, m: MethodInfoId, key: &MethodInfoKey) -> bool {
	let mi = &arenas.method_infos[m];
	*mi.stored_short_id() == key.short_id && *arenas.class_infos[mi.stored_decl_class()].stored_type() == key.decl_class_type
}

/// `FieldInfo.equals` between arena object `f` and `key` (name, type, declClass type).
fn field_key_eq(arenas: &RootArenas, f: FieldInfoId, key: &FieldInfoKey) -> bool {
	let fi = &arenas.field_infos[f];
	*fi.stored_name() == key.name
		&& *fi.stored_type() == key.type_
		&& *arenas.class_infos[fi.stored_decl_class()].stored_type() == key.decl_class_type
}

/// `FieldInfo.hashCode` of arena object `f` (same formula as `FieldInfoKey::java_hash`).
fn field_java_hash(arenas: &RootArenas, f: FieldInfoId) -> i32 {
	let fi = &arenas.field_infos[f];
	let mut result = fi.stored_name().java_hash();
	result = 31i32.wrapping_mul(result).wrapping_add(fi.stored_type().java_hash());
	result = 31i32.wrapping_mul(result).wrapping_add(arenas.class_infos[fi.stored_decl_class()].stored_type().java_hash());
	result
}

/// FieldInfo.equals reads name, type and declClass; ClassInfo.equals reads its final type.
/// Keeping the declaring class's type also handles equal, non-interned ClassInfo objects.
/// Alias and class-name mutations must not affect this key.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FieldInfoKey {
	name: JStr,
	type_: ArgType,
	decl_class_type: ArgType,
}

impl FieldInfoKey {
	pub(crate) fn new(name: JStr, type_: ArgType, decl_class_type: ArgType) -> FieldInfoKey {
		FieldInfoKey { name, type_, decl_class_type }
	}
}

impl JavaHash for FieldInfoKey {
	fn java_hash(&self) -> i32 {
		let mut result = self.name.java_hash();
		result = 31i32.wrapping_mul(result).wrapping_add(self.type_.java_hash());
		result = 31i32.wrapping_mul(result).wrapping_add(self.decl_class_type.java_hash());
		result
	}
}

/// MethodInfo.equals reads shortId and declClass; both are final in Java.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct MethodInfoKey {
	short_id: JStr,
	decl_class_type: ArgType,
}

impl MethodInfoKey {
	pub(crate) fn new(short_id: JStr, decl_class_type: ArgType) -> MethodInfoKey {
		MethodInfoKey { short_id, decl_class_type }
	}
}

impl JavaHash for MethodInfoKey {
	fn java_hash(&self) -> i32 {
		self.short_id
			.java_hash()
			.wrapping_add(31i32.wrapping_mul(self.decl_class_type.java_hash()))
	}
}

#[cfg(test)]
mod d1_tests {
	//! PORTING.md §32 D1: name dedup shares string storage only; type objects, equality, hashes and
	//! text are unchanged, and a type object with other references is left alone.
	use super::*;
	use crate::core::dex::instructions::args::arg_type;
	use crate::core::dex::nodes::parser::signature_parser::SignatureParser;

	fn sig(s: &str) -> ArgType {
		SignatureParser::new(JStr::from(s)).consume_type().expect("type")
	}

	#[test]
	fn d1_dedup_shares_names_keeps_objects() {
		let mut st = InfoStorage::new();
		let mut a = arg_type::object(&JStr::from("Lcom/x/A;"));
		let mut b = arg_type::object(&JStr::from("Lcom/x/A;"));
		assert_ne!(a.object_name_ptr(), b.object_name_ptr());
		let (ha, ta) = (a.java_hash(), a.to_jstring());
		st.dedup_arg_type(&mut a);
		st.dedup_arg_type(&mut b);
		assert_eq!(a.object_name_ptr(), b.object_name_ptr());
		assert!(!a.same(&b) && a == b);
		assert_eq!((a.java_hash(), a.to_jstring()), (ha, ta));

		// a type object with another reference keeps its own string (and stays the same object)
		let mut c = arg_type::object(&JStr::from("Lcom/x/A;"));
		let alias = c.clone();
		let p = c.object_name_ptr();
		st.dedup_arg_type(&mut c);
		assert_eq!(c.object_name_ptr(), p);
		assert!(c.same(&alias));

		// statics are shared objects: untouched
		let mut o = arg_type::object(&JStr::from("Ljava/lang/Object;"));
		assert!(o.same(&arg_type::OBJECT));
		st.dedup_arg_type(&mut o);
		assert!(o.same(&arg_type::OBJECT));
	}

	#[test]
	fn d1_dedup_nested_generic_types() {
		let mut st = InfoStorage::new();
		let mut a = arg_type::object(&JStr::from("Lcom/x/A;"));
		st.dedup_arg_type(&mut a);
		for s in [
			"Ljava/util/Map<Lcom/x/A;[Lcom/x/A;>;",
			"Ljava/util/List<+Lcom/x/A;>;",
			"Ljava/util/List<-[[Lcom/x/A;>;",
			"Lcom/x/Outer<Lcom/x/A;>.Inner<Lcom/x/A;>;",
			"TT;",
		] {
			let mut t = sig(s);
			let before = (t.to_jstring(), t.java_hash());
			let fresh = sig(s);
			st.dedup_arg_type(&mut t);
			assert_eq!((t.to_jstring(), t.java_hash()), before, "{s}");
			assert!(t == fresh, "{s}");
		}
		// the inner `com.x.A` of a parsed generic now shares the first copy
		let mut m = sig("Ljava/util/Map<Lcom/x/A;[Lcom/x/A;>;");
		st.dedup_arg_type(&mut m);
		let g = m.get_generic_types().expect("generics");
		assert_eq!(g[0].object_name_ptr(), a.object_name_ptr());
		assert_eq!(g[1].get_array_element().expect("array").object_name_ptr(), a.object_name_ptr());
	}
}

#[cfg(test)]
mod f2_tests {
	//! PORTING.md §34 F2: the ID-only tables give the object Java's `HashMap` lookups give: the
	//! first object for an equal key, a new one for a different key; `methods.put` replaces.
	#![allow(deprecated)]
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::info::{class_info, field_info, method_info};
	use crate::core::dex::instructions::args::arg_type;
	use crate::core::dex::nodes::root_node::RootNode;
	use crate::java::{JList, JStr};
	use crate::ir::{FieldInfoId, MethodInfoId};

	#[test]
	fn f2_tables_match_reference_map() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let mut fields: std::collections::HashMap<(String, String, String), FieldInfoId> = Default::default();
		let mut methods: std::collections::HashMap<(String, String), MethodInfoId> = Default::default();
		let types = ["I", "J", "Ljava/lang/String;", "[I", "Lcom/x/A;"];
		// 3000 lookups over 40 classes, 25 names, 5 types: many repeats, many collisions mod 2^k
		let mut x: u32 = 12345;
		for _ in 0..3000 {
			x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
			let cls = format!("Lcom/t/C{};", (x >> 8) % 40);
			let name = format!("n{}", (x >> 16) % 25);
			let t = types[((x >> 4) % 5) as usize];
			let ci = class_info::from_type_owned(&mut root, arg_type::object(&JStr::from(cls.as_str())));
			let f = field_info::from(&mut root, ci, JStr::from(name.as_str()), arg_type::parse_string(&JStr::from(t)));
			assert_eq!(*fields.entry((cls.clone(), name.clone(), t.to_string())).or_insert(f), f);
			let args: JList<_> = JList::from(vec![arg_type::parse_string(&JStr::from(t))]);
			let m = method_info::from_details(&mut root, ci, JStr::from(name.as_str()), args, arg_type::parse_string(&JStr::from("V")));
			assert_eq!(*methods.entry((cls, format!("{name}({t})"))).or_insert(m), m);
		}
		assert!(fields.len() > 1000 && methods.len() > 1000);
		let distinct_f: std::collections::HashSet<_> = fields.values().collect();
		let distinct_m: std::collections::HashSet<_> = methods.values().collect();
		assert_eq!((distinct_f.len(), distinct_m.len()), (fields.len(), methods.len()));

		let st = root.get_info_storage_mut();
		let (a, b) = (*methods.values().next().expect("m"), *methods.values().nth(1).expect("m"));
		assert_eq!(st.get_by_uniq_id(7), None);
		st.put_by_uniq_id(7, a);
		st.put_by_uniq_id(-7, b);
		assert_eq!((st.get_by_uniq_id(7), st.get_by_uniq_id(-7)), (Some(a), Some(b)));
		st.put_by_uniq_id(7, b);
		assert_eq!(st.get_by_uniq_id(7), Some(b));
	}
}
