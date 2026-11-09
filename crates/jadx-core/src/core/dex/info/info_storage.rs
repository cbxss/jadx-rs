// Ported from jadx-core/src/main/java/jadx/core/dex/info/InfoStorage.java

use crate::core::dex::info::package_info::PackageInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::ir::{ClassInfoId, FieldInfoId, MethodInfoId};
use crate::java::util::HashMap;
use crate::java::{JStr, JavaHash};

pub struct InfoStorage {
	classes: HashMap<ArgType, ClassInfoId>,
	// Java equals/hashCode on arena objects use their immutable key data, not their IDs.
	fields: HashMap<FieldInfoKey, FieldInfoId>,
	// use only one MethodInfo instance
	unique_methods: HashMap<MethodInfoKey, MethodInfoId>,
	// can contain same method with different ids (from different files)
	methods: HashMap<i32, MethodInfoId>,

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
			fields: HashMap::new(),
			unique_methods: HashMap::new(),
			methods: HashMap::new(),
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
		self.methods.get(&id).copied()
	}

	pub fn put_by_uniq_id(&mut self, id: i32, mth: MethodInfoId) {
		// JAVA: synchronized(methods)
		self.methods.insert(id, mth);
	}

	/// The lookup half of Java `putMethod(newMth)`: `method_info::from_details` looks up by
	/// content first and allocates the arena slot only on a miss (PORTING.md 22f item 2).
	pub(crate) fn find_method(&self, key: &MethodInfoKey) -> Option<MethodInfoId> {
		// JAVA: synchronized(uniqueMethods)
		self.unique_methods.get(key).copied()
	}

	pub(crate) fn put_method(&mut self, new_mth: MethodInfoId, key: MethodInfoKey) -> MethodInfoId {
		// JAVA: synchronized(uniqueMethods)
		let prev = self.unique_methods.get(&key).copied();
		if let Some(prev) = prev {
			return prev;
		}
		self.unique_methods.insert(key, new_mth);
		new_mth
	}

	/// Java `getField(field)` split in two: the lookup half. `field_info::from`/`from_ref`
	/// look up by content first and allocate the arena slot only on a miss (PORTING.md 22f
	/// item 1), so a hit leaves no throwaway `FieldInfo` slot; the result is the same object.
	pub(crate) fn find_field(&self, key: &FieldInfoKey) -> Option<FieldInfoId> {
		// JAVA: synchronized(fields)
		self.fields.get(key).copied()
	}

	/// The insert half of Java `getField(field)`, called only after `find_field` missed.
	pub(crate) fn put_field(&mut self, field: FieldInfoId, key: FieldInfoKey) -> FieldInfoId {
		// JAVA: synchronized(fields)
		self.fields.insert(key, field);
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
