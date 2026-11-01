// Ported from jadx-core/src/main/java/jadx/api/ResourceFileContainer.java

use crate::api::resource_file::{ResourceFile, ResourceFileKind};
use crate::api::resource_type::ResourceType;
use crate::core::xmlgen::res_container::ResContainer;
use crate::java::JStr;

// NOTE (guide gap): `ResContainer` is handed out by `loadContent()` as an owned value (the base
// `ResourceFile::load_content(&self) -> ResContainer`). Java returns the same reference; this
// port clones the stored container, which needs `ResContainer: Clone` (res_container.rs). Java
// callers only read it (`ResourcesSaver`, `AndroidGradleGenerator`, `AndroidManifestParser`).

/// Java `public class ResourceFileContainer extends ResourceFile`. Subclass data of
/// `ResourceFileKind::ResourceFileContainer` (PORTING.md resolved question 5).
/// `Clone` so that `ResourceFile` (whose kind enum holds this, boxed) can be `Clone`, which
/// `ResContainer: Clone` needs via `ResData::ResLink(ResourceFile)`.
#[derive(Clone)]
pub struct ResourceFileContainer {
	/// Java `private final ResContainer container`.
	container: ResContainer,
}

impl ResourceFileContainer {
	/// Java `public ResourceFileContainer(String name, ResourceType type, ResContainer container)`:
	/// `super(null, name, type)` (no decompiler), then stores `container`. Boxed: the kind variant
	/// holds `Box<ResourceFileContainer>` to break the ResourceFile -> ResContainer size cycle.
	pub fn new(name: JStr, type_: ResourceType, container: ResContainer) -> ResourceFile {
		ResourceFile::new_kind(
			ResourceFileKind::ResourceFileContainer(Box::new(ResourceFileContainer { container })),
			None,
			name,
			type_,
		)
	}

	/// Java `@Override public ResContainer loadContent()`, body of the override. Called from
	/// `ResourceFile::load_content` after it has dispatched on the kind.
	pub(crate) fn load_content(this: &ResourceFile) -> ResContainer {
		let ResourceFileKind::ResourceFileContainer(sub) = &this.kind else {
			panic!("ClassCastException: ResourceFile is not a ResourceFileContainer");
		};
		sub.container.clone()
	}
}
