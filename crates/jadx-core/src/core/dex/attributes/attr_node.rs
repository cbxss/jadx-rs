// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AttrNode.java

//! Java `public abstract class AttrNode implements IAttributeNode`.
//!
//! OWNERSHIP.tsv prescribes `storage: AttributeStorage`. The base storage port does not yet
//! represent the `EmptyAttrStorage` singleton, its identity or its virtual dispatch; operations
//! requiring that contract are blocked explicitly rather than introducing a different field type.
//!
//! Attribute objects are shared `AttrRef` handles. Ordinary storage operations are value-only,
//! but rendering may reach arena-owned objects and therefore requires `Ctx`.
//! Subclasses embedding this base can explicitly implement the interface with the crate-local
//! `forward_attribute_node!(Subclass, base_field)` macro; embedding alone is not trait conformance.

use crate::api::comments_level::CommentsLevel;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attribute_storage::AttributeStorage;
use crate::core::dex::attributes::nodes::jadx_comments_attr::JadxCommentsAttr;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, Shared};
use crate::java::{JList, JStr, JStrBuilder};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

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
		AttrNode {
			storage: todo!("AttrNode.java:15-17: needs AttributeStorage's base-fields-plus-kind hierarchy and shared EmptyAttrStorage.INSTANCE identity for EMPTY_ATTR_STORAGE and the storage field initializer"),
		}
	}

	/// Java `@Override public void add(AFlag flag)`.
	pub fn add_a_flag(&mut self, flag: AFlag) {
		self.init_storage().add_a_flag(flag);
		if consts::DEBUG_ATTRIBUTES {
			let mut sb = JStrBuilder::new();
			sb.append_str("Add flag ");
			sb.append(&flag.to_jstring());
			sb.append_str(" at ");
			sb.append(&utils::current_stack_trace_int(2));
			self.add_debug_comment(sb.build());
		}
	}

	/// Java `@Override public void addAttr(IJadxAttribute attr)`.
	pub fn add_attr_i_jadx_attribute(&mut self, attr: AttrRef<dyn IJadxAttribute>) {
		self.init_storage().add_i_jadx_attribute(attr);
		if consts::DEBUG_ATTRIBUTES {
			// Java: "Add attribute " + attr.getClass().getSimpleName() + ": " + attr + " at "
			//       + Utils.currentStackTrace(2)
			todo!("AttrNode.java:31-32: needs IJadxAttribute simple class name and context-aware toString() on dyn IJadxAttribute");
		}
	}

	/// Java `@Override public void addAttrs(List<IJadxAttribute> list)`.
	/// The list is only iterated, not stored.
	pub fn add_attrs(&mut self, list: &[AttrRef<dyn IJadxAttribute>]) {
		if list.is_empty() {
			return;
		}
		self.init_storage().add_list(list);
	}

	/// Java `@Override public <T> void addAttr(IJadxAttrType<AttrList<T>> type, T obj)`.
	pub fn add_attr_i_jadx_attr_type_t<T: 'static>(&mut self, type_: Option<&AttrTypeKey>, obj: T) {
		let _store = self.init_storage();
		// AttributeStorage currently requires T: Clone, unlike Java and IAttributeNode.
		todo!("AttrNode.java:45-46: needs AttributeStorage::add_i_jadx_attr_type_t with nullable attribute keys and the shared JList/AttrRef contract without copying elements or requiring T: Clone (AttributeStorage.java:64-70)");
		if consts::DEBUG_ATTRIBUTES {
			// Java: "Add attribute " + obj + " at " + Utils.currentStackTrace(2)
			todo!("AttrNode.java:47-48: needs context-aware toString() of the generic AttrList element T");
		}
	}

	/// Java `public <T> void addAttr(IJadxAttrType<AttrList<T>> type, List<T> list)`.
	/// PORTING.md: caller-supplied list stored by reference -> take ownership.
	pub fn add_attr_i_jadx_attr_type_list<T: 'static>(&mut self, type_: Option<&AttrTypeKey>, list: JList<T>) {
		let _store = self.init_storage();
		todo!("AttrNode.java:52-53: needs AttributeStorage::add_attr_list accepting nullable attribute keys and JList<T> without T: Clone, preserving AttrList's live JList and modCount rather than copying generic elements (AttributeStorage.java:73-79)");
	}

	/// Java `@Override public void copyAttributesFrom(AttrNode attrNode)`.
	/// `AttributeStorage.addAll` clones attribute handles, not attribute objects.
	pub fn copy_attributes_from_attr_node(&mut self, attr_node: &AttrNode) {
		let copy_from = &attr_node.storage;
		if !copy_from.is_empty() {
			self.init_storage().add_all(copy_from);
		}
	}

	/// Java `@Override public <T extends IJadxAttribute> void copyAttributeFrom(AttrNode attrNode,
	/// AType<T> attrType)`.
	pub fn copy_attribute_from(&mut self, attr_node: &AttrNode, attr_type: Option<&AttrTypeKey>) {
		let attr = attr_node.get_erased(attr_type);
		if let Some(attr) = attr {
			self.add_attr_i_jadx_attribute(attr);
		}
	}

	/// Remove attribute in this node, add copy from other if exists.
	/// Java `@Override public <T extends IJadxAttribute> void rewriteAttributeFrom(AttrNode
	/// attrNode, AType<T> attrType)`.
	pub fn rewrite_attribute_from(&mut self, attr_node: &AttrNode, attr_type: Option<&AttrTypeKey>) {
		self.remove_i_jadx_attr_type(attr_type);
		self.copy_attribute_from(attr_node, attr_type);
	}

	/// Java `private AttributeStorage initStorage()`.
	fn init_storage(&mut self) -> &mut AttributeStorage {
		if todo!("AttrNode.java:82-83: needs AttributeStorage identity comparison with the shared EMPTY_ATTR_STORAGE singleton") {
			self.storage = AttributeStorage::new();
		}
		&mut self.storage
	}

	/// Java `private void unloadIfEmpty()`.
	fn unload_if_empty(&mut self) {
		if self.storage.is_empty()
			&& todo!("AttrNode.java:91: needs AttributeStorage identity comparison storage != EMPTY_ATTR_STORAGE")
		{
			self.storage = todo!("AttrNode.java:92: needs assignment of the shared base-typed EMPTY_ATTR_STORAGE singleton");
		}
	}

	/// Java `@Override public boolean contains(AFlag flag)`.
	pub fn contains_a_flag(&self, flag: Option<AFlag>) -> bool {
		self.storage.contains_a_flag(flag)
	}

	/// Java `@Override public <T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`.
	pub fn contains_i_jadx_attr_type(&self, type_: Option<&AttrTypeKey>) -> bool {
		self.storage.contains_i_jadx_attr_type(type_)
	}

	/// Java `@Override public <T extends IJadxAttribute> T get(IJadxAttrType<T> type)`.
	/// Typed storage lookup preserves the shared handle; its downcast is blocked in storage
	/// until `crate::ir::Shared` supports identity-preserving downcasting.
	pub fn get<T: IJadxAttribute + 'static>(&self, type_: Option<&AttrTypeKey>) -> Option<AttrRef<T>> {
		self.storage.get::<T>(type_)
	}

	/// Java AttrNode.java:66 erases the generic result to IJadxAttribute without copying it.
	/// Keep this separate from the Sized typed getter; `get::<dyn IJadxAttribute>` cannot call
	/// the current AttributeStorage::get contract.
	fn get_erased(&self, _type_: Option<&AttrTypeKey>) -> Option<AttrRef<dyn IJadxAttribute>> {
		todo!("AttrNode.java:66: needs AttributeStorage erased attribute lookup returning a clone of the existing AttrRef<dyn IJadxAttribute> handle, without a Sized downcast or new allocation (AttributeStorage.java:98-99)")
	}

	/// Java `@Override public IAnnotation getAnnotation(String cls)`; Java null -> None.
	pub fn get_annotation(&self, _cls: Option<&JStr>) -> Option<Shared<dyn IAnnotation>> {
		todo!("AttrNode.java:112-113: needs AttributeStorage::get_annotation accepting a nullable JStr and returning the existing Shared<dyn IAnnotation> reference, matching IAttributeNode without cloning annotation values");
	}

	/// Java `@Override public <T> List<T> getAll(IJadxAttrType<AttrList<T>> type)`.
	/// The borrowed signature records the required read-only access but is todo-blocked: a slice
	/// cannot outlive the temporary Shared guard. The live-view capability must retain the original
	/// AttrList even after node removal; it must never re-resolve a replacement list by type key.
	/// Callers mutating an owner must re-fetch list access each step per PORTING.md.
	pub fn get_all<T: 'static>(&self, _type_: Option<&AttrTypeKey>) -> &[T] {
		todo!("AttrNode.java:117-118: needs crate::java read-only live-list projection retaining the original AttrRef<AttrList<T>> and guard lifetime, immutable empty-list support, and AttributeStorage forwarding without snapshots or T: Clone; updates and modCount must survive node removal (AttributeStorage.java:107-112)")
	}

	/// Java `@Override public void remove(AFlag flag)`.
	pub fn remove_a_flag(&mut self, flag: Option<AFlag>) {
		self.storage.remove_a_flag(flag);
		self.unload_if_empty();
	}

	/// Java `@Override public <T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`.
	pub fn remove_i_jadx_attr_type(&mut self, type_: Option<&AttrTypeKey>) {
		self.storage.remove_i_jadx_attr_type(type_);
		self.unload_if_empty();
	}

	/// Java `@Override public void removeAttr(IJadxAttribute attr)`.
	pub fn remove_attr(&mut self, _attr: Option<&AttrRef<dyn IJadxAttribute>>) {
		todo!("AttrNode.java:134-135: needs AttributeStorage::remove_i_jadx_attribute accepting null: ignore it when the attribute map is empty, otherwise dereference it and throw NPE (AttributeStorage.java:129-138)");
		self.unload_if_empty();
	}

	/// Java `@Override public void clearAttributes()`.
	pub fn clear_attributes(&mut self) {
		self.storage = todo!("AttrNode.java:140-141: needs assignment of the shared base-typed EMPTY_ATTR_STORAGE singleton");
	}

	/// Java `public void unloadAttributes()`.
	pub fn unload_attributes(&mut self) {
		if todo!("AttrNode.java:145: needs AttributeStorage identity comparison storage == EMPTY_ATTR_STORAGE") {
			return;
		}
		self.storage.unload_attributes();
		self.storage.clear_flags();
		self.unload_if_empty();
	}

	/// Java `@Override public List<String> getAttributesStringsList()`.
	pub fn get_attributes_strings_list(&self, cx: &Ctx<'_>) -> JList<JStr> {
		// AttributeStorage explicitly blocks erased rendering until the shared Ctx-aware
		// IJadxAttribute contract exists; it must not fall back to context-free strings.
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
		let comments_attr: AttrRef<JadxCommentsAttr> =
			match self.get::<JadxCommentsAttr>(Some(&a_type::JADX_COMMENTS)) {
				Some(comments_attr) => comments_attr,
				None => {
					// Java: commentsAttr = new JadxCommentsAttr(); initStorage().add(commentsAttr);
					// the stored handle must alias commentsAttr as an AttrRef<dyn IJadxAttribute>.
					let _comments_attr: AttrRef<JadxCommentsAttr> = AttrRef::new(JadxCommentsAttr::new());
					todo!("AttrNode.java:171-172: needs crate::ir::Shared unsized coercion AttrRef<JadxCommentsAttr> -> AttrRef<dyn IJadxAttribute>")
				}
			};
		comments_attr.get().add_comments_level_string(CommentsLevel::DEBUG, msg);
	}
}

/// Explicit interface forwarding for this base and subclasses embedding it. Each listed field
/// traverses one base part, e.g. `forward_attribute_node!(LineAttrNode, attr_node)`.
/// Arena callers still re-fetch node data by ID rather than retaining borrows across calls.
macro_rules! forward_attribute_node {
	($node:ty $(, $base:ident)* $(,)?) => {
		impl $crate::core::dex::attributes::i_attribute_node::IAttributeNode for $node {
			fn add_a_flag(&mut self, flag: $crate::core::dex::attributes::a_flag::AFlag) {
				$crate::core::dex::attributes::attr_node::AttrNode::add_a_flag(&mut self$(.$base)*, flag);
			}

			fn add_attr_i_jadx_attribute(&mut self, attr: $crate::ir::AttrRef<dyn jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute>) {
				$crate::core::dex::attributes::attr_node::AttrNode::add_attr_i_jadx_attribute(&mut self$(.$base)*, attr);
			}

			fn add_attrs(&mut self, list: &[$crate::ir::AttrRef<dyn jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute>]) {
				$crate::core::dex::attributes::attr_node::AttrNode::add_attrs(&mut self$(.$base)*, list);
			}

			fn add_attr_i_jadx_attr_type_t<T: 'static>(&mut self, type_: Option<&jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey>, obj: T) {
				$crate::core::dex::attributes::attr_node::AttrNode::add_attr_i_jadx_attr_type_t(&mut self$(.$base)*, type_, obj);
			}

			fn copy_attributes_from_attr_node(&mut self, attr_node: &$crate::core::dex::attributes::attr_node::AttrNode) {
				$crate::core::dex::attributes::attr_node::AttrNode::copy_attributes_from_attr_node(&mut self$(.$base)*, attr_node);
			}

			fn copy_attribute_from(&mut self, attr_node: &$crate::core::dex::attributes::attr_node::AttrNode, attr_type: Option<&jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey>) {
				$crate::core::dex::attributes::attr_node::AttrNode::copy_attribute_from(&mut self$(.$base)*, attr_node, attr_type);
			}

			fn rewrite_attribute_from(&mut self, attr_node: &$crate::core::dex::attributes::attr_node::AttrNode, attr_type: Option<&jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey>) {
				$crate::core::dex::attributes::attr_node::AttrNode::rewrite_attribute_from(&mut self$(.$base)*, attr_node, attr_type);
			}

			fn contains_a_flag(&self, flag: Option<$crate::core::dex::attributes::a_flag::AFlag>) -> bool {
				$crate::core::dex::attributes::attr_node::AttrNode::contains_a_flag(&self$(.$base)*, flag)
			}

			fn contains_i_jadx_attr_type(&self, type_: Option<&jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey>) -> bool {
				$crate::core::dex::attributes::attr_node::AttrNode::contains_i_jadx_attr_type(&self$(.$base)*, type_)
			}

			fn get<T: jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute + ?Sized + 'static>(&self, _type_: Option<&jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey>) -> Option<$crate::ir::AttrRef<T>>
			where
				Self: Sized,
			{
				todo!("AttrNode.java:107-108: needs crate::ir::Shared identity-preserving typed/erased lookup bridge for IAttributeNode's ?Sized getter; AttributeStorage::get requires Sized and cannot accept this generic T");
			}

			fn get_annotation(&self, cls: Option<&$crate::java::JStr>) -> Option<$crate::ir::Shared<dyn jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation>> {
				$crate::core::dex::attributes::attr_node::AttrNode::get_annotation(&self$(.$base)*, cls)
			}

			fn get_all<T: 'static>(&self, type_: Option<&jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey>) -> &[T]
			where
				Self: Sized,
			{
				$crate::core::dex::attributes::attr_node::AttrNode::get_all::<T>(&self$(.$base)*, type_)
			}

			fn remove_a_flag(&mut self, flag: Option<$crate::core::dex::attributes::a_flag::AFlag>) {
				$crate::core::dex::attributes::attr_node::AttrNode::remove_a_flag(&mut self$(.$base)*, flag);
			}

			fn remove_i_jadx_attr_type(&mut self, type_: Option<&jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey>) {
				$crate::core::dex::attributes::attr_node::AttrNode::remove_i_jadx_attr_type(&mut self$(.$base)*, type_);
			}

			fn remove_attr(&mut self, attr: Option<&$crate::ir::AttrRef<dyn jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute>>) {
				$crate::core::dex::attributes::attr_node::AttrNode::remove_attr(&mut self$(.$base)*, attr);
			}

			fn clear_attributes(&mut self) {
				$crate::core::dex::attributes::attr_node::AttrNode::clear_attributes(&mut self$(.$base)*);
			}

			fn get_attributes_strings_list(&self, cx: &$crate::ir::context::Ctx<'_>) -> $crate::java::JList<$crate::java::JStr> {
				$crate::core::dex::attributes::attr_node::AttrNode::get_attributes_strings_list(&self$(.$base)*, cx)
			}

			fn get_attributes_string(&self, cx: &$crate::ir::context::Ctx<'_>) -> $crate::java::JStr {
				$crate::core::dex::attributes::attr_node::AttrNode::get_attributes_string(&self$(.$base)*, cx)
			}

			fn is_attr_storage_empty(&self) -> bool {
				$crate::core::dex::attributes::attr_node::AttrNode::is_attr_storage_empty(&self$(.$base)*)
			}
		}
	};
}

pub(crate) use forward_attribute_node;
forward_attribute_node!(AttrNode);
