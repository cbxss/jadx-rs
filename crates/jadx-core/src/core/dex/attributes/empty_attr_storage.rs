// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/EmptyAttrStorage.java

//! Overrides for Java `final class EmptyAttrStorage extends AttributeStorage`.
//!
//! The superclass fields and inherited mutators still exist even though these overrides
//! always report an empty storage. The current `AttributeStorage` port has no subclass-kind
//! dispatch. Singleton initialization is explicitly blocked until that hierarchy is available;
//! this private-field placeholder is not a replacement for the superclass representation.

use std::sync::LazyLock;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::ir::{AttrRef, Shared};
use crate::java::{JList, JStr};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;

/// Override surface pending integration into the `AttributeStorage` base-fields-plus-kind hierarchy.
#[derive(Debug)]
pub struct EmptyAttrStorage {
	_private: (),
}

/// Java `public static final AttributeStorage INSTANCE = new EmptyAttrStorage();`.
/// The final base-typed, shared singleton representation requires the hierarchy integration below.
pub static INSTANCE: LazyLock<EmptyAttrStorage> = LazyLock::new(EmptyAttrStorage::new);

impl EmptyAttrStorage {
	/// Java `private EmptyAttrStorage()` (implicitly calls `AttributeStorage()`).
	fn new() -> Self {
		todo!("EmptyAttrStorage.java:10-16: integrate with AttributeStorage base fields plus subclass kind, run AttributeStorage.java:47-50 superclass construction, retain inherited mutators and override dispatch, and expose INSTANCE as one shared base-typed reference with Java identity")
	}

	/// Java `boolean contains(AFlag flag)` (OVERLOADS.tsv: `contains_a_flag`).
	pub fn contains_a_flag(&self, _flag: Option<AFlag>) -> bool {
		false
	}

	/// Java `<T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`
	/// (OVERLOADS.tsv: `contains_i_jadx_attr_type`).
	pub fn contains_i_jadx_attr_type(&self, _type: Option<&AttrTypeKey>) -> bool {
		false
	}

	/// Java `<T extends IJadxAttribute> T get(IJadxAttrType<T> type)`; Java `null` → `None`.
	pub fn get<T: ?Sized>(&self, _type: Option<&AttrTypeKey>) -> Option<AttrRef<T>> {
		None
	}

	/// Java `IAnnotation getAnnotation(String cls)`; Java `null` → `None`.
	pub fn get_annotation(&self, _cls: Option<&JStr>) -> Option<Shared<dyn IAnnotation>> {
		None
	}

	/// Java `<T> List<T> getAll(IJadxAttrType<AttrList<T>> type)` → `Collections.emptyList()`.
	pub fn get_all<T>(&self, _type: Option<&AttrTypeKey>) -> JList<T> {
		todo!("EmptyAttrStorage.java:39-40: needs crate::java::JList immutable Collections.emptyList() support; add must throw UnsupportedOperationException")
	}

	/// Java `void remove(AFlag flag)` (OVERLOADS.tsv: `remove_a_flag`).
	pub fn remove_a_flag(&self, _flag: Option<AFlag>) {
		// ignore
	}

	/// Java `<T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`
	/// (OVERLOADS.tsv: `remove_i_jadx_attr_type`).
	pub fn remove_i_jadx_attr_type(&self, _type: Option<&AttrTypeKey>) {
		// ignore
	}

	/// Java `void remove(IJadxAttribute attr)` (OVERLOADS.tsv: `remove_i_jadx_attribute`).
	/// TYPES.tsv: `IJadxAttribute` → `AttrRef<IJadxAttribute>`.
	pub fn remove_i_jadx_attribute<A: ?Sized>(&self, _attr: Option<&AttrRef<A>>) {
		// ignore
	}

	/// Java `List<String> getAttributeStrings()` → `Collections.emptyList()`.
	pub fn get_attribute_strings(&self) -> JList<JStr> {
		todo!("EmptyAttrStorage.java:59-60: needs crate::java::JList immutable Collections.emptyList() support; add must throw UnsupportedOperationException")
	}

	/// Java `boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		true
	}

	/// Java `String toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from("")
	}
}
