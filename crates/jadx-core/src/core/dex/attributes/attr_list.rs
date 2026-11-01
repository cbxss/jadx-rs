// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttrList.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::ir::context::Ctx;
use crate::java::{JList, JStr};

/// Java `private static final int MAX_ATTRLIST_LENGTH = 300;`
const MAX_ATTRLIST_LENGTH: i32 = 300;

/// Java `public class AttrList<T> implements IJadxAttribute`.
///
/// Attribute object (TYPES.tsv scope `attr`, Rust `AttrRef<AttrList>`, identity equality):
/// stored in `AttributeStorage` as an `AttrRef` handle, so no `PartialEq` is derived.
///
/// Fields per OWNERSHIP.tsv:
/// - `AttrList.type`: `IJadxAttrType<AttrList<T>>` -> `AttrTypeKey` (final).
/// - `AttrList.list`: `List<T>` (concrete `ArrayList`) -> `JList<T>` (final).
#[derive(Debug)]
pub struct AttrList<T> {
	type_: AttrTypeKey,
	list: JList<T>,
}

impl<T> AttrList<T> {
	/// Java `public AttrList(IJadxAttrType<AttrList<T>> type, List<T> attrList)`.
	///
	/// PORTING.md: caller-supplied list stored by reference -> take ownership.
	/// (Java callers: `AttributeStorage.add(type, obj)` passes a fresh `ListUtils.mutableListOf(obj)`;
	/// `AttributeStorage.addAttrList(type, attrList)` passes the caller's list.)
	pub fn new_i_jadx_attr_type_list(type_: AttrTypeKey, attr_list: JList<T>) -> AttrList<T> {
		AttrList { type_, list: attr_list }
	}

	/// Java `public AttrList(IJadxAttrType<AttrList<T>> type)`.
	pub fn new_i_jadx_attr_type(type_: AttrTypeKey) -> AttrList<T> {
		AttrList { type_, list: JList::new() }
	}

	/// Java `public List<T> getList()` (live view of the internal list).
	pub fn get_list(&self) -> &JList<T> {
		&self.list
	}

	/// Java `getList()` used for mutation by callers (`list.getList().add(obj)`,
	/// `list.getList().addAll(attrList)` in `AttributeStorage`, `phiList.getList().add(..)`, ...).
	pub fn get_list_mut(&mut self) -> &mut JList<T> {
		&mut self.list
	}

	/// Java `@Override public IJadxAttrType<AttrList<T>> getAttrType()`.
	/// `AttrTypeKey` is an identity key handle; returning a clone keeps identity.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		self.type_.clone()
	}

	/// Java `@Override public String toString()`.
	/// Elements use their actual Java `toString()` (or `"null"`), never a caller-selected formatter.
	pub fn to_jstring(&self, _cx: &Ctx<'_>) -> JStr {
		// Java: Utils.listToString(list, ", ")
		let comma_delimited: JStr = todo!(
			"AttrList.java:38: needs crate::java generic context-aware Objects.toString dispatch for Utils.listToString(list, \", \") (including null elements)"
		);
		// if the comma delimited list is too long, use newlines instead to maintain readability
		if comma_delimited.len_utf16() as i32 > MAX_ATTRLIST_LENGTH {
			// Java: Utils.listToString with newline followed by four spaces.
			return todo!(
				"AttrList.java:41: needs crate::java generic context-aware Objects.toString dispatch for Utils.listToString(list, \"\\n    \") (including null elements)"
			);
		}
		comma_delimited
	}
}

impl<T> IJadxAttribute for AttrList<T> {
	fn get_attr_type(&self) -> AttrTypeKey {
		AttrList::get_attr_type(self)
	}

	/// Inherited IJadxAttribute.java:13-15.
	fn keep_loaded(&self) -> bool {
		false
	}

	/// Inherited IJadxAttribute.java:17-18 delegates to AttrList.toString().
	fn to_attr_string(&self) -> JStr {
		todo!(
			"AttrList.java:37: IJadxAttribute.java:18 delegates to toString(); needs a shared context-bearing IJadxAttribute rendering contract to call AttrList::to_jstring after type erasure"
		)
	}
}
