// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/load/LoadMappingsPass.java

use std::path::Path;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::plugins::pass::impl_::simple_jadx_pass_info::SimpleJadxPassInfo;
use jadx_core::api::plugins::pass::jadx_pass::JadxPass;
use jadx_core::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use jadx_core::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use jadx_core::api::plugins::pass::types::jadx_prepare_pass::{JadxPreparePass, TYPE};
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use jadx_core::ir::{AttrRef, Shared};
use jadx_java::java::exceptions::{self, java_try, EXCEPTION};
use jadx_java::java::{JList, JResult, JStr};
use jadx_java::jthrow;

use crate::ext::mapping_io::adapter::mapping_source_ns_switch::MappingSourceNsSwitch;
use crate::ext::mapping_io::mapping_reader;
use crate::ext::mapping_io::mapping_util;
use crate::ext::mapping_io::tree::mapping_tree_view::MappingTreeView;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;
use crate::ext::mapping_io::tree::visitable_mapping_tree::VisitableMappingTree;
use crate::plugins::mappings::rename_mappings_data::RenameMappingsData;
use crate::plugins::mappings::rename_mappings_options::RenameMappingsOptions;

/// Java `public class LoadMappingsPass implements JadxPreparePass`.
pub struct LoadMappingsPass {
	// JAVA: `private final RenameMappingsOptions options`: the same options object the plugin
	// registers with the plugin context (its setters run when options are applied), so it is a
	// shared handle like `KotlinSourceDebugExtensionPass.options`.
	options: Shared<RenameMappingsOptions>,
}

impl LoadMappingsPass {
	/// Java `public LoadMappingsPass(RenameMappingsOptions options)`.
	pub fn new(options: Shared<RenameMappingsOptions>) -> LoadMappingsPass {
		LoadMappingsPass { options }
	}

	/// Java `private MappingTreeView loadMapping(JadxArgs args)`.
	fn load_mapping(&self, args: &JadxArgs) -> MappingTreeView {
		let r: JResult<MappingTreeView> = java_try(|| {
			let mappings_path: Option<&Path> = args.get_user_renames_mappings_path().map(|p| p.as_path());
			let mut mapping_tree: VisitableMappingTree = MemoryMappingTree::new();
			// JAVA: `MappingReader.read(null, ...)` throws an NPE inside the try (caught below like
			// any other Exception).
			let mappings_path: &Path = mappings_path.expect("NPE: mappingsPath");
			let format = self.options.get_ref().get_format();
			mapping_reader::read_path_mapping_format_mapping_visitor(mappings_path, format, &mut mapping_tree)?;
			if mapping_tree.get_src_namespace().is_none() {
				mapping_tree.set_src_namespace(mapping_util::NS_SOURCE_FALLBACK.clone());
			}
			// JAVA: `mappingTree.getDstNamespaces() == null` unreachable — mapping-io 0.8.0
			// `MemoryMappingTree.dstNamespaces` is never null (initially `Collections.emptyList()`).
			if mapping_tree.get_dst_namespaces().is_empty() {
				mapping_tree.set_dst_namespaces(JList::singleton_list(mapping_util::NS_TARGET_FALLBACK.clone()));
			} else if mapping_tree.get_dst_namespaces().len() > 1 {
				jthrow!(
					JADX_RUNTIME_EXCEPTION,
					"JADX only supports mappings with just one destination namespace! The provided ones have {}.",
					mapping_tree.get_dst_namespaces().len() as i32
				);
			}
			if self.options.get_ref().is_invert() {
				let mut inverted_mapping_tree: VisitableMappingTree = MemoryMappingTree::new();
				let dst_namespace: JStr = mapping_tree.get_dst_namespaces()[0].clone();
				{
					let mut switch = MappingSourceNsSwitch::new(&mut inverted_mapping_tree, dst_namespace);
					mapping_tree.accept_mapping_visitor(&mut switch)?;
				}
				return Ok(MappingTreeView::new(inverted_mapping_tree));
			}
			Ok(MappingTreeView::new(mapping_tree))
		});
		match r {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => exceptions::throw(jadx_runtime_exception::new_string_throwable(
				Some(JStr::from("Failed to load mappings")),
				Some(e),
			)),
			Err(e) => exceptions::throw(e),
		}
	}
}

impl JadxPass for LoadMappingsPass {
	/// Java `public JadxPassInfo getInfo()`: a new info object on every call.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		Shared::new(SimpleJadxPassInfo::new_string_string(
			JStr::from("LoadMappings"),
			JStr::from("Load mappings file"),
		))
		.upcast(|a| a as _)
	}

	/// Java default `JadxPreparePass.getPassType()`: `return TYPE;`.
	fn get_pass_type(&self) -> JadxPassType {
		TYPE.clone()
	}

	/// Java cast `(JadxPreparePass) p` (`RootNode.mergePasses`).
	// JAVA: same `downcast` shape as `KotlinSourceDebugExtensionPass` (the `_as_any` closure is
	// never called).
	fn as_prepare_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxPreparePass>> {
		this.downcast::<LoadMappingsPass>(|_| &()).map(|s| s.upcast(|a| a as _))
	}
}

impl JadxPreparePass for LoadMappingsPass {
	/// Java `public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) {
		// JAVA: `root.getArgs()`; the args guard is dropped before the root attributes are written.
		let mappings: MappingTreeView = {
			let args = root.get_args();
			self.load_mapping(&args)
		};
		let attr: AttrRef<RenameMappingsData> = Shared::new(RenameMappingsData::new(mappings));
		root.get_attributes_mut().add_i_jadx_attribute(attr.upcast(|a| a as _));
	}
}
