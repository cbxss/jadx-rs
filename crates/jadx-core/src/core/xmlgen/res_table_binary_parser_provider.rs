// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResTableBinaryParserProvider.java

use crate::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use crate::api::resource_file::ResourceFile;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::xmlgen::i_res_table_parser::IResTableParser;
use crate::core::xmlgen::res_table_binary_parser::ResTableBinaryParser;
use crate::java::JStr;

/// Java `public class ResTableBinaryParserProvider implements IResTableParserProvider`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`). Java's only field,
/// `private RootNode root`, is assigned by `init` and read by `getParser` to build the parser.
/// OWNERSHIP.tsv gives `RootNode` the `/*&RootNode param*/` placeholder (not stored; passed as a
/// parameter), and a Rust struct cannot hold a `&RootNode` without a lifetime, so the struct has no
/// field. See `init` and `get_parser` for how the root is handled.
pub struct ResTableBinaryParserProvider;

impl ResTableBinaryParserProvider {
	/// Java implicit default constructor (no explicit constructor in the class).
	pub fn new() -> ResTableBinaryParserProvider {
		ResTableBinaryParserProvider
	}
}

impl IResTableParserProvider for ResTableBinaryParserProvider {
	/// Java `public void init(RootNode root) { this.root = root; }`
	fn init(&mut self, root: &RootNode) {
		// JAVA: this.root = root; — no field to store it in (see the struct doc). The root is
		// needed by `get_parser`, which carries the todo for it. Guide gap, see report.
		let _ = root;
	}

	/// Java `public @Nullable IResTableParser getParser(ResourceFile resFile)`
	fn get_parser(&self, res_file: &ResourceFile) -> Option<Box<dyn IResTableParser>> {
		let file_name = res_file.get_original_name();
		if !file_name.ends_with(&JStr::from(".arsc")) {
			return None;
		}
		// JAVA: return new ResTableBinaryParser(root); — `root` is the field set by init(), which
		// this port does not store (see the struct doc).
		Some(Box::new(ResTableBinaryParser::new_root_node(todo!(
			"ResTableBinaryParserProvider.java:23: root set by init() is not stored; the trait has no root parameter"
		))))
	}
}
