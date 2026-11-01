// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttributeStorage.java

//! Storage for different attribute types:
//! 1. Flags - boolean attribute (set or not)
//! 2. Attributes - class instance (`IJadxAttribute`) associated with an attribute type
//!    (`IJadxAttrType`)
//!
//! Value class (TYPES.tsv scope `value`): methods take `&self` / `&mut self`.
//! Fields per OWNERSHIP.tsv: `flags: EnumSet<AFlag>`,
//! `attributes: IdentityMap<AttrTypeKey, AttrRef<dyn Attr>>` (the attribute trait is the port of
//! the Java interface `IJadxAttribute`).

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::AttrRef;
use crate::java::util::{EnumSet, IdentityMap};
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public class AttributeStorage`.
pub struct AttributeStorage {
	flags: EnumSet<AFlag>,
	attributes: IdentityMap<AttrTypeKey, AttrRef<dyn IJadxAttribute>>,
}

/// Java `public static AttributeStorage fromList(List<IJadxAttribute> list)`.
pub fn from_list(list: &[AttrRef<dyn IJadxAttribute>]) -> AttributeStorage {
	let mut storage = AttributeStorage::new();
	storage.add_list(list);
	storage
}

/// Java `static { ... }` initializer: the check runs at first use (first `AttributeStorage`
/// construction) with Java's message.
static FLAGS_COUNT_CHECK: LazyLock<()> = LazyLock::new(|| {
	let flags_count: i32 = AFlag::VALUES.len() as i32;
	if flags_count >= 64 {
		crate::jthrow!(
			JADX_RUNTIME_EXCEPTION,
			"Try to reduce flags count to 64 for use one long in EnumSet, now {}",
			flags_count
		);
	}
});

// Java `private static final Map<IJadxAttrType<?>, IJadxAttribute> EMPTY_ATTRIBUTES =
// Collections.emptyMap();` — the shared immutable empty map. In Rust every empty `IdentityMap` is
// equivalent: Java only ever compares `attributes == EMPTY_ATTRIBUTES`, and `attributes` is reset
// to `EMPTY_ATTRIBUTES` whenever it becomes empty, so "is EMPTY_ATTRIBUTES" == "is empty".

impl AttributeStorage {
	/// Java `public AttributeStorage()`.
	pub fn new() -> AttributeStorage {
		LazyLock::force(&FLAGS_COUNT_CHECK);
		AttributeStorage {
			flags: EnumSet::none_of(),
			// attributes = EMPTY_ATTRIBUTES
			attributes: IdentityMap::default(),
		}
	}

	/// Java `public void add(AFlag flag)`.
	pub fn add_a_flag(&mut self, flag: AFlag) {
		self.flags.add(flag);
	}

	/// Java `public void add(IJadxAttribute attr)`.
	pub fn add_i_jadx_attribute(&mut self, attr: AttrRef<dyn IJadxAttribute>) {
		self.write_attributes(|map| {
			let key = attr.get().get_attr_type();
			map.insert(key, attr);
		});
	}

	/// Java `public void add(List<IJadxAttribute> list)`.
	pub fn add_list(&mut self, list: &[AttrRef<dyn IJadxAttribute>]) {
		self.write_attributes(|map| {
			for attr in list.iter() {
				let key = attr.get().get_attr_type();
				map.insert(key, attr.clone());
			}
		});
	}

	/// Java `public <T> void add(IJadxAttrType<AttrList<T>> type, T obj)`.
	pub fn add_i_jadx_attr_type_t<T: Clone + 'static>(&mut self, type_: &AttrTypeKey, obj: T) {
		let list: Option<AttrRef<AttrList<T>>> = self.get::<AttrList<T>>(Some(type_));
		if let Some(list) = list {
			list.get().get_list_mut().add(obj);
		} else {
			let new_list: AttrList<T> = AttrList::new_i_jadx_attr_type_list(
				type_.clone(),
				list_utils::mutable_list_of_t(obj),
			);
			let _ = new_list;
			self.add_i_jadx_attribute(todo!(
				"needs crate::ir::Shared: construct AttrRef<dyn IJadxAttribute> from AttrList<T> (unsized coercion of Shared)"
			));
		}
	}

	/// Java `public <T> void addAttrList(IJadxAttrType<AttrList<T>> type, List<T> attrList)`.
	pub fn add_attr_list<T: Clone + 'static>(&mut self, type_: &AttrTypeKey, attr_list: JList<T>) {
		let list: Option<AttrRef<AttrList<T>>> = self.get::<AttrList<T>>(Some(type_));
		if let Some(list) = list {
			list.get().get_list_mut().add_all(attr_list.iter().cloned());
		} else {
			// Java stores the caller's list by reference; ownership is taken (PORTING.md).
			let new_list: AttrList<T> = AttrList::new_i_jadx_attr_type_list(type_.clone(), attr_list);
			let _ = new_list;
			self.add_i_jadx_attribute(todo!(
				"needs crate::ir::Shared: construct AttrRef<dyn IJadxAttribute> from AttrList<T> (unsized coercion of Shared)"
			));
		}
	}

	/// Java `public void addAll(AttributeStorage otherList)`.
	pub fn add_all(&mut self, other_list: &AttributeStorage) {
		self.flags.add_all(&other_list.flags);
		if !other_list.attributes.is_empty() {
			self.write_attributes(|m| {
				// Java: m.putAll(otherList.attributes) — copies the handles (attribute aliasing).
				for (k, v) in other_list.attributes.iter() {
					m.insert(k.clone(), v.clone());
				}
			});
		}
	}

	/// Java `public boolean contains(AFlag flag)`.
	pub fn contains_a_flag(&self, flag: Option<AFlag>) -> bool {
		flag.is_some_and(|flag| self.flags.contains(flag))
	}

	/// Java `public <T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`.
	pub fn contains_i_jadx_attr_type(&self, type_: Option<&AttrTypeKey>) -> bool {
		match type_ {
			Some(type_) => self.attributes.contains_key(type_),
			None if self.attributes.is_empty() => false,
			None => todo!(
				"AttributeStorage.java:94: needs crate::java nullable attribute-key contract: IdentityHashMap accepts null keys, but OWNERSHIP.tsv attributes and IJadxAttribute.getAttrType use non-null AttrTypeKey"
			),
		}
	}

	/// Java `public <T extends IJadxAttribute> T get(IJadxAttrType<T> type)` (unchecked cast).
	pub fn get<T: 'static>(&self, type_: Option<&AttrTypeKey>) -> Option<AttrRef<T>> {
		let attr = match type_ {
			Some(type_) => self.attributes.get(type_),
			None if self.attributes.is_empty() => None,
			None => todo!(
				"AttributeStorage.java:99: needs crate::java nullable attribute-key contract: preserve null keys returned by IJadxAttribute.getAttrType without a sentinel"
			),
		};
		match attr {
			None => None,
			Some(_attr) => todo!(
				"needs crate::ir::Shared: downcast AttrRef<dyn IJadxAttribute> -> AttrRef<T> (Java unchecked cast (T))"
			),
		}
	}

	/// Java `public IAnnotation getAnnotation(String cls)`.
	pub fn get_annotation(&self, cls: &JStr) -> Option<IAnnotation> {
		let a_list: Option<AttrRef<AnnotationsAttr>> =
			self.get::<AnnotationsAttr>(Some(&jadx_attr_type::ANNOTATION_LIST));
		match a_list {
			None => None,
			Some(a_list) => a_list.get().get(cls),
		}
	}

	/// Java `public <T> List<T> getAll(IJadxAttrType<AttrList<T>> type)`.
	///
	/// Java returns an unmodifiable live view, not a snapshot. The shared core needs a read-only
	/// view retaining the AttrRef and re-reading its list under short-lived guards.
	pub fn get_all<T: Clone + 'static>(&self, type_: Option<&AttrTypeKey>) -> &[T] {
		let attr_list: Option<AttrRef<AttrList<T>>> = self.get::<AttrList<T>>(type_);
		match attr_list {
			None => &[],
			Some(_attr_list) => todo!(
				"AttributeStorage.java:112: needs crate::java read-only live list view retaining AttrRef<AttrList<T>> and re-reading through short-lived Shared guards; a borrowed slice cannot outlive the guard"
			),
		}
	}

	/// Java `public void remove(AFlag flag)`.
	pub fn remove_a_flag(&mut self, flag: Option<AFlag>) {
		if let Some(flag) = flag {
			self.flags.remove(flag);
		}
	}

	/// Java `public void clearFlags()`.
	pub fn clear_flags(&mut self) {
		self.flags.clear();
	}

	/// Java `public <T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`.
	pub fn remove_i_jadx_attr_type(&mut self, type_: Option<&AttrTypeKey>) {
		if !self.attributes.is_empty() {
			self.write_attributes(|map| {
				match type_ {
					Some(type_) => {
						// Java Map.remove; shift_remove keeps the remaining insertion order.
						map.shift_remove(type_);
					}
					None => todo!(
						"AttributeStorage.java:125: needs crate::java nullable attribute-key contract: remove the null-key entry if present, otherwise leave the map unchanged"
					),
				}
			});
		}
	}

	/// Java `public void remove(IJadxAttribute attr)`.
	pub fn remove_i_jadx_attribute(&mut self, attr: &AttrRef<dyn IJadxAttribute>) {
		if !self.attributes.is_empty() {
			self.write_attributes(|map| {
				let type_: AttrTypeKey = attr.get().get_attr_type();
				let a: Option<&AttrRef<dyn IJadxAttribute>> = map.get(&type_);
				// Java: a == attr (identity; a null `a` never equals non-null `attr`)
				if a.is_some_and(|a| a.ptr_eq(attr)) {
					map.shift_remove(&type_);
				}
			});
		}
	}

	/// Java `private void writeAttributes(Consumer<Map<IJadxAttrType<?>, IJadxAttribute>> mapConsumer)`.
	fn write_attributes(
		&mut self,
		map_consumer: impl FnOnce(&mut IdentityMap<AttrTypeKey, AttrRef<dyn IJadxAttribute>>),
	) {
		// JAVA: synchronized(this)
		// Java: attributes == EMPTY_ATTRIBUTES (equivalent to "is empty", see EMPTY_ATTRIBUTES above)
		if self.attributes.is_empty() {
			self.attributes = IdentityMap::with_capacity(2); // only 1 or 2 attributes added in most cases
		}
		map_consumer(&mut self.attributes);
		if self.attributes.is_empty() {
			// attributes = EMPTY_ATTRIBUTES
			self.attributes = IdentityMap::default();
		}
	}

	/// Java `public void unloadAttributes()`.
	pub fn unload_attributes(&mut self) {
		if self.attributes.is_empty() {
			return;
		}
		self.write_attributes(|map| {
			// Java: map.entrySet().removeIf(entry -> !entry.getValue().keepLoaded())
			map.retain(|_, v| v.get().keep_loaded()); // keep entries that are not removed
		});
	}

	/// Java `public List<String> getAttributeStrings()`.
	/// Attribute text can read body/unit objects, so rendering needs Ctx even for this value class.
	pub fn get_attribute_strings(&self, _cx: &Ctx<'_>) -> JList<JStr> {
		let size: usize = self.flags.len() + self.attributes.len();
		if size == 0 {
			// Java: Collections.emptyList()
			return JList::new();
		}
		let mut list: JList<JStr> = JList::with_capacity(size);
		for a in self.flags.iter() {
			list.add(a.to_jstring());
		}
		// JAVA-NONDET: IdentityHashMap value order varies per JVM run; IdentityMap iterates in
		// insertion order (DIVERGENCES.md). toString() sorts the result.
		for _a in self.attributes.values() {
			list.add(todo!(
				"AttributeStorage.java:170: needs crate::java context-aware IJadxAttribute.toAttrString dispatch receiving crate::ir::context::Ctx after type erasure; the input-api interface cannot depend on core Ctx"
			));
		}
		list
	}

	/// Java `public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.flags.is_empty() && self.attributes.is_empty()
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut list: JList<JStr> = self.get_attribute_strings(cx);
		if list.is_empty() {
			return JStr::from("");
		}
		list.sort_by(|a, b| a.java_cmp(b));
		let mut sb = JStrBuilder::new();
		sb.append_str("A[");
		sb.append(&utils::list_to_string_iterable(&list));
		sb.append_char(']' as u16);
		sb.build()
	}
}
