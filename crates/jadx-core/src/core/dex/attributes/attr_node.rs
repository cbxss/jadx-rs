// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttrNode.java

//! Java `public abstract class AttrNode implements IAttributeNode`.
//!
//! OWNERSHIP.tsv: `storage: AttributeStorage` (value). PORTING.md v2.1 resolved question 5:
//! `EmptyAttrStorage.INSTANCE` is the `AttributeStorageKind::EmptyAttrStorage` kind of the
//! `AttributeStorage` value; `storage == EMPTY_ATTR_STORAGE` is a kind check and assigning
//! `EMPTY_ATTR_STORAGE` assigns a fresh value of that kind (`empty_attr_storage::instance()`).
//! Calls on `storage` dispatch on the kind inside `AttributeStorage` (Java virtual dispatch).
//!
//! Attribute objects are shared `AttrRef<dyn Attr>` handles (OWNERSHIP.tsv
//! `AttributeStorage.attributes`; `ir::context::Attr`); list-attribute methods carry
//! `AttrList<T>: Attr` (as `AttributeStorage` does; it holds when `T: JavaToString`).
//! Rendering may reach arena-owned objects and
//! therefore requires `Ctx`. Subclasses embedding this base implement the interface with the
//! crate-local `forward_attribute_node!(Subclass, base_field)` macro.

use crate::api::comments_level::CommentsLevel;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::attribute_storage::{AttributeStorage, AttributeStorageKind};
use crate::core::dex::attributes::empty_attr_storage;
use crate::core::dex::attributes::nodes::jadx_comments_attr::JadxCommentsAttr;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, Shared};
use crate::java::{JList, JStr, JStrBuilder};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;

/// Java `private static final AttributeStorage EMPTY_ATTR_STORAGE = EmptyAttrStorage.INSTANCE;`
/// (resolved question 5: each use is a fresh value of the `EmptyAttrStorage` kind).
fn empty_attr_storage() -> AttributeStorage {
	empty_attr_storage::instance()
}

/// Java `storage == EMPTY_ATTR_STORAGE` (resolved question 5: kind check).
fn is_empty_attr_storage(storage: &AttributeStorage) -> bool {
	matches!(storage.kind(), AttributeStorageKind::EmptyAttrStorage)
}

/// Java `AttrNode`.
pub struct AttrNode {
	/// Java `private AttributeStorage storage = EMPTY_ATTR_STORAGE;`.
	storage: AttributeStorage,
}

impl Default for AttrNode {
	fn default() -> Self {
		AttrNode::new()
	}
}

impl AttrNode {
	/// Java implicit constructor (field initializer `storage = EMPTY_ATTR_STORAGE`).
	pub fn new() -> AttrNode {
		AttrNode { storage: empty_attr_storage() }
	}

	/// Java `@Override public void add(AFlag flag)`.
	pub fn add_a_flag(&mut self, flag: AFlag) {
		self.init_storage().add_a_flag(flag);
		if consts::DEBUG_ATTRIBUTES {
			let mut sb = JStrBuilder::new();
			sb.append_str("Add flag ");
			// Java enum toString() == name() (AFlag declares no toString)
			sb.append_str(flag.name());
			sb.append_str(" at ");
			sb.append(&utils::current_stack_trace_int(2));
			self.add_debug_comment(sb.build());
		}
	}

	/// Java `@Override public void addAttr(IJadxAttribute attr)`.
	pub fn add_attr_i_jadx_attribute(&mut self, attr: AttrRef<dyn Attr>) {
		self.init_storage().add_i_jadx_attribute(attr);
		if consts::DEBUG_ATTRIBUTES {
			// JAVA: addDebugComment("Add attribute " + attr.getClass().getSimpleName()
			// JAVA:         + ": " + attr + " at " + Utils.currentStackTrace(2));
			unreachable!("DEBUG-only (DEBUG_ATTRIBUTES = false): AttrNode.java:31");
		}
	}

	/// Java `@Override public void addAttrs(List<IJadxAttribute> list)`.
	/// The list is only iterated, not stored.
	pub fn add_attrs(&mut self, list: &[AttrRef<dyn Attr>]) {
		if list.is_empty() {
			return;
		}
		self.init_storage().add_list(list);
	}

	/// Java `@Override public <T> void addAttr(IJadxAttrType<AttrList<T>> type, T obj)`.
	/// Bounds mirror `AttributeStorage::add_i_jadx_attr_type_t` (`AttrList<T>: Attr`, which holds
	/// exactly when `T: JavaToString`).
	pub fn add_attr_i_jadx_attr_type_t<T: 'static>(&mut self, type_: &AttrTypeKey, obj: T)
	where
		AttrList<T>: Attr,
	{
		self.init_storage().add_i_jadx_attr_type_t(type_, obj);
		if consts::DEBUG_ATTRIBUTES {
			// JAVA: addDebugComment("Add attribute " + obj + " at " + Utils.currentStackTrace(2));
			unreachable!("DEBUG-only (DEBUG_ATTRIBUTES = false): AttrNode.java:47");
		}
	}

	/// Java `public <T> void addAttr(IJadxAttrType<AttrList<T>> type, List<T> list)`.
	/// PORTING.md: caller-supplied list stored by reference -> take ownership.
	/// Callers re-adding a list read with `get_all` (e.g. MethodGen around unload/load) pass
	/// `JList::empty_list()` when `get_all` returned `None` (Java's `Collections.emptyList()`)
	/// rather than skipping the call: Java still stores an `AttrList`, so `contains(type)` becomes
	/// true.
	pub fn add_attr_i_jadx_attr_type_list<T: 'static>(&mut self, type_: &AttrTypeKey, list: JList<T>)
	where
		AttrList<T>: Attr,
	{
		self.init_storage().add_attr_list(type_, list);
	}

	/// Java `@Override public void copyAttributesFrom(AttrNode attrNode)`.
	/// `AttributeStorage.addAll` clones attribute handles, not attribute objects.
	pub fn copy_attributes_from_attr_node(&mut self, attr_node: &AttrNode) {
		let copy_from: &AttributeStorage = &attr_node.storage;
		if !copy_from.is_empty() {
			self.init_storage().add_all(copy_from);
		}
	}

	/// Java `@Override public <T extends IJadxAttribute> void copyAttributeFrom(AttrNode attrNode,
	/// AType<T> attrType)`. `T` is dropped (IAttributeNode erasure rule): Java reads the attribute
	/// as an erased `IJadxAttribute`, so no downcast is needed.
	pub fn copy_attribute_from(&mut self, attr_node: &AttrNode, attr_type: &AttrTypeKey) {
		// Java: IJadxAttribute attr = attrNode.get(attrType); (erased get, same handle)
		let attr: Option<AttrRef<dyn Attr>> = attr_node.storage.get_i_jadx_attribute(attr_type);
		if let Some(attr) = attr {
			self.add_attr_i_jadx_attribute(attr);
		}
	}

	/// Remove attribute in this node, add copy from other if exists.
	/// Java `@Override public <T extends IJadxAttribute> void rewriteAttributeFrom(AttrNode
	/// attrNode, AType<T> attrType)`. `T` is dropped (IAttributeNode erasure rule).
	pub fn rewrite_attribute_from(&mut self, attr_node: &AttrNode, attr_type: &AttrTypeKey) {
		self.remove_i_jadx_attr_type(attr_type);
		self.copy_attribute_from(attr_node, attr_type);
	}

	/// Rust helper (no Java counterpart): a field-for-field copy of this node's storage into a new
	/// `AttrNode`, for callers that must snapshot `x` before `x.copyAttributesFrom(x)` (Java reads
	/// and writes the same object). Same storage kind, a copy of the flags and cloned attribute
	/// handles (same attribute objects, as `AttributeStorage.addAll` aliases them).
	/// `AttributeStorage.addAll` is not overridden by `EmptyAttrStorage`, so it fills a fresh
	/// storage of either kind directly.
	pub(crate) fn detached_clone(&self) -> AttrNode {
		let mut storage = AttributeStorage::new_kind(self.storage.kind());
		storage.add_all(&self.storage);
		AttrNode { storage }
	}

	/// Java `private AttributeStorage initStorage()`.
	fn init_storage(&mut self) -> &mut AttributeStorage {
		if is_empty_attr_storage(&self.storage) {
			self.storage = AttributeStorage::new();
		}
		&mut self.storage
	}

	/// Java `private void unloadIfEmpty()`.
	fn unload_if_empty(&mut self) {
		if self.storage.is_empty() && !is_empty_attr_storage(&self.storage) {
			self.storage = empty_attr_storage();
		}
	}

	/// Java `@Override public boolean contains(AFlag flag)`.
	pub fn contains_a_flag(&self, flag: AFlag) -> bool {
		self.storage.contains_a_flag(flag)
	}

	/// Java `@Override public <T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`.
	pub fn contains_i_jadx_attr_type(&self, type_: &AttrTypeKey) -> bool {
		self.storage.contains_i_jadx_attr_type(type_)
	}

	/// Java `@Override public <T extends IJadxAttribute> T get(IJadxAttrType<T> type)`.
	/// Returns a clone of the stored handle (same object), or `None` when absent.
	pub fn get<T: Attr>(&self, type_: &AttrTypeKey) -> Option<AttrRef<T>> {
		self.storage.get::<T>(type_)
	}

	/// Java `@Override public IAnnotation getAnnotation(String cls)`; Java null -> None.
	pub fn get_annotation(&self, cls: &JStr) -> Option<Shared<dyn IAnnotation>> {
		self.storage.get_annotation(cls)
	}

	/// Java `@Override public <T> List<T> getAll(IJadxAttrType<AttrList<T>> type)`.
	/// Resolved question 6: the `AttrList` handle (`None` for Java's empty list).
	pub fn get_all<T: 'static>(&self, type_: &AttrTypeKey) -> Option<AttrRef<AttrList<T>>> {
		self.storage.get_all::<T>(type_)
	}

	/// Java `@Override public void remove(AFlag flag)`.
	pub fn remove_a_flag(&mut self, flag: AFlag) {
		self.storage.remove_a_flag(flag);
		self.unload_if_empty();
	}

	/// Java `@Override public <T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`.
	pub fn remove_i_jadx_attr_type(&mut self, type_: &AttrTypeKey) {
		self.storage.remove_i_jadx_attr_type(type_);
		self.unload_if_empty();
	}

	/// Java `@Override public void removeAttr(IJadxAttribute attr)`.
	pub fn remove_attr(&mut self, attr: &AttrRef<dyn Attr>) {
		self.storage.remove_i_jadx_attribute(attr);
		self.unload_if_empty();
	}

	/// Java `@Override public void clearAttributes()`.
	pub fn clear_attributes(&mut self) {
		self.storage = empty_attr_storage();
	}

	/// Java `public void unloadAttributes()`.
	pub fn unload_attributes(&mut self) {
		if is_empty_attr_storage(&self.storage) {
			return;
		}
		self.storage.unload_attributes();
		self.storage.clear_flags();
		self.unload_if_empty();
	}

	/// Java `@Override public List<String> getAttributesStringsList()`.
	pub fn get_attributes_strings_list(&self, cx: &Ctx<'_>) -> JList<JStr> {
		self.storage.get_attribute_strings(cx)
	}

	/// Java `@Override public String getAttributesString()` (`storage.toString()`).
	pub fn get_attributes_string(&self, cx: &Ctx<'_>) -> JStr {
		self.storage.to_jstring(cx)
	}

	/// Java `@Override public boolean isAttrStorageEmpty()`.
	pub fn is_attr_storage_empty(&self) -> bool {
		self.storage.is_empty()
	}

	/// Java `private void addDebugComment(String msg)`.
	fn add_debug_comment(&mut self, msg: JStr) {
		let mut comments_attr: Option<AttrRef<JadxCommentsAttr>> =
			self.get::<JadxCommentsAttr>(&a_type::JADX_COMMENTS);
		if comments_attr.is_none() {
			let new_attr: AttrRef<JadxCommentsAttr> = AttrRef::new(JadxCommentsAttr::new());
			self.init_storage().add_i_jadx_attribute(new_attr.clone().upcast(|a| a as _));
			comments_attr = Some(new_attr);
		}
		let comments_attr = comments_attr.expect("NPE: commentsAttr");
		comments_attr.get().add_comments_level_string(CommentsLevel::DEBUG, msg);
	}
}

/// Explicit interface forwarding for this base and subclasses embedding it. Each listed field
/// traverses one base part, e.g. `forward_attribute_node!(LineAttrNode, attr_node)`.
/// Only `IAttributeNode` members are forwarded. AttrNode's public non-interface members
/// (`unload_attributes`, `add_attr_i_jadx_attr_type_list`) are reached through the embedded base
/// field (e.g. `mth.line_attr_node.attr_node.unload_attributes()`), so a subclass that defines its
/// own method of the same name does not collide with a generated one.
/// Arena callers still re-fetch node data by ID rather than retaining borrows across calls.
/// Exported (`jadx_core::forward_attribute_node!`) for `AttrNode` subclasses in other crates
/// (jadx-analysis `CallGraphAttrNode`). Input-API types are reached through `$crate::jadx_input_api`
/// (re-exported in lib.rs) so callers need no direct jadx-input-api dependency.
#[macro_export]
macro_rules! forward_attribute_node {
	($node:ty $(, $base:ident)* $(,)?) => {
		impl $crate::core::dex::attributes::i_attribute_node::IAttributeNode for $node {
			fn add_a_flag(&mut self, flag: $crate::core::dex::attributes::a_flag::AFlag) {
				$crate::core::dex::attributes::attr_node::AttrNode::add_a_flag(&mut (*self)$(.$base)*, flag);
			}

			fn add_attr_i_jadx_attribute(&mut self, attr: $crate::ir::AttrRef<dyn $crate::ir::context::Attr>) {
				$crate::core::dex::attributes::attr_node::AttrNode::add_attr_i_jadx_attribute(&mut (*self)$(.$base)*, attr);
			}

			fn add_attrs(&mut self, list: &[$crate::ir::AttrRef<dyn $crate::ir::context::Attr>]) {
				$crate::core::dex::attributes::attr_node::AttrNode::add_attrs(&mut (*self)$(.$base)*, list);
			}

			fn add_attr_i_jadx_attr_type_t<T: 'static>(&mut self, type_: &$crate::jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey, obj: T)
			where
				Self: Sized,
				$crate::core::dex::attributes::attr_list::AttrList<T>: $crate::ir::context::Attr,
			{
				$crate::core::dex::attributes::attr_node::AttrNode::add_attr_i_jadx_attr_type_t(&mut (*self)$(.$base)*, type_, obj);
			}

			fn copy_attributes_from_attr_node(&mut self, attr_node: &$crate::core::dex::attributes::attr_node::AttrNode) {
				$crate::core::dex::attributes::attr_node::AttrNode::copy_attributes_from_attr_node(&mut (*self)$(.$base)*, attr_node);
			}

			fn copy_attribute_from(&mut self, attr_node: &$crate::core::dex::attributes::attr_node::AttrNode, attr_type: &$crate::jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey) {
				$crate::core::dex::attributes::attr_node::AttrNode::copy_attribute_from(&mut (*self)$(.$base)*, attr_node, attr_type);
			}

			fn rewrite_attribute_from(&mut self, attr_node: &$crate::core::dex::attributes::attr_node::AttrNode, attr_type: &$crate::jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey) {
				$crate::core::dex::attributes::attr_node::AttrNode::rewrite_attribute_from(&mut (*self)$(.$base)*, attr_node, attr_type);
			}

			fn contains_a_flag(&self, flag: $crate::core::dex::attributes::a_flag::AFlag) -> bool {
				$crate::core::dex::attributes::attr_node::AttrNode::contains_a_flag(&(*self)$(.$base)*, flag)
			}

			fn contains_i_jadx_attr_type(&self, type_: &$crate::jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey) -> bool {
				$crate::core::dex::attributes::attr_node::AttrNode::contains_i_jadx_attr_type(&(*self)$(.$base)*, type_)
			}

			fn get<T: $crate::ir::context::Attr>(&self, type_: &$crate::jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey) -> Option<$crate::ir::AttrRef<T>>
			where
				Self: Sized,
			{
				$crate::core::dex::attributes::attr_node::AttrNode::get::<T>(&(*self)$(.$base)*, type_)
			}

			fn get_annotation(&self, cls: &$crate::java::JStr) -> Option<$crate::ir::Shared<dyn $crate::jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation>> {
				$crate::core::dex::attributes::attr_node::AttrNode::get_annotation(&(*self)$(.$base)*, cls)
			}

			fn get_all<T: 'static>(&self, type_: &$crate::jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey) -> Option<$crate::ir::AttrRef<$crate::core::dex::attributes::attr_list::AttrList<T>>>
			where
				Self: Sized,
			{
				$crate::core::dex::attributes::attr_node::AttrNode::get_all::<T>(&(*self)$(.$base)*, type_)
			}

			fn remove_a_flag(&mut self, flag: $crate::core::dex::attributes::a_flag::AFlag) {
				$crate::core::dex::attributes::attr_node::AttrNode::remove_a_flag(&mut (*self)$(.$base)*, flag);
			}

			fn remove_i_jadx_attr_type(&mut self, type_: &$crate::jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey) {
				$crate::core::dex::attributes::attr_node::AttrNode::remove_i_jadx_attr_type(&mut (*self)$(.$base)*, type_);
			}

			fn remove_attr(&mut self, attr: &$crate::ir::AttrRef<dyn $crate::ir::context::Attr>) {
				$crate::core::dex::attributes::attr_node::AttrNode::remove_attr(&mut (*self)$(.$base)*, attr);
			}

			fn clear_attributes(&mut self) {
				$crate::core::dex::attributes::attr_node::AttrNode::clear_attributes(&mut (*self)$(.$base)*);
			}

			fn get_attributes_strings_list(&self, cx: &$crate::ir::context::Ctx<'_>) -> $crate::java::JList<$crate::java::JStr> {
				$crate::core::dex::attributes::attr_node::AttrNode::get_attributes_strings_list(&(*self)$(.$base)*, cx)
			}

			fn get_attributes_string(&self, cx: &$crate::ir::context::Ctx<'_>) -> $crate::java::JStr {
				$crate::core::dex::attributes::attr_node::AttrNode::get_attributes_string(&(*self)$(.$base)*, cx)
			}

			fn is_attr_storage_empty(&self) -> bool {
				$crate::core::dex::attributes::attr_node::AttrNode::is_attr_storage_empty(&(*self)$(.$base)*)
			}
		}
	};
}

pub(crate) use crate::forward_attribute_node;
forward_attribute_node!(AttrNode);

/// PORTING.md 25 L1.
impl crate::ir::sweep::Trace for AttrNode {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		crate::ir::sweep::Trace::trace(&self.storage, m);
	}
}
