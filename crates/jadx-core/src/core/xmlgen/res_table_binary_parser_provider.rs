// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResTableBinaryParserProvider.java

use crate::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use crate::api::resource_file::ResourceFile;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::xmlgen::i_res_table_parser::IResTableParser;
use crate::core::xmlgen::res_table_binary_parser::ResTableBinaryParser;
use crate::ir::Shared;
use crate::java::object::ObjectIdentity;
use crate::java::JStr;

/// Java `public class ResTableBinaryParserProvider implements IResTableParserProvider`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`). Java's only field,
/// `private RootNode root`, is assigned by `init` and read by `getParser` to build the parser.
/// OWNERSHIP.tsv gives `RootNode` the `/*&RootNode param*/` placeholder (not stored; passed as a
/// parameter), so the struct does not hold it: `IResTableParserProvider::get_parser` receives the
/// root as a parameter instead.
pub struct ResTableBinaryParserProvider {
	/// Non-Java field: identity for `Object.toString()` (read by `ResourcesLoader.init`'s error
	/// message, which prints the provider).
	java_identity: ObjectIdentity,
}

crate::java_object!(ResTableBinaryParserProvider, "jadx.core.xmlgen.ResTableBinaryParserProvider", identity = java_identity);

impl ResTableBinaryParserProvider {
	/// Java implicit default constructor (no explicit constructor in the class).
	pub fn new() -> ResTableBinaryParserProvider {
		ResTableBinaryParserProvider {
			java_identity: ObjectIdentity::new(),
		}
	}
}

impl IResTableParserProvider for ResTableBinaryParserProvider {
	/// Java `public void init(RootNode root) { this.root = root; }`
	fn init(&mut self, root: &mut RootNode) {
		// JAVA: this.root = root; — not stored (OWNERSHIP.tsv `/*&RootNode param*/`); the root now
		// comes in as a `get_parser` parameter.
		let _ = root;
	}

	/// Java `public @Nullable IResTableParser getParser(ResourceFile resFile)`
	fn get_parser(&self, root: &RootNode, res_file: &ResourceFile) -> Option<Shared<dyn IResTableParser>> {
		let file_name = res_file.get_original_name();
		if !file_name.ends_with(&JStr::from(".arsc")) {
			return None;
		}
		// JAVA: return new ResTableBinaryParser(root);
		let parser: ResTableBinaryParser = ResTableBinaryParser::new_root_node(root);
		Some(Shared::new(parser).upcast(|a| a as _))
	}
}
