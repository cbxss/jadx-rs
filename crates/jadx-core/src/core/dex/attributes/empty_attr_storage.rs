// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/EmptyAttrStorage.java

//! Java `public final class EmptyAttrStorage extends AttributeStorage`.
//!
//! PORTING.md v2.1 "Resolved questions" 5 (singleton subclass of a value type): the subclass is
//! the kind variant `AttributeStorageKind::EmptyAttrStorage` on the `AttributeStorage` value (it
//! has no fields of its own, so the variant carries no data). `storage == INSTANCE` is a kind check
//! (`matches!(storage.kind, AttributeStorageKind::EmptyAttrStorage)`), assigning `INSTANCE` assigns
//! a fresh value of that kind (`instance()`), and the overridden `AttributeStorage` methods `match`
//! on the kind: the `AttributeStorageKind::EmptyAttrStorage` arm of each base method in
//! `attribute_storage.rs` carries the override body inline. The associated functions below are the
//! per-member port of this file's `@Override` members with the base methods' exact signatures; the
//! base `match` arms must stay identical to them. Valid because Java never mutates through the
//! singleton (`AttrNode.initStorage` replaces it first).

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::attribute_storage::{AttributeStorage, AttributeStorageKind};
use crate::ir::{AttrRef, Shared};
use crate::java::{JList, JStr};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

/// Namespace for the `EmptyAttrStorage` overrides; the object itself is an `AttributeStorage`
/// whose `kind` is `AttributeStorageKind::EmptyAttrStorage`.
pub struct EmptyAttrStorage;

/// Java `public static final AttributeStorage INSTANCE = new EmptyAttrStorage();`.
/// Resolved question 5: each use of `INSTANCE` is a fresh value of the `EmptyAttrStorage` kind,
/// so the constant is a function (callers: `AttrNode.EMPTY_ATTR_STORAGE`).
#[doc(alias = "INSTANCE")]
pub fn instance() -> AttributeStorage {
	EmptyAttrStorage::new()
}

impl EmptyAttrStorage {
	/// Java `private EmptyAttrStorage()`: implicit `super()` (`AttributeStorage()`), then the
	/// subclass kind.
	fn new() -> AttributeStorage {
		// singleton
		AttributeStorage::new_kind(AttributeStorageKind::EmptyAttrStorage)
	}

	/// Java `@Override public boolean contains(AFlag flag)` (OVERLOADS.tsv: `contains_a_flag`).
	pub fn contains_a_flag(_this: &AttributeStorage, _flag: AFlag) -> bool {
		false
	}

	/// Java `@Override public <T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`
	/// (OVERLOADS.tsv: `contains_i_jadx_attr_type`).
	pub fn contains_i_jadx_attr_type(_this: &AttributeStorage, _type: &AttrTypeKey) -> bool {
		false
	}

	/// Java `@Override public <T extends IJadxAttribute> T get(IJadxAttrType<T> type)`;
	/// `return null` → `None`.
	pub fn get<T: 'static>(_this: &AttributeStorage, _type: &AttrTypeKey) -> Option<AttrRef<T>> {
		None
	}

	/// Java `@Override public IAnnotation getAnnotation(String cls)`; `return null` → `None`.
	pub fn get_annotation(_this: &AttributeStorage, _cls: &JStr) -> Option<Shared<dyn IAnnotation>> {
		None
	}

	/// Java `@Override public <T> List<T> getAll(IJadxAttrType<AttrList<T>> type)` →
	/// `Collections.emptyList()`. Resolved question 6: `AttributeStorage.getAll` returns the
	/// `AttrList` handle (`None` for Java's empty list), so the override returns `None`.
	pub fn get_all<T: 'static>(_this: &AttributeStorage, _type: &AttrTypeKey) -> Option<AttrRef<AttrList<T>>> {
		None
	}

	/// Java `@Override public void remove(AFlag flag)` (OVERLOADS.tsv: `remove_a_flag`).
	pub fn remove_a_flag(_this: &mut AttributeStorage, _flag: AFlag) {
		// ignore
	}

	/// Java `@Override public <T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`
	/// (OVERLOADS.tsv: `remove_i_jadx_attr_type`).
	pub fn remove_i_jadx_attr_type(_this: &mut AttributeStorage, _type: &AttrTypeKey) {
		// ignore
	}

	/// Java `@Override public void remove(IJadxAttribute attr)`
	/// (OVERLOADS.tsv: `remove_i_jadx_attribute`).
	pub fn remove_i_jadx_attribute(_this: &mut AttributeStorage, _attr: &AttrRef<dyn IJadxAttribute>) {
		// ignore
	}

	/// Java `@Override public List<String> getAttributeStrings()` → `Collections.emptyList()`
	/// (immutable; `AttributeStorage.toString` sorts the result only when non-empty).
	pub fn get_attribute_strings(_this: &AttributeStorage) -> JList<JStr> {
		JList::empty_list()
	}

	/// Java `@Override public boolean isEmpty()`.
	pub fn is_empty(_this: &AttributeStorage) -> bool {
		true
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(_this: &AttributeStorage) -> JStr {
		JStr::from("")
	}
}
