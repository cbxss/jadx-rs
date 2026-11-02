// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/ResTableProtoParserProvider.java

use jadx_core::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use jadx_core::api::resource_file::ResourceFile;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::xmlgen::i_res_table_parser::IResTableParser;
use jadx_java::java::object::ObjectIdentity;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::aab::parsers::res_table_proto_parser::ResTableProtoParser;

/// Java `public class ResTableProtoParserProvider implements IResTableParserProvider`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`). Java's only field,
/// `private RootNode root`, is assigned by `init` and read by `getParser` to build the parser.
/// OWNERSHIP.tsv gives it `Option</*&RootNode param*/>` (not stored; passed as a parameter), so
/// the struct does not hold it: `IResTableParserProvider::get_parser` receives the root as a
/// parameter instead (same shape as `ResTableBinaryParserProvider`).
pub struct ResTableProtoParserProvider {
	/// Non-Java field: identity for `Object.toString()` (read by `ResourcesLoader.init`'s error
	/// message, which prints the provider).
	java_identity: ObjectIdentity,
}

jadx_java::java_object!(
	ResTableProtoParserProvider,
	"jadx.plugins.input.aab.ResTableProtoParserProvider",
	identity = java_identity
);

impl ResTableProtoParserProvider {
	/// Java implicit default constructor (no explicit constructor in the class).
	pub fn new() -> ResTableProtoParserProvider {
		ResTableProtoParserProvider {
			java_identity: ObjectIdentity::new(),
		}
	}
}

impl IResTableParserProvider for ResTableProtoParserProvider {
	/// Java `public void init(RootNode root) { this.root = root; }`
	fn init(&mut self, root: &mut RootNode) {
		// JAVA: this.root = root; — not stored (OWNERSHIP.tsv `/*&RootNode param*/`); the root now
		// comes in as a `get_parser` parameter.
		let _ = root;
	}

	/// Java `public @Nullable IResTableParser getParser(ResourceFile resFile)`
	fn get_parser(&self, root: &RootNode, res_file: &ResourceFile) -> Option<Shared<dyn IResTableParser>> {
		let file_name = res_file.get_original_name();
		if !file_name.ends_with(&JStr::from("resources.pb")) {
			return None;
		}
		// JAVA: return new ResTableProtoParser(root);
		let parser: ResTableProtoParser = ResTableProtoParser::new(root);
		Some(Shared::new(parser).upcast(|a| a as _))
	}
}
