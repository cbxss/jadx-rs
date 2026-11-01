// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttributeStorage.java

//! Storage for different attribute types:
//! 1. Flags - boolean attribute (set or not)
//! 2. Attributes - class instance (`IJadxAttribute`) associated with an attribute type
//!    (`IJadxAttrType`)
//!
//! Value class (TYPES.tsv scope `value`): methods take `&self` / `&mut self`.
//! Fields per OWNERSHIP.tsv: `flags: EnumSet<AFlag>`,
//! `attributes: IdentityMap<AttrTypeKey, AttrRef<dyn IJadxAttribute>>` (the attribute trait is the
//! port of the Java interface `IJadxAttribute`).
//!
//! Subclass `EmptyAttrStorage` (PORTING.md resolved question 5): a kind variant on this value
//! (`AttributeStorageKind::EmptyAttrStorage`, read as the `kind` field); the methods it overrides
//! `match` on the kind and delegate to the `EmptyAttrStorage::*` associated functions.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::empty_attr_storage::EmptyAttrStorage;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, Shared};
use crate::java::util::{EnumSet, IdentityMap};
use crate::java::{JList, JStr, JStrBuilder};

/// Runtime class of an `AttributeStorage` value (Java: `AttributeStorage` or its final subclass
/// `EmptyAttrStorage`, whose only instance is `EmptyAttrStorage.INSTANCE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeStorageKind {
	AttributeStorage,
	EmptyAttrStorage,
}

/// Java `public class AttributeStorage`.
pub struct AttributeStorage {
	/// Runtime class (resolved question 5: `storage == EmptyAttrStorage.INSTANCE` →
	/// `matches!(storage.kind, AttributeStorageKind::EmptyAttrStorage)`).
	pub(crate) kind: AttributeStorageKind,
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
		AttributeStorage::new_kind(AttributeStorageKind::AttributeStorage)
	}

	/// Java `AttributeStorage()` run as the superclass constructor of a subclass (`kind`):
	/// `EmptyAttrStorage()` → `new_kind(AttributeStorageKind::EmptyAttrStorage)`.
	pub fn new_kind(kind: AttributeStorageKind) -> AttributeStorage {
		LazyLock::force(&FLAGS_COUNT_CHECK);
		AttributeStorage {
			kind,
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
	pub fn add_i_jadx_attr_type_t<T: 'static>(&mut self, type_: &AttrTypeKey, obj: T) {
		let list: Option<AttrRef<AttrList<T>>> = self.get::<AttrList<T>>(type_);
		if let Some(list) = list {
			list.get().get_list_mut().add(obj);
		} else {
			let new_list: AttrRef<AttrList<T>> = Shared::new(AttrList::new_i_jadx_attr_type_list(
				type_.clone(),
				list_utils::mutable_list_of_t(obj),
			));
			self.add_i_jadx_attribute(new_list.upcast(|a| a as _));
		}
	}

	/// Java `public <T> void addAttrList(IJadxAttrType<AttrList<T>> type, List<T> attrList)`.
	pub fn add_attr_list<T: 'static>(&mut self, type_: &AttrTypeKey, attr_list: JList<T>) {
		let list: Option<AttrRef<AttrList<T>>> = self.get::<AttrList<T>>(type_);
		if let Some(list) = list {
			// Java: list.getList().addAll(attrList) — moves the caller's elements (no copy, no bound
			// on T). The source may be an unmodifiable list (MethodGen passes getAll's view), so
			// draining it through its own mutators would throw UOE where Java doesn't.
			let _ = (&list, &attr_list);
			todo!("needs crate::java::JList: owned IntoIterator / into_items() to move the elements of a (possibly unmodifiable) JList<T> into add_all without a T: Clone bound");
		} else {
			// Java stores the caller's list by reference; ownership is taken (PORTING.md).
			let new_list: AttrRef<AttrList<T>> =
				Shared::new(AttrList::new_i_jadx_attr_type_list(type_.clone(), attr_list));
			self.add_i_jadx_attribute(new_list.upcast(|a| a as _));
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
	pub fn contains_a_flag(&self, flag: AFlag) -> bool {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::contains_a_flag(self, flag),
			AttributeStorageKind::AttributeStorage => self.flags.contains(flag),
		}
	}

	/// Java `public <T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`.
	pub fn contains_i_jadx_attr_type(&self, type_: &AttrTypeKey) -> bool {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::contains_i_jadx_attr_type(self, type_),
			AttributeStorageKind::AttributeStorage => self.attributes.contains_key(type_),
		}
	}

	/// Java `public <T extends IJadxAttribute> T get(IJadxAttrType<T> type)` (unchecked cast).
	/// Java's erased `(T)` cast fails only later, at the caller's use (and never for an `AttrList<T>`
	/// element-type mismatch); here a mismatched type panics earlier, inside `get` itself, at the
	/// downcast. The downcast locks the attribute: callers must not hold that attribute's guard
	/// while calling `get` / `add_i_jadx_attr_type_t` / `add_attr_list` / `get_all` (deadlock where
	/// Java works). If the early panic ever triggers in tests, record it in DIVERGENCES.md.
	pub fn get<T: 'static>(&self, type_: &AttrTypeKey) -> Option<AttrRef<T>> {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::get::<T>(self, type_),
			AttributeStorageKind::AttributeStorage => self.attributes.get(type_).map(|attr| {
				attr.downcast::<T>(|a| a)
					.expect("ClassCastException: attribute is not of the requested type")
			}),
		}
	}

	/// Java `public IAnnotation getAnnotation(String cls)`.
	/// `IAnnotation` is an identity interface (TYPES.tsv): the shared handle `AnnotationsAttr.get`
	/// returns is passed through (same object).
	pub fn get_annotation(&self, cls: &JStr) -> Option<Shared<dyn IAnnotation>> {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::get_annotation(self, cls),
			AttributeStorageKind::AttributeStorage => {
				let a_list: Option<AttrRef<AnnotationsAttr>> =
					self.get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST);
				match a_list {
					None => None,
					Some(a_list) => a_list.get().get(cls),
				}
			}
		}
	}

	/// Java `public <T> List<T> getAll(IJadxAttrType<AttrList<T>> type)`.
	///
	/// PORTING.md resolved question 6: Java returns an unmodifiable live view of the list inside the
	/// shared `AttrList`, so this returns the handle (`None` for Java's `Collections.emptyList()`);
	/// callers read via `get().get_list()` and don't mutate through it.
	pub fn get_all<T: 'static>(&self, type_: &AttrTypeKey) -> Option<AttrRef<AttrList<T>>> {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::get_all::<T>(self, type_),
			AttributeStorageKind::AttributeStorage => {
				let attr_list: Option<AttrRef<AttrList<T>>> = self.get::<AttrList<T>>(type_);
				match attr_list {
					None => None,
					// Java: Collections.unmodifiableList(attrList.getList())
					Some(attr_list) => Some(attr_list),
				}
			}
		}
	}

	/// Java `public void remove(AFlag flag)`.
	pub fn remove_a_flag(&mut self, flag: AFlag) {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::remove_a_flag(self, flag),
			AttributeStorageKind::AttributeStorage => {
				self.flags.remove(flag);
			}
		}
	}

	/// Java `public void clearFlags()`.
	pub fn clear_flags(&mut self) {
		self.flags.clear();
	}

	/// Java `public <T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`.
	pub fn remove_i_jadx_attr_type(&mut self, type_: &AttrTypeKey) {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::remove_i_jadx_attr_type(self, type_),
			AttributeStorageKind::AttributeStorage => {
				if !self.attributes.is_empty() {
					self.write_attributes(|map| {
						// Java Map.remove; shift_remove keeps the remaining insertion order.
						map.shift_remove(type_);
					});
				}
			}
		}
	}

	/// Java `public void remove(IJadxAttribute attr)`.
	pub fn remove_i_jadx_attribute(&mut self, attr: &AttrRef<dyn IJadxAttribute>) {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::remove_i_jadx_attribute(self, attr),
			AttributeStorageKind::AttributeStorage => {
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
	/// Takes `cx`: attribute strings render body-scope objects (LOOP, PHI_LIST, EDGE_INSN).
	pub fn get_attribute_strings(&self, cx: &Ctx<'_>) -> JList<JStr> {
		if self.kind == AttributeStorageKind::EmptyAttrStorage {
			return EmptyAttrStorage::get_attribute_strings(self);
		}
		let size: usize = self.flags.len() + self.attributes.len();
		if size == 0 {
			return JList::empty_list();
		}
		let mut list: JList<JStr> = JList::with_capacity(size);
		for a in self.flags.iter() {
			list.add(a.to_jstring());
		}
		// JAVA-NONDET: IdentityHashMap value order varies per JVM run; IdentityMap iterates in
		// insertion order (DIVERGENCES.md). toString() sorts the result.
		// The IJadxAttribute trait lives in jadx-input-api, which cannot name crate::ir::context::Ctx,
		// so `toAttrString()` is called without cx (implementors that need IR todo! on it).
		let _ = cx;
		for a in self.attributes.values() {
			list.add(a.get().to_attr_string());
		}
		list
	}

	/// Java `public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		match self.kind {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::is_empty(self),
			AttributeStorageKind::AttributeStorage => {
				self.flags.is_empty() && self.attributes.is_empty()
			}
		}
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		if self.kind == AttributeStorageKind::EmptyAttrStorage {
			return EmptyAttrStorage::to_jstring(self);
		}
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
