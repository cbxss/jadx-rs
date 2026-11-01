// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/IAttributeNode.java

use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
// TYPES.tsv: IJadxAttrType and AType -> AttrTypeKey.
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::attr_node::AttrNode;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, Shared};
use crate::java::{JList, JStr};

/// Java `public interface IAttributeNode` (open implementors -> Rust trait).
///
/// All members are abstract in Java, so all are required here; `AttrNode` implements them and
/// embedding subclasses forward to it. Attribute objects are `AttrRef` handles: returning or
/// copying one clones the handle (Java aliasing), never the attribute.
/// Rendering may reach body-backed attribute objects and therefore takes `cx`.
/// Generic members carry `where Self: Sized` (Rust trait-object rule); the non-generic members
/// remain callable through `dyn IAttributeNode`. Java callers holding a plain `IAttributeNode` that
/// call a generic member are generic over `N: IAttributeNode`; a runtime `instanceof` on such a
/// node is answered by the caller's concrete type / node-ID enum, not by this trait.
///
/// Arena nodes: the trait applies to the resolved struct (`cx.body().insns[id]`, `root.arenas…`).
/// ID-referenced implementors (`Container`, `ArgId`, `CondId`) resolve their ID to the struct before
/// calling these members. Java identity of a node (`HashSet<IAttributeNode>`) is the caller's node ID,
/// not something this trait exposes.
///
/// `AttrNode` parameters: Java passes a subclass node; Rust passes its embedded base (the field
/// path given to `forward_attribute_node!`). When source and destination live in the same arena,
/// borrow both with `Arena::get2_mut` (or clone the source `AttrNode` first).
pub trait IAttributeNode {
	/// Java `void add(AFlag flag)`.
	fn add_a_flag(&mut self, flag: AFlag);

	/// Java `void addAttr(IJadxAttribute attr)`.
	fn add_attr_i_jadx_attribute(&mut self, attr: AttrRef<dyn IJadxAttribute>);

	/// Java `void addAttrs(List<IJadxAttribute> list)`.
	/// The caller's list is only iterated (not stored), so it is borrowed.
	fn add_attrs(&mut self, list: &[AttrRef<dyn IJadxAttribute>]);

	/// Java `<T> void addAttr(IJadxAttrType<AttrList<T>> type, T obj)`.
	fn add_attr_i_jadx_attr_type_t<T: 'static>(&mut self, type_: &AttrTypeKey, obj: T)
	where
		Self: Sized;

	/// Java `void copyAttributesFrom(AttrNode attrNode)`.
	fn copy_attributes_from_attr_node(&mut self, attr_node: &AttrNode);

	/// Java `<T extends IJadxAttribute> void copyAttributeFrom(AttrNode attrNode, AType<T> attrType)`.
	/// `T` is the attribute class carried by `AType<T>` (the key is erased in Rust).
	fn copy_attribute_from<T: IJadxAttribute + 'static>(&mut self, attr_node: &AttrNode, attr_type: &AttrTypeKey)
	where
		Self: Sized;

	/// Java `<T extends IJadxAttribute> void rewriteAttributeFrom(AttrNode attrNode, AType<T> attrType)`.
	fn rewrite_attribute_from<T: IJadxAttribute + 'static>(&mut self, attr_node: &AttrNode, attr_type: &AttrTypeKey)
	where
		Self: Sized;

	/// Java `boolean contains(AFlag flag)`.
	fn contains_a_flag(&self, flag: AFlag) -> bool;

	/// Java `<T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`.
	fn contains_i_jadx_attr_type(&self, type_: &AttrTypeKey) -> bool;

	/// Java `<T extends IJadxAttribute> T get(IJadxAttrType<T> type)`.
	/// Returns a clone of the stored handle (same object, `ptr_eq` holds), or `None` when absent.
	fn get<T: IJadxAttribute + 'static>(&self, type_: &AttrTypeKey) -> Option<AttrRef<T>>
	where
		Self: Sized;

	/// Java `IAnnotation getAnnotation(String cls)`. Java null result -> `None`.
	fn get_annotation(&self, cls: &JStr) -> Option<Shared<dyn IAnnotation>>;

	/// Java `<T> List<T> getAll(IJadxAttrType<AttrList<T>> type)`.
	/// PORTING.md resolved question 6: the list lives inside a shared `AttrList`, so the handle is
	/// returned (`None` for Java's `Collections.emptyList()`); callers read via `get()` and don't
	/// hold the guard across calls.
	fn get_all<T: 'static>(&self, type_: &AttrTypeKey) -> Option<AttrRef<AttrList<T>>>
	where
		Self: Sized;

	/// Java `void remove(AFlag flag)`.
	fn remove_a_flag(&mut self, flag: AFlag);

	/// Java `<T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`.
	fn remove_i_jadx_attr_type(&mut self, type_: &AttrTypeKey);

	/// Java `void removeAttr(IJadxAttribute attr)`.
	fn remove_attr(&mut self, attr: &AttrRef<dyn IJadxAttribute>);

	/// Java `void clearAttributes()`.
	fn clear_attributes(&mut self);

	/// Java `List<String> getAttributesStringsList()`.
	fn get_attributes_strings_list(&self, cx: &Ctx<'_>) -> JList<JStr>;

	/// Java `String getAttributesString()`.
	fn get_attributes_string(&self, cx: &Ctx<'_>) -> JStr;

	/// Java `boolean isAttrStorageEmpty()`.
	fn is_attr_storage_empty(&self) -> bool;
}
