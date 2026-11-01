// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/IAttributeNode.java

use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
// TYPES.tsv: IJadxAttrType -> AttrTypeKey. port-map.tsv: IJadxAttrType.java ->
// jadx-input-api/src/api/plugins/input/data/attributes/i_jadx_attr_type.rs.
// PORTING.md:27-31 derives the replacement type's module from that Java file's mapped path.
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_node::AttrNode;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, Shared};
use crate::java::jstr::JStr;
use crate::java::list::JList;

/// Java `interface IAttributeNode` (open implementors -> Rust trait).
///
/// Attribute objects are shared handles; copying them must preserve Java object identity.
/// Rendering can dereference body-backed attributes and therefore also takes `cx`.
/// Arena callers must re-fetch the node by ID rather than retain a node borrow across calls.
///
/// GUIDE-GAP (IAttributeNode.java:9): the guide supplies neither a polymorphic reference covering
/// root/body/value implementors nor its subtype-specific Java equality/hash dispatch. Retained
/// heterogeneous references (ErrorsCounter.java:25,27) remain blocked. `Self: Sized` on generic
/// methods permits a trait object for the non-generic operations only; it is not a replacement
/// for that reference contract or for typed generic calls through such references.
pub trait IAttributeNode {
	/// Java `void add(AFlag flag)`.
	fn add_a_flag(&mut self, flag: AFlag);

	/// Java `void addAttr(IJadxAttribute attr)`.
	fn add_attr_i_jadx_attribute(&mut self, attr: AttrRef<dyn IJadxAttribute>);

	/// Java `void addAttrs(List<IJadxAttribute> list)`.
	/// The caller's list is only iterated (not stored), so it is borrowed.
	fn add_attrs(&mut self, list: &[AttrRef<dyn IJadxAttribute>]);

	/// Java `<T> void addAttr(IJadxAttrType<AttrList<T>> type, T obj)`.
	fn add_attr_i_jadx_attr_type_t<T: 'static>(&mut self, type_: Option<&AttrTypeKey>, obj: T)
	where
		Self: Sized;

	/// Java `void copyAttributesFrom(AttrNode attrNode)`.
	/// BLOCKED: this borrowed signature cannot express source == destination. Do not snapshot the
	/// source or wrap arena nodes in Shared; the mixed-scope reference contract is unspecified.
	fn copy_attributes_from_attr_node(&mut self, attr_node: &AttrNode) {
		todo!("IAttributeNode.java:19: needs identity-bearing receiver/source references and context dispatch allowing self-copy without overlapping node borrows");
	}

	/// Java `<T extends IJadxAttribute> void copyAttributeFrom(AttrNode attrNode, AType<T> attrType)`.
	/// BLOCKED for the same aliasing case as copy_attributes_from_attr_node.
	fn copy_attribute_from(&mut self, attr_node: &AttrNode, attr_type: Option<&AttrTypeKey>) {
		todo!("IAttributeNode.java:21: needs identity-bearing receiver/source references allowing self-copy; copy the existing attribute handle, not its value");
	}

	/// Java `<T extends IJadxAttribute> void rewriteAttributeFrom(AttrNode attrNode, AType<T> attrType)`.
	/// AttrNode.java:77-78 removes first and only then reads the source. With identical receiver
	/// and source, the attribute stays absent; an eagerly captured source changes that behavior.
	fn rewrite_attribute_from(&mut self, attr_node: &AttrNode, attr_type: Option<&AttrTypeKey>) {
		todo!("IAttributeNode.java:23: needs identity-bearing receiver/source references; remove from destination before resolving and looking up the source attribute");
	}

	/// Java `boolean contains(AFlag flag)`. A null flag is absent, not an NPE.
	fn contains_a_flag(&self, flag: Option<AFlag>) -> bool;

	/// Java `<T extends IJadxAttribute> boolean contains(IJadxAttrType<T> type)`.
	/// Null is a valid identity-map lookup key.
	fn contains_i_jadx_attr_type(&self, type_: Option<&AttrTypeKey>) -> bool;

	/// Java `<T extends IJadxAttribute> T get(IJadxAttrType<T> type)`.
	/// Returns the existing shared handle, or None when absent, including null-key lookups.
	fn get<T: IJadxAttribute + ?Sized + 'static>(&self, type_: Option<&AttrTypeKey>) -> Option<AttrRef<T>>
	where
		Self: Sized;

	/// Java `IAnnotation getAnnotation(String cls)`.
	/// Both the map lookup key and the result may be null. Clone the reference, not the annotation.
	fn get_annotation(&self, cls: Option<&JStr>) -> Option<Shared<dyn IAnnotation>>;

	/// Java `<T> List<T> getAll(IJadxAttrType<AttrList<T>> type)`.
	/// Required contract: a read-only view of the backing list, or an empty slice when absent;
	/// callers re-read the owner across mutations (PORTING.md). No element copying/Clone bound.
	/// BLOCKED: Shared::get returns a MutexGuard, so a slice cannot outlive that temporary guard.
	/// This signature records the required borrowed result; it does not implement a live view.
	fn get_all<T: 'static>(&self, type_: Option<&AttrTypeKey>) -> &[T]
	where
		Self: Sized,
	{
		todo!("IAttributeNode.java:33: needs crate::ir::Shared read-only list projection/live-view facility retaining the AttrList handle and guard lifetime; never return an owned snapshot");
	}

	/// Java `void remove(AFlag flag)`. Removing a null flag is a no-op.
	fn remove_a_flag(&mut self, flag: Option<AFlag>);

	/// Java `<T extends IJadxAttribute> void remove(IJadxAttrType<T> type)`.
	/// Null must be passed through to the underlying identity-map removal.
	fn remove_i_jadx_attr_type(&mut self, type_: Option<&AttrTypeKey>);

	/// Java `void removeAttr(IJadxAttribute attr)`.
	/// Empty storage ignores null; nonempty storage dereferences it (NPE).
	fn remove_attr(&mut self, attr: Option<&AttrRef<dyn IJadxAttribute>>);

	/// Java `void clearAttributes()`.
	fn clear_attributes(&mut self);

	/// Java `List<String> getAttributesStringsList()`.
	/// Resolve body-backed attribute objects through cx; do not render IDs/debug text.
	fn get_attributes_strings_list(&self, cx: &Ctx<'_>) -> JList<JStr>;

	/// Java `String getAttributesString()`.
	fn get_attributes_string(&self, cx: &Ctx<'_>) -> JStr;

	/// Java `boolean isAttrStorageEmpty()`.
	fn is_attr_storage_empty(&self) -> bool;
}
