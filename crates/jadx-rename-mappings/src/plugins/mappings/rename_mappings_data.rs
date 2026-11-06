// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/RenameMappingsData.java

use std::sync::LazyLock;

use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::context::{Attr, Ctx};
use jadx_core::ir::AttrRef;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::{self, AttrTypeKey};
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_java::java::object::object_to_string;
use jadx_java::java::JStr;

use crate::ext::mapping_io::tree::mapping_tree_view::MappingTreeView;

/// Java `private static final IJadxAttrType<RenameMappingsData> DATA = IJadxAttrType.create();`
///
/// One cached key per constant (identity lookups), PORTING.md rule 9.
static DATA: LazyLock<AttrTypeKey> = LazyLock::new(i_jadx_attr_type::create);

/// Java `public class RenameMappingsData implements IJadxAttribute`.
///
/// No `toString` / `toAttrString` override and no `equals` / `hashCode`: identity equality, text
/// is `Object.toString()` (trait defaults). Stored on the root as `AttrRef<RenameMappingsData>`.
pub struct RenameMappingsData {
	/// Java `private final MappingTreeView mappings` (non-null; shared handle to the same tree
	/// object the load pass built).
	mappings: MappingTreeView,
}

jadx_java::java_object!(RenameMappingsData, "jadx.plugins.mappings.RenameMappingsData");

impl RenameMappingsData {
	/// Java `public static @Nullable RenameMappingsData getData(RootNode root)`.
	pub fn get_data(root: &RootNode) -> Option<AttrRef<RenameMappingsData>> {
		root.get_attributes().get::<RenameMappingsData>(&DATA)
	}

	/// Java `public static @Nullable MappingTreeView getTree(RootNode root)`.
	pub fn get_tree(root: &RootNode) -> Option<MappingTreeView> {
		let data = RenameMappingsData::get_data(root);
		match data {
			None => None,
			Some(data) => Some(data.get_ref().get_mappings()),
		}
	}

	/// Java `public RenameMappingsData(MappingTreeView mappings)`.
	pub fn new(mappings: MappingTreeView) -> RenameMappingsData {
		RenameMappingsData { mappings }
	}

	/// Java `public MappingTreeView getMappings()`. Returns the shared handle (same tree object).
	pub fn get_mappings(&self) -> MappingTreeView {
		self.mappings.clone()
	}

	/// Java `public IJadxAttrType<RenameMappingsData> getAttrType()`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*DATA
	}
}

impl IJadxAttribute for RenameMappingsData {
	/// Java `getAttrType()` (`@Override`): delegates to the inherent method above.
	fn get_attr_type(&self) -> AttrTypeKey {
		RenameMappingsData::get_attr_type(self)
	}
	// `keepLoaded()` and `toAttrString()` keep the interface defaults (`false`,
	// `Object.toString()`).
}

/// Core attribute view (`ir/context.rs` `Attr`): Java's `toAttrString()` default is `toString()`,
/// not overridden here, so `Object.toString()`.
impl Attr for RenameMappingsData {
	fn trace(&self, _m: &mut jadx_core::ir::sweep::Marker) {}
	// JAVA-NONDET: Object.toString() prints the per-run identity hash.
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		object_to_string(self)
	}
}
