// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/factories/ProtoXmlResContainerFactory.java

use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::plugins::resources::i_res_container_factory::IResContainerFactory;
use jadx_core::api::resource_file::ResourceFile;
use jadx_core::api::resource_type::ResourceType;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::xmlgen::res_container::{self, ResContainer};
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::InputStream;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;
use jadx_zip::zip::i_zip_entry::IZipEntry;

use crate::plugins::input::aab::parsers::res_xml_proto_parser::ResXmlProtoParser;

/// Java `public class ProtoXmlResContainerFactory implements IResContainerFactory`.
/// TYPES.tsv: scope `value`, equality `identity`; held as `Shared<dyn IResContainerFactory>` by
/// the resources loader.
#[derive(Default)]
pub struct ProtoXmlResContainerFactory {
	/// Java `private ResXmlProtoParser xmlParser`. OWNERSHIP.tsv: owned, `Option<ResXmlProtoParser>`
	/// (default null until `init`).
	xml_parser: Option<ResXmlProtoParser>,
}

jadx_java::java_object!(
	ProtoXmlResContainerFactory,
	"jadx.plugins.input.aab.factories.ProtoXmlResContainerFactory"
);

impl ProtoXmlResContainerFactory {
	/// Java implicit `public ProtoXmlResContainerFactory()`.
	pub fn new() -> ProtoXmlResContainerFactory {
		ProtoXmlResContainerFactory { xml_parser: None }
	}
}

impl IResContainerFactory for ProtoXmlResContainerFactory {
	/// Java `public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) {
		self.xml_parser = Some(ResXmlProtoParser::new(&*root));
	}

	/// Java `public @Nullable ResContainer create(ResourceFile resFile, InputStream inputStream) throws IOException`.
	///
	/// `root` is a parameter (root-scope calling convention, same shape as
	/// `ProtoTableResContainerFactory::create`): `ResXmlProtoParser.rootNode` is
	/// `/*&RootNode param*/` in OWNERSHIP.tsv, so `parse_input_stream` takes it. Storing root
	/// data at `init` won't work. The parser needs the live root for `make_code_writer` and for
	/// `xml_deobf::deobf_class_name` (class-tree lookups), so this depends on
	/// `IResContainerFactory::create` taking `root: &mut RootNode`. `ResourcesLoader` already
	/// holds it at the call site, as the built-in XML/ARSC branches do.
	fn create(
		&mut self,
		root: &mut RootNode,
		res_file: &ResourceFile,
		input_stream: &mut dyn InputStream,
	) -> JResult<Option<ResContainer>> {
		let type_ = res_file.get_type();
		if type_ != ResourceType::XML && type_ != ResourceType::MANIFEST {
			return Ok(None);
		}
		let zip_entry: &Shared<dyn IZipEntry> = match res_file.get_zip_entry() {
			Some(zip_entry) => zip_entry,
			None => return Ok(None),
		};
		let is_from_aab = zip_entry.get().get_zip_file().get_path().to_lower_case().ends_with(&JStr::from(".aab"));
		if !is_from_aab {
			return Ok(None);
		}
		// Java field access `xmlParser.parse(...)`: null (create before init) -> NullPointerException.
		let content: Shared<dyn ICodeInfo> = self
			.xml_parser
			.as_mut()
			.expect("NullPointerException: ProtoXmlResContainerFactory.xmlParser")
			.parse_input_stream(&*root, input_stream)?;
		Ok(Some(res_container::text_resource(res_file.get_deobf_name().clone(), content)))
	}
}
