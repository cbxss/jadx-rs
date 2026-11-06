// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttributeStorage.java

//! Storage for different attribute types:
//! 1. Flags - boolean attribute (set or not)
//! 2. Attributes - class instance (`IJadxAttribute`) associated with an attribute type
//!    (`IJadxAttrType`)
//!
//! Value class (TYPES.tsv scope `value`): methods take `&self` / `&mut self`.
//! Fields per OWNERSHIP.tsv: `flags: EnumSet<AFlag>`,
//! `attributes: IdentityMap<AttrTypeKey, AttrRef<dyn Attr>>` (`crate::ir::context::Attr`: every
//! attribute, core or input-API, as one erased core trait over `IJadxAttribute`). PORTING.md §21:
//! the map is stored as an insertion-ordered `ThinVec<(AttrTypeKey, AttrRef<dyn Attr>)>` searched
//! linearly (see the field comment for the measured bound).
//!
//! Subclass `EmptyAttrStorage` (PORTING.md resolved question 5): a kind variant on this value
//! (`AttributeStorageKind::EmptyAttrStorage`, read as the `kind` field); the methods it overrides
//! `match` on the kind and delegate to the `EmptyAttrStorage::*` associated functions.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
// supertrait of `Attr` (in scope for `get_attr_type` / `keep_loaded` on `dyn Attr`); `from_input_attr`
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_attr::AnnotationDefaultAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_class_attr::AnnotationDefaultClassAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr::AnnotationMethodParamsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::exceptions_attr::ExceptionsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::inner_classes_attr::InnerClassesAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::method_parameters_attr::MethodParametersAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::signature_attr::SignatureAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::empty_attr_storage::EmptyAttrStorage;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, Shared};
use crate::java::thin_vec::ThinVec;
use crate::java::util::{EnumSet, JavaEnum};
use crate::java::{JList, JStr, JStrBuilder};

// PORTING.md shared-core table: input-API attribute types (the concrete `IJadxAttribute`
// implementors in jadx-input-api, TYPES.tsv) join the core `Attr` trait here; their text has no IR,
// so `to_attr_string_cx` is the cx-free `toAttrString()`. `PinnedAttribute` is abstract.
// (`JavaObject` comes from each type's `java_object!` line in jadx-input-api.)
macro_rules! input_attrs {
	($($t:ty),* $(,)?) => {$(
		impl Attr for $t {
			fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
			fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
				// Java toAttrString()
				self.to_attr_string()
			}
		}
	)*};
}
input_attrs!(
	EncodedValue,
	AnnotationDefaultAttr,
	AnnotationDefaultClassAttr,
	AnnotationMethodParamsAttr,
	AnnotationsAttr,
	ExceptionsAttr,
	InnerClassesAttr,
	MethodParametersAttr,
	SignatureAttr,
	SourceFileAttr,
);

/// Bridge for `addAttrs(x.getAttributes())` (ClassNode/MethodNode/FieldNode): the input API hands
/// out `AttrRef<dyn IJadxAttribute>`, and `Attr` is the subtrait, so the same object is re-viewed
/// as `dyn Attr` by trying each input-API implementor above (same object, `ptr_eq` holds).
/// Java needs no conversion; an object of any other class is Java's `ClassCastException`.
/// `Shared::downcast` checks the recorded `TypeId` and never calls its `as_any` closure;
/// `IJadxAttribute` has no `Any` supertrait, so the closure is a never-called stub.
pub fn from_input_attr(a: AttrRef<dyn IJadxAttribute>) -> AttrRef<dyn Attr> {
	macro_rules! try_types {
		($($t:ty),* $(,)?) => {$(
			if let Some(c) = a.downcast::<$t>(|_| {
				unreachable!("Shared::downcast does not call as_any")
			}) {
				return c.upcast(|c| c as _);
			}
		)*};
	}
	try_types!(
		EncodedValue,
		AnnotationDefaultAttr,
		AnnotationDefaultClassAttr,
		AnnotationMethodParamsAttr,
		AnnotationsAttr,
		ExceptionsAttr,
		InnerClassesAttr,
		MethodParametersAttr,
		SignatureAttr,
		SourceFileAttr,
	);
	panic!("ClassCastException: input attribute is not a known IJadxAttribute implementor")
}

/// Runtime class of an `AttributeStorage` value (Java: `AttributeStorage` or its final subclass
/// `EmptyAttrStorage`, whose only instance is `EmptyAttrStorage.INSTANCE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeStorageKind {
	AttributeStorage,
	EmptyAttrStorage,
}

/// Bit 63 of `AttributeStorage::flags`: the runtime class is `EmptyAttrStorage` (PORTING.md 25 L2).
/// `AFlag` has fewer than 64 constants (Java's static check below), so bit 63 is never a flag.
const EMPTY_KIND_BIT: u64 = 1 << 63;

/// Java `public class AttributeStorage`.
///
/// Layout (not Java, PORTING.md 25 L2): 16 B. The runtime class (resolved question 5:
/// `storage == EmptyAttrStorage.INSTANCE` → `matches!(storage.kind(),
/// AttributeStorageKind::EmptyAttrStorage)`) is bit 63 of the flag word, and `attributes` is a
/// thin vector (null when empty).
pub struct AttributeStorage {
	/// Java `EnumSet<AFlag> flags` bits 0-62 (`EnumSet` bit word), plus `EMPTY_KIND_BIT`.
	flags: u64,
	/// Java `IdentityHashMap<IJadxAttrType<?>, IJadxAttribute>` as `(key, value)` pairs, at most one
	/// pair per key (`AttrTypeKey` `==` is Java's identity `==`).
	// order: insertion order (put of a present key keeps its position, remove keeps the order of
	// the rest); iterated only by addAll (into another storage), unloadAttributes (removeIf) and
	// getAttributeStrings (JAVA-NONDET in Java, sorted by toString).
	// PORTING.md §21 linear-scan bound, measured on the unmodified build (oreo / AuroraStore /
	// antennapod): peak 11 / 10 / 9 entries per storage, ~90% of writes leave 0-2 entries;
	// get 5.9M / 22.0M / 15.3M and contains 3.2M / 17.7M / 10.2M calls, ~65% of them on storages
	// with 0-1 entries, and ~70% of hits at position 0.
	attributes: ThinVec<(AttrTypeKey, AttrRef<dyn Attr>)>,
}

const _: () = assert!(std::mem::size_of::<AttributeStorage>() == 16);

/// Java `Map.put` on `attributes`: replaces the value of a present key in place (its position is
/// kept), otherwise appends.
fn put_attr(map: &mut ThinVec<(AttrTypeKey, AttrRef<dyn Attr>)>, key: AttrTypeKey, attr: AttrRef<dyn Attr>) {
	match map.iter_mut().find(|(k, _)| *k == key) {
		Some(entry) => entry.1 = attr,
		None => map.push((key, attr)),
	}
}

/// Java `Map.get` on `attributes`.
fn get_attr<'a>(map: &'a [(AttrTypeKey, AttrRef<dyn Attr>)], key: &AttrTypeKey) -> Option<&'a AttrRef<dyn Attr>> {
	map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// Java `Map.remove` on `attributes` (the rest keep their order).
fn remove_attr(map: &mut ThinVec<(AttrTypeKey, AttrRef<dyn Attr>)>, key: &AttrTypeKey) {
	if let Some(i) = map.iter().position(|(k, _)| k == key) {
		map.remove(i);
	}
}

/// Java `public static AttributeStorage fromList(List<IJadxAttribute> list)`.
pub fn from_list(list: &[AttrRef<dyn Attr>]) -> AttributeStorage {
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
// Collections.emptyMap();` — the shared immutable empty map. In Rust every empty (unallocated) `Vec`
// is equivalent: Java only ever compares `attributes == EMPTY_ATTRIBUTES`, and `attributes` is reset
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
			// flags = EnumSet.noneOf(AFlag.class)
			flags: match kind {
				AttributeStorageKind::AttributeStorage => 0,
				AttributeStorageKind::EmptyAttrStorage => EMPTY_KIND_BIT,
			},
			// attributes = EMPTY_ATTRIBUTES
			attributes: ThinVec::new(),
		}
	}

	/// Runtime class of this value (Java `getClass()`: `AttributeStorage` or `EmptyAttrStorage`).
	#[inline]
	pub(crate) fn kind(&self) -> AttributeStorageKind {
		if self.flags & EMPTY_KIND_BIT != 0 {
			AttributeStorageKind::EmptyAttrStorage
		} else {
			AttributeStorageKind::AttributeStorage
		}
	}

	/// Java field `flags`.
	#[inline]
	fn flags(&self) -> EnumSet<AFlag> {
		EnumSet::from_bits(self.flags & !EMPTY_KIND_BIT)
	}

	/// Write of Java field `flags` (the runtime class bit is kept).
	#[inline]
	fn set_flags(&mut self, flags: EnumSet<AFlag>) {
		self.flags = (self.flags & EMPTY_KIND_BIT) | flags.bits();
	}

	/// Java `public void add(AFlag flag)`.
	pub fn add_a_flag(&mut self, flag: AFlag) {
		let mut flags = self.flags();
		flags.add(flag);
		self.set_flags(flags);
	}

	/// Java `public void add(IJadxAttribute attr)`.
	pub fn add_i_jadx_attribute(&mut self, attr: AttrRef<dyn Attr>) {
		self.write_attributes(|map| {
			let key = attr.get_ref().get_attr_type();
			put_attr(map, key, attr);
		});
	}

	/// Java `public void add(List<IJadxAttribute> list)`.
	pub fn add_list(&mut self, list: &[AttrRef<dyn Attr>]) {
		self.write_attributes(|map| {
			for attr in list.iter() {
				let key = attr.get_ref().get_attr_type();
				put_attr(map, key, attr.clone());
			}
		});
	}

	/// Java `public <T> void add(IJadxAttrType<AttrList<T>> type, T obj)`.
	pub fn add_i_jadx_attr_type_t<T: 'static>(&mut self, type_: &AttrTypeKey, obj: T)
	where
		AttrList<T>: Attr,
	{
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
	pub fn add_attr_list<T: 'static>(&mut self, type_: &AttrTypeKey, attr_list: JList<T>)
	where
		AttrList<T>: Attr,
	{
		let list: Option<AttrRef<AttrList<T>>> = self.get::<AttrList<T>>(type_);
		if let Some(list) = list {
			// Java: list.getList().addAll(attrList) — the caller's list is owned here and dropped
			// after, so its elements are moved (works for an unmodifiable source too).
			list.get().get_list_mut().add_all(attr_list.into_items());
		} else {
			// Java stores the caller's list by reference; ownership is taken (PORTING.md).
			let new_list: AttrRef<AttrList<T>> =
				Shared::new(AttrList::new_i_jadx_attr_type_list(type_.clone(), attr_list));
			self.add_i_jadx_attribute(new_list.upcast(|a| a as _));
		}
	}

	/// Java `public void addAll(AttributeStorage otherList)`.
	pub fn add_all(&mut self, other_list: &AttributeStorage) {
		let mut flags = self.flags();
		flags.add_all(&other_list.flags());
		self.set_flags(flags);
		if !other_list.attributes.is_empty() {
			self.write_attributes(|m| {
				// Java: m.putAll(otherList.attributes) — copies the handles (attribute aliasing).
				for (k, v) in other_list.attributes.iter() {
					put_attr(m, *k, v.clone());
				}
			});
		}
	}

	/// Java `public boolean contains(AFlag flag)`.
	pub fn contains_a_flag(&self, flag: AFlag) -> bool {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::contains_a_flag(self, flag),
			AttributeStorageKind::AttributeStorage => self.flags().contains(flag),
		}
	}

	/// Java `public <T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`.
	pub fn contains_i_jadx_attr_type(&self, type_: &AttrTypeKey) -> bool {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::contains_i_jadx_attr_type(self, type_),
			AttributeStorageKind::AttributeStorage => get_attr(&self.attributes, type_).is_some(),
		}
	}

	/// Java `public <T extends IJadxAttribute> T get(IJadxAttrType<T> type)` (unchecked cast).
	/// Java's erased `(T)` cast fails only later, at the caller's use (and never for an `AttrList<T>`
	/// element-type mismatch); here a mismatched type panics earlier, inside `get` itself, at the
	/// downcast. The downcast locks the attribute: callers must not hold that attribute's guard
	/// while calling `get` / `add_i_jadx_attr_type_t` / `add_attr_list` / `get_all` (deadlock where
	/// Java works). If the early panic ever triggers in tests, record it in DIVERGENCES.md.
	pub fn get<T: 'static>(&self, type_: &AttrTypeKey) -> Option<AttrRef<T>> {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::get::<T>(self, type_),
			AttributeStorageKind::AttributeStorage => get_attr(&self.attributes, type_).map(|attr| {
				attr.downcast::<T>(|a| a)
					.expect("ClassCastException: attribute is not of the requested type")
			}),
		}
	}

	/// Java `public <T extends IJadxAttribute> T get(IJadxAttrType<T> type)` with erased `T` (result
	/// used as `IJadxAttribute`, no cast). `EmptyAttrStorage.get` returns null.
	pub fn get_i_jadx_attribute(&self, type_: &AttrTypeKey) -> Option<AttrRef<dyn Attr>> {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => None,
			AttributeStorageKind::AttributeStorage => get_attr(&self.attributes, type_).cloned(),
		}
	}

	/// Java `public IAnnotation getAnnotation(String cls)`.
	/// `IAnnotation` is an identity interface (TYPES.tsv): the shared handle `AnnotationsAttr.get`
	/// returns is passed through (same object).
	pub fn get_annotation(&self, cls: &JStr) -> Option<Shared<dyn IAnnotation>> {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::get_annotation(self, cls),
			AttributeStorageKind::AttributeStorage => {
				let a_list: Option<AttrRef<AnnotationsAttr>> =
					self.get::<AnnotationsAttr>(&*jadx_attr_type::ANNOTATION_LIST);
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
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::get_all::<T>(self, type_),
			AttributeStorageKind::AttributeStorage => {
				// Java: Collections.unmodifiableList(attrList.getList()), emptyList() when absent
				self.get::<AttrList<T>>(type_)
			}
		}
	}

	/// Java `public void remove(AFlag flag)`.
	pub fn remove_a_flag(&mut self, flag: AFlag) {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::remove_a_flag(self, flag),
			AttributeStorageKind::AttributeStorage => {
				let mut flags = self.flags();
				flags.remove(flag);
				self.set_flags(flags);
			}
		}
	}

	/// Java `public void clearFlags()`.
	pub fn clear_flags(&mut self) {
		self.set_flags(EnumSet::none_of());
	}

	/// Java `public <T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`.
	pub fn remove_i_jadx_attr_type(&mut self, type_: &AttrTypeKey) {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::remove_i_jadx_attr_type(self, type_),
			AttributeStorageKind::AttributeStorage => {
				if !self.attributes.is_empty() {
					self.write_attributes(|map| {
						// Java Map.remove; the remaining entries keep their insertion order.
						remove_attr(map, type_);
					});
				}
			}
		}
	}

	/// Java `public void remove(IJadxAttribute attr)`.
	pub fn remove_i_jadx_attribute(&mut self, attr: &AttrRef<dyn Attr>) {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::remove_i_jadx_attribute(self, attr),
			AttributeStorageKind::AttributeStorage => {
				if !self.attributes.is_empty() {
					self.write_attributes(|map| {
						let type_: AttrTypeKey = attr.get_ref().get_attr_type();
						// Java: a == attr (identity; a null `a` never equals non-null `attr`), then
						// Map.remove(type)
						if let Some(i) = map.iter().position(|(k, a)| *k == type_ && a.ptr_eq(attr)) {
							map.remove(i);
						}
					});
				}
			}
		}
	}

	/// Java `private void writeAttributes(Consumer<Map<IJadxAttrType<?>, IJadxAttribute>> mapConsumer)`.
	fn write_attributes(
		&mut self,
		map_consumer: impl FnOnce(&mut ThinVec<(AttrTypeKey, AttrRef<dyn Attr>)>),
	) {
		// JAVA: synchronized(this)
		// Java: attributes == EMPTY_ATTRIBUTES (equivalent to "is empty", see EMPTY_ATTRIBUTES above)
		if self.attributes.is_empty() {
			self.attributes = ThinVec::with_capacity(2); // only 1 or 2 attributes added in most cases
		}
		map_consumer(&mut self.attributes);
		if self.attributes.is_empty() {
			// attributes = EMPTY_ATTRIBUTES
			self.attributes = ThinVec::new();
		}
	}

	/// Java `public void unloadAttributes()`.
	pub fn unload_attributes(&mut self) {
		if self.attributes.is_empty() {
			return;
		}
		self.write_attributes(|map| {
			// Java: map.entrySet().removeIf(entry -> !entry.getValue().keepLoaded())
			map.retain(|(_, v)| v.get_ref().keep_loaded()); // keep entries that are not removed
		});
	}

	/// Java `public List<String> getAttributeStrings()`.
	/// Takes `cx`: attribute strings render body-scope objects (LOOP, PHI_LIST, EDGE_INSN).
	pub fn get_attribute_strings(&self, cx: &Ctx<'_>) -> JList<JStr> {
		if self.kind() == AttributeStorageKind::EmptyAttrStorage {
			return EmptyAttrStorage::get_attribute_strings(self);
		}
		let flags = self.flags();
		let size: usize = flags.len() + self.attributes.len();
		if size == 0 {
			return JList::empty_list();
		}
		let mut list: JList<JStr> = JList::with_capacity(size);
		for a in flags.iter() {
			list.add(a.to_jstring());
		}
		// JAVA-NONDET: IdentityHashMap value order varies per JVM run; `attributes` iterates in
		// insertion order (DIVERGENCES.md). toString() sorts the result.
		for (_, a) in self.attributes.iter() {
			// Java a.toAttrString(); core attributes rendering IR override to_attr_string_cx.
			list.add(a.get_ref().to_attr_string_cx(cx));
		}
		list
	}

	/// Java `public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		match self.kind() {
			AttributeStorageKind::EmptyAttrStorage => EmptyAttrStorage::is_empty(self),
			AttributeStorageKind::AttributeStorage => {
				self.flags().is_empty() && self.attributes.is_empty()
			}
		}
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		if self.kind() == AttributeStorageKind::EmptyAttrStorage {
			return EmptyAttrStorage::to_jstring(self);
		}
		let mut list: JList<JStr> = self.get_attribute_strings(cx);
		if list.is_empty() {
			return JStr::from("");
		}
		list.sort_by(|a, b| a.java_cmp(b));
		let mut sb = JStrBuilder::new();
		sb.append_str("A[");
		sb.append(&utils::list_to_string_iterable(cx, &list));
		sb.append_char(']' as u16);
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs every attribute of this storage holds.
impl crate::ir::sweep::Trace for AttributeStorage {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		for (_, attr) in &self.attributes {
			attr.get_ref().trace(m);
		}
	}
}
