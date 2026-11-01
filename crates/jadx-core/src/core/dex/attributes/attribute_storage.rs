// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttributeStorage.java

use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type::AType;
use crate::core::dex::attributes::attr_list::{AttrList, AttrListItem};
use crate::core::dex::attributes::attr_node::{AttrArena, AttrId};
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::java::{EnumSet, IdentityMap, JStr};

/// Storage for different attribute types:<br>
/// 1. Flags - boolean attribute (set or not)<br>
/// 2. Attributes - class instance ({@link IJadxAttribute}) associated with an attribute type
/// ({@link IJadxAttrType})<br>
///
/// Attribute objects live in the `AttrArena` of the node that owns this storage (root attribute
/// arena for Root/Package/Class/Method/Field, the `MethodBody` arena for body nodes); this storage
/// holds only their `AttrId`s, so copies alias the same attribute objects, as in Java.
pub struct AttributeStorage {
	flags: EnumSet<AFlag>,
	// JAVA-NONDET: IdentityHashMap; iteration (toString/getAttributeStrings) order varies in Java
	attributes: IdentityMap<AType, AttrId>,
}

impl AttributeStorage {
	pub fn from_list(arena: &AttrArena, list: &[AttrId]) -> AttributeStorage {
		let mut storage = AttributeStorage::new();
		storage.add_attrs(arena, list);
		storage
	}
}

// static initializer: checked at compile time instead of class-init time
const _: () = {
	let flags_count = AFlag::VALUES.len();
	if flags_count >= 64 {
		panic!("Try to reduce flags count to 64 for use one long in EnumSet, now >= 64");
	}
};

/// `EMPTY_ATTRIBUTES`: an unallocated empty map. `attributes` is empty only while it holds
/// this value (`write_attributes` resets it after every write), so `attributes == EMPTY_ATTRIBUTES`
/// is `attributes.is_empty()`.
fn empty_attributes() -> IdentityMap<AType, AttrId> {
	IdentityMap::new()
}

impl AttributeStorage {
	pub fn new() -> AttributeStorage {
		AttributeStorage {
			flags: EnumSet::none_of(),
			attributes: empty_attributes(),
		}
	}

	/// `add(AFlag flag)`
	pub fn add(&mut self, flag: AFlag) {
		self.flags.insert(flag);
	}

	/// `add(IJadxAttribute attr)`
	pub fn add_attr(&mut self, arena: &AttrArena, attr: AttrId) {
		self.write_attributes(|map| {
			map.insert(arena.get(attr).get_attr_type(), attr);
		});
	}

	/// `add(List<IJadxAttribute> list)`
	pub fn add_attrs(&mut self, arena: &AttrArena, list: &[AttrId]) {
		self.write_attributes(|map| {
			list.iter().for_each(|attr| {
				map.insert(arena.get(*attr).get_attr_type(), *attr);
			})
		});
	}

	/// `<T> add(IJadxAttrType<AttrList<T>> type, T obj)`
	pub fn add_list_item<T: AttrListItem>(&mut self, arena: &mut AttrArena, type_: AType, obj: T) {
		let list: Option<AttrId> = self.get(type_);
		if let Some(list) = list {
			T::as_attr_list_mut(arena.get_mut(list))
				.expect("ClassCastException")
				.get_list_mut()
				.push(obj);
		} else {
			let attr = arena.alloc(T::into_attr(AttrList::new(type_, list_utils::mutable_list_of(obj))));
			self.add_attr(arena, attr);
		}
	}

	/// `<T> addAttrList(IJadxAttrType<AttrList<T>> type, List<T> attrList)`
	pub fn add_attr_list<T: AttrListItem>(&mut self, arena: &mut AttrArena, type_: AType, attr_list: Vec<T>) {
		let list: Option<AttrId> = self.get(type_);
		if let Some(list) = list {
			T::as_attr_list_mut(arena.get_mut(list))
				.expect("ClassCastException")
				.get_list_mut()
				.extend(attr_list);
		} else {
			let attr = arena.alloc(T::into_attr(AttrList::new(type_, attr_list)));
			self.add_attr(arena, attr);
		}
	}

	pub fn add_all(&mut self, other_list: &AttributeStorage) {
		self.flags.insert_all(&other_list.flags);
		if !other_list.attributes.is_empty() {
			self.write_attributes(|m| m.put_all(&other_list.attributes));
		}
	}

	/// `contains(AFlag flag)`
	pub fn contains(&self, flag: AFlag) -> bool {
		self.flags.contains(flag)
	}

	/// `<T extends IJadxAttribute> contains(IJadxAttrType<T> type)`
	pub fn contains_type(&self, type_: AType) -> bool {
		self.attributes.contains_key(&type_)
	}

	/// `<T extends IJadxAttribute> T get(IJadxAttrType<T> type)`: returns the attribute's id in
	/// the owning node's arena; the `(T)` cast is done by the caller on the arena entry.
	pub fn get(&self, type_: AType) -> Option<AttrId> {
		self.attributes.get(&type_).copied()
	}

	pub fn get_annotation<'a>(&self, arena: &'a AttrArena, cls: &JStr) -> Option<&'a IAnnotation> {
		let a_list: Option<&'a AnnotationsAttr> = self
			.get(AType::ANNOTATION_LIST)
			.map(|id| arena.get(id).as_annotations_attr().expect("ClassCastException"));
		match a_list {
			None => None,
			Some(a_list) => a_list.get(cls),
		}
	}

	/// `<T> List<T> getAll(IJadxAttrType<AttrList<T>> type)`: unmodifiable view
	pub fn get_all<'a, T: AttrListItem>(&self, arena: &'a AttrArena, type_: AType) -> &'a [T] {
		let attr_list: Option<&'a AttrList<T>> = self
			.get(type_)
			.map(|id| T::as_attr_list(arena.get(id)).expect("ClassCastException"));
		match attr_list {
			None => &[],
			Some(attr_list) => attr_list.get_list().as_slice(),
		}
	}

	/// `remove(AFlag flag)`
	pub fn remove(&mut self, flag: AFlag) {
		self.flags.remove(flag);
	}

	pub fn clear_flags(&mut self) {
		self.flags.clear();
	}

	/// `<T extends IJadxAttribute> remove(IJadxAttrType<T> type)`
	pub fn remove_type(&mut self, type_: AType) {
		if !self.attributes.is_empty() {
			self.write_attributes(|map| {
				map.remove(&type_);
			});
		}
	}

	/// `remove(IJadxAttribute attr)`
	pub fn remove_attr(&mut self, arena: &AttrArena, attr: AttrId) {
		if !self.attributes.is_empty() {
			self.write_attributes(|map| {
				let type_: AType = arena.get(attr).get_attr_type();
				let a: Option<AttrId> = map.get(&type_).copied();
				if a == Some(attr) {
					map.remove(&type_);
				}
			});
		}
	}

	fn write_attributes(&mut self, map_consumer: impl FnOnce(&mut IdentityMap<AType, AttrId>)) {
		// synchronized (this): exclusive access is guaranteed by `&mut self`
		if self.attributes.is_empty() {
			self.attributes = IdentityMap::with_capacity(2); // only 1 or 2 attributes added in most cases
		}
		map_consumer(&mut self.attributes);
		if self.attributes.is_empty() {
			self.attributes = empty_attributes();
		}
	}

	pub fn unload_attributes(&mut self, arena: &AttrArena) {
		if self.attributes.is_empty() {
			return;
		}
		self.write_attributes(|map| map.retain(|_, value| arena.get(*value).keep_loaded()));
	}

	pub fn get_attribute_strings(&self, arena: &AttrArena) -> Vec<JStr> {
		let size = self.flags.len() + self.attributes.len();
		if size == 0 {
			return Vec::new();
		}
		let mut list: Vec<JStr> = Vec::with_capacity(size);
		for a in self.flags.iter() {
			list.push(JStr::from(a.to_string().as_str()));
		}
		// JAVA-NONDET: IdentityHashMap values() iteration order
		for a in self.attributes.values() {
			list.push(arena.get(*a).to_attr_string());
		}
		list
	}

	pub fn is_empty(&self) -> bool {
		self.flags.is_empty() && self.attributes.is_empty()
	}

	/// `toString()`: needs the owning arena, so not a `Display` impl
	pub fn to_string(&self, arena: &AttrArena) -> JStr {
		let mut list = self.get_attribute_strings(arena);
		if list.is_empty() {
			return JStr::from("");
		}
		list.sort_by(|a, b| a.java_cmp(b));
		JStr::concat(&[&JStr::from("A["), &utils::list_to_string(&list), &JStr::from("]")])
	}
}
