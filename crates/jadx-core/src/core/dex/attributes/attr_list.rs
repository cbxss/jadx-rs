// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttrList.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx, JavaToString};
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
/// - `AttrList.list`: `List<T>` (concrete `ArrayList`) -> `JList<T>`. OWNERSHIP.tsv's `Vec<T>` entry
///   for this field is overridden by the PORTING.md ArrayList/List -> `JList<T>` rule (modCount, UOE on
///   unmodifiable lists); the generated table is not hand-edited.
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
	/// MarkFinallyVisitor.java:154, MethodGen.java:405) were checked: none mutates the list through
	/// its own reference after storing it, so no caller relies on the aliasing.
	/// BlockExceptionHandler.java:63 is a post-store read-only use: `tryBlocks` is stored at :63 and
	/// read again at :71 (`removeUnusedExcHandlers` only iterates it and calls `getHandlers()`).
	/// The caller port must keep a handle to the stored list or re-read it from the attribute, and
	/// must not mutate it after storing.
	/// `JList` keeps the unmodifiable flag, so a stored immutable list still throws UOE on a later
	/// `getList().add(..)`. A caller that re-stores a `getAll()` result (MethodGen.java:392-405) must
	/// map the `None` case to `JList::empty_list()` (Java's `Collections.emptyList()`), not
	/// `JList::new()`, to keep that UOE. The `Some` case must become an unmodifiable copy of the old
	/// elements, `JList::unmodifiable(elements.to_vec())`, matching `Collections.unmodifiableList(..)`
	/// (a copy, not a view; the source is unloaded between `getAll` and the re-store, so no later
	/// mutation of the source is observable). Never pass a mutable `JList` for either case.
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
	/// `LoopInfo` is body scope (TYPES.tsv `LoopId`), so its `java_to_string(cx)` forwards `cx`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr
	where
		T: JavaToString,
	{
		// Java: Utils.listToString(list, joiner) resolves to `list_to_string_iterable_string`
		// (OVERLOADS.tsv: `[Iterable<?> objects, String joiner]`), which applies Objects::toString to each
		// element. Rust calls `list_to_string_iterable_string_function` (`[Iterable<T>, String joiner,
		// Function<T, String>]`) with `JavaToString::java_to_string(cx)` as the function, because the
		// Iterable<?> overload has no `cx` to render `T`. Output is equivalent: the Java 2-arg overload
		// delegates to the 3-arg one with Objects::toString, and `list` is never null here.
		// DIVERGENCES.md / guide_gaps: overload swap to thread cx; no behavior change.
		let list_to_string = |joiner: JStr| -> JStr {
			utils::list_to_string_iterable_string_function(&self.list, &joiner, |e: &T| e.java_to_string(cx))
		};
		let comma_delimited: JStr = list_to_string(JStr::from(", "));
		// if the comma delimited list is too long, use newlines instead to maintain readability
		if comma_delimited.len_utf16() as i32 > MAX_ATTRLIST_LENGTH {
			return list_to_string(JStr::from("\n    "));
		}
		comma_delimited
	}
}

/// `public class AttrList<T>` used as a `T` inside another attribute list (`JavaToString` contract).
impl<T: JavaToString> JavaToString for AttrList<T> {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// `getClass().getName()` for `AttrList` (generic, so `java_object!` cannot be used; erasure gives one
/// class name for every `T`).
impl<T> crate::java::JavaObject for AttrList<T> {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.AttrList"
	}
}

impl<T: 'static> IJadxAttribute for AttrList<T> {
	fn get_attr_type(&self) -> AttrTypeKey {
		AttrList::get_attr_type(self)
	}

	/// Inherited IJadxAttribute.java:18 (`return this.toString();`). The trait method is cx-free, but
	/// `toString()` renders elements through `JavaToString` (which needs `cx`), so every core path that
	/// renders attributes must use `Attr::to_attr_string_cx` below (attribute_storage.rs). This trait
	/// method is not a valid call target for AttrList; reaching it is a porting bug.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"AttrList.java:37: IJadxAttribute.java:18 delegates to toString(), which needs cx to render the elements (AttrList<LoopInfo>); the cx-free trait method cannot render it. Callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute rendering with `cx` (`ir::context::Attr`): the body of `toAttrString()` is
/// `toString()`, which needs `cx` for body-scope elements.
impl<T: JavaToString + Send + Sync + 'static> Attr for AttrList<T> {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
