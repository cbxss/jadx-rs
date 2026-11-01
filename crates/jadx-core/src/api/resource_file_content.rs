// Ported from jadx-core/src/main/java/jadx/api/ResourceFileContent.java

use crate::api::i_code_info::ICodeInfo;
use crate::api::resource_file::{ResourceFile, ResourceFileKind};
use crate::api::resource_type::ResourceType;
use crate::core::xmlgen::res_container::{self, ResContainer};
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public class ResourceFileContent extends ResourceFile`.
///
/// Subclass data (PORTING.md resolved question 5): the variant payload of
/// `ResourceFileKind::ResourceFileContent` in `resource_file.rs`. The base's `ResourceFile` value
/// is built by `ResourceFileContent::new`; the override `loadContent()` is `load_content` below.
#[derive(Clone)]
pub struct ResourceFileContent {
	/// Java `private final ICodeInfo content`. TYPES.tsv: empty Rust column for the identity
	/// interface `ICodeInfo`, so the holder is `Shared<dyn ICodeInfo>` (PORTING.md rule 9).
	content: Shared<dyn ICodeInfo>,
}

impl ResourceFileContent {
	/// Java `public ResourceFileContent(String name, ResourceType type, ICodeInfo content)`.
	/// Subclass constructor: returns the base value (`super(null, name, type)`, rule 5).
	pub fn new(name: JStr, type_: ResourceType, content: Shared<dyn ICodeInfo>) -> ResourceFile {
		ResourceFile::new_kind(
			ResourceFileKind::ResourceFileContent(ResourceFileContent { content }),
			None,
			name,
			type_,
		)
	}

	/// Java `@Override public ResContainer loadContent()`. Dispatched from `ResourceFile::load_content`
	/// for the `ResourceFileContent` kind; takes the base object as `this` (rule 5).
	pub fn load_content(this: &ResourceFile) -> ResContainer {
		let ResourceFileKind::ResourceFileContent(data) = &this.kind else {
			panic!("ClassCastException: ResourceFile is not a ResourceFileContent")
		};
		res_container::text_resource(this.get_deobf_name().clone(), data.content.clone())
	}
}
