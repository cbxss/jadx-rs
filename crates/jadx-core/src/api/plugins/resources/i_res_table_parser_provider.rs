// Ported from jadx-core/src/main/java/jadx/api/plugins/resources/IResTableParserProvider.java

use crate::api::resource_file::ResourceFile;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::xmlgen::i_res_table_parser::IResTableParser;
use crate::ir::Shared;

/// Java `public interface IResTableParserProvider`.
///
/// Interface with open implementors (`ResTableBinaryParserProvider`, plugins), so it is a `trait`
/// (PORTING.md: interface with open impls). TYPES.tsv: scope `value`, equality `identity`, so the
/// parser it hands out is a `Shared<dyn IResTableParser>` handle (PORTING.md rule 9).
///
/// `init` is Java's optional hook with an empty default body. It takes `&mut self` because the
/// implementor stores state from it (`ResTableBinaryParserProvider.root = root`), and
/// `root: &mut RootNode` because `RootNode` is the root-scope object the caller passes in
/// (same shape as `JadxPreparePass::init`).
///
/// `get_parser` takes `&self`: the Java contract only checks the file and returns a parser, so it
/// does not mutate the provider. Implementors that need to mutate inside it use interior mutability.
/// It also takes `root: &RootNode`: Java implementors (`ResTableBinaryParserProvider`) keep the
/// `RootNode` from `init` in a field and read it here, but OWNERSHIP.tsv gives `RootNode` the
/// `/*&RootNode param*/` placeholder (never stored), so the root is passed in instead. The only
/// caller, `ResourcesLoader.decodeTable`, already has the root.
///
/// `JavaObject` supertrait: PORTING.md "Erased values" (`ResourcesLoader.init` prints
/// `"Failed to init res table provider: " + provider`). Every implementor writes its own
/// `java_object!` line.
pub trait IResTableParserProvider: crate::java::object::JavaObject {
	/// Java `default void init(RootNode root) { }`
	fn init(&mut self, _root: &mut RootNode) {
		// optional
	}

	/// Java `@Nullable IResTableParser getParser(ResourceFile resFile)`.
	/// `None` when the file is not of the expected format.
	fn get_parser(&self, root: &RootNode, res_file: &ResourceFile) -> Option<Shared<dyn IResTableParser>>;
}
