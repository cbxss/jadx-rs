// Ported from jadx-core/src/main/java/jadx/api/plugins/resources/IResContainerFactory.java

use crate::api::resource_file::ResourceFile;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::xmlgen::res_container::ResContainer;
use crate::java::exceptions::JResult;
use crate::java::io::InputStream;
use crate::java::object::JavaObject;

/// Java `public interface IResContainerFactory`.
///
/// Factory for `ResContainer`, registered by plugins through
/// `context.getResourcesLoader().addResContainerFactory()`. Open implementors (plugin code), so it
/// is a `trait` (PORTING.md: interface with open impls -> `trait`). TYPES.tsv: scope `value`,
/// equality `identity`, empty Rust column, so the factory is held as `Shared<dyn IResContainerFactory>`
/// by `IResourcesLoader::add_res_container_factory` (PORTING.md rule 9).
///
/// Both methods take `&mut self`: an implementor may keep state across calls (Java allows it),
/// and the factory is reached through `Shared::get()`.
///
/// `JavaObject` supertrait (PORTING.md 'Erased values'): `ResourcesLoader.init` logs the factory
/// via its un-overridden `toString()` (`object_to_string(&*factory)`). Every implementor writes its
/// own `java_object!` line.
pub trait IResContainerFactory: JavaObject {
	/// Java `default void init(RootNode root)`: optional init method.
	///
	/// Java's default body is empty; it is reproduced as an empty default body here. Root-scope
	/// calling convention: the root is taken as `&mut RootNode` (same shape as
	/// `JadxPreparePass::init`).
	fn init(&mut self, root: &mut RootNode) {
		let _ = root;
	}

	/// Java `@Nullable ResContainer create(ResourceFile resFile, InputStream inputStream) throws IOException`.
	///
	/// Checks if resource file is of expected format and tries to parse its content.
	/// Returns `Some(ResContainer)` if the file is of the expected format, `None` otherwise
	/// (Java `null`). `throws IOException` is a checked exception, so the result is `JResult`.
	/// The stream is read by the implementation, so it is taken as `&mut dyn InputStream`
	/// (same parameter shape as `common_file_utils::load_bytes_input_stream`).
	///
	/// Root-scope calling convention: Java implementors reach the root through state saved in
	/// `init(RootNode)` (e.g. the aab `ProtoTableResContainerFactory` hands it to
	/// `IResTableParserProvider.getParser` / `IResTableParser.decode`). OWNERSHIP.tsv gives
	/// `RootNode` the `/*&RootNode param*/` placeholder (never stored), so the Rust port passes
	/// the root on each call instead. The only caller, `ResourcesLoader.loadContent`, already has it.
	fn create(
		&mut self,
		root: &mut RootNode,
		res_file: &ResourceFile,
		input_stream: &mut dyn InputStream,
	) -> JResult<Option<ResContainer>>;
}
