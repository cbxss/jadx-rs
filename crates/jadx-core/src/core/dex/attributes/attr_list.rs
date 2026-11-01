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
	/// The `AttrNode.addAttr(type, list)` callers (BlockExceptionHandler.java:63,
	/// MarkFinallyVisitor.java:154, MethodGen.java:405) were checked: none mutates or reads the list
	/// through its own reference after storing it, so no caller relies on the aliasing.
	/// `JList` keeps the unmodifiable flag, so a stored immutable list still throws UOE on a later
	/// `getList().add(..)`. A caller that re-stores a `getAll()` result (MethodGen.java:392-405) must
	/// map Rust's `None` to `JList::empty_list()` (Java's `Collections.emptyList()`), not
	/// `JList::new()`, to keep that UOE.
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
	/// Takes `cx` because elements render other objects: `AType.LOOP` is `AttrList<LoopInfo>`, and
	/// `LoopInfo` is body scope (TYPES.tsv `LoopId`), so its toString is `LoopInfo::to_jstring(cx, this)`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		// Java: Utils.listToString(list, joiner) -> crate::core::utils::utils::list_to_string_iterable_string
		let list_to_string = |joiner: JStr| -> JStr {
			let _ = (cx, &self.list, joiner);
			todo!(
				"AttrList.java:38: needs crate::java::<ToJString trait>: Utils.listToString(list, joiner) (crate::core::utils::utils::list_to_string_iterable_string) applies Objects::toString to a generic T; core has no shared element-toString contract (with cx for body-scope elements like LoopInfo, \"null\" for null)"
			)
		};
		let comma_delimited: JStr = list_to_string(JStr::from(", "));
		// if the comma delimited list is too long, use newlines instead to maintain readability
		if comma_delimited.len_utf16() as i32 > MAX_ATTRLIST_LENGTH {
			return list_to_string(JStr::from("\n    "));
		}
		comma_delimited
	}
}

impl<T: 'static> IJadxAttribute for AttrList<T> {
	fn get_attr_type(&self) -> AttrTypeKey {
		AttrList::get_attr_type(self)
	}

	/// Inherited IJadxAttribute.java:17-18: `return this.toString();` -> `self.to_jstring(cx)`.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"AttrList.java:37: IJadxAttribute.java:18 delegates to toString(), but the trait method has no Ctx while AttrList::to_jstring needs cx (body-scope elements such as LoopInfo); needs a Ctx-bearing IJadxAttribute::to_attr_string contract"
		)
	}
}
