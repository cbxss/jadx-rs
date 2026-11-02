// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/factories/ProtoTableResContainerFactory.java

use jadx_core::api::plugins::resources::i_res_container_factory::IResContainerFactory;
use jadx_core::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use jadx_core::api::resource_file::ResourceFile;
use jadx_core::api::resource_type::ResourceType;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::xmlgen::i_res_table_parser::IResTableParser;
use jadx_core::core::xmlgen::res_container::ResContainer;
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::InputStream;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

/// Java `public class ProtoTableResContainerFactory implements IResContainerFactory`.
/// TYPES.tsv: scope `value`, equality `identity`; held as `Shared<dyn IResContainerFactory>` by
/// the resources loader.
pub struct ProtoTableResContainerFactory {
	/// Java `private final IResTableParserProvider provider`. OWNERSHIP.tsv: `borrowed?`, scope
	/// `value`; the same provider instance is also registered with
	/// `IResourcesLoader.addResTableParserProvider` (`AabInputPlugin.init`), so it is an aliased
	/// `Shared` handle (PORTING.md rule 9).
	provider: Shared<dyn IResTableParserProvider>,
}

jadx_java::java_object!(
	ProtoTableResContainerFactory,
	"jadx.plugins.input.aab.factories.ProtoTableResContainerFactory"
);

impl ProtoTableResContainerFactory {
	/// Java `public ProtoTableResContainerFactory(IResTableParserProvider provider)`.
	pub fn new(provider: Shared<dyn IResTableParserProvider>) -> ProtoTableResContainerFactory {
		ProtoTableResContainerFactory { provider }
	}
}

impl IResContainerFactory for ProtoTableResContainerFactory {
	/// Java `public @Nullable ResContainer create(ResourceFile resFile, InputStream inputStream) throws IOException`.
	///
	/// `root` is a parameter (root-scope calling convention): `IResTableParserProvider::get_parser`,
	/// `IResTableParser::decode` and `IResTableParser::decode_files` take it, because the Java
	/// provider/parser keep the `RootNode` in a field (OWNERSHIP.tsv `/*&RootNode param*/`).
	fn create(
		&mut self,
		root: &mut RootNode,
		res_file: &ResourceFile,
		input_stream: &mut dyn InputStream,
	) -> JResult<Option<ResContainer>> {
		if !res_file.get_original_name().ends_with(&JStr::from(".pb")) || res_file.get_type() != ResourceType::ARSC {
			return Ok(None);
		}
		let parser: Option<Shared<dyn IResTableParser>> = self.provider.get().get_parser(&*root, res_file);
		let parser = match parser {
			Some(parser) => parser,
			None => return Ok(None),
		};
		parser.get().decode(root, input_stream)?;
		let files = parser.get().decode_files(root);
		Ok(Some(files))
	}
}
