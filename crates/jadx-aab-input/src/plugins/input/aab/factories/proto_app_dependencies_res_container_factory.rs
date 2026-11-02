// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/factories/ProtoAppDependenciesResContainerFactory.java

use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::impl_::simple_code_info::SimpleCodeInfo;
use jadx_core::api::plugins::resources::i_res_container_factory::IResContainerFactory;
use jadx_core::api::resource_file::ResourceFile;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::xmlgen::res_container::{self, ResContainer};
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::InputStream;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::ext::bundletool::app_dependencies::AppDependencies;

/// Java `public class ProtoAppDependenciesResContainerFactory implements IResContainerFactory`.
/// No fields. TYPES.tsv: scope `value`, equality `identity`; held as
/// `Shared<dyn IResContainerFactory>` by the resources loader.
#[derive(Default)]
pub struct ProtoAppDependenciesResContainerFactory;

jadx_java::java_object!(
	ProtoAppDependenciesResContainerFactory,
	"jadx.plugins.input.aab.factories.ProtoAppDependenciesResContainerFactory"
);

impl ProtoAppDependenciesResContainerFactory {
	/// Java implicit `public ProtoAppDependenciesResContainerFactory()`.
	pub fn new() -> ProtoAppDependenciesResContainerFactory {
		ProtoAppDependenciesResContainerFactory
	}
}

impl IResContainerFactory for ProtoAppDependenciesResContainerFactory {
	/// Java `public @Nullable ResContainer create(ResourceFile resFile, InputStream inputStream) throws IOException`.
	fn create(
		&mut self,
		_root: &mut RootNode,
		res_file: &ResourceFile,
		input_stream: &mut dyn InputStream,
	) -> JResult<Option<ResContainer>> {
		if !res_file
			.get_original_name()
			.ends_with(&JStr::from("BUNDLE-METADATA/com.android.tools.build.libraries/dependencies.pb"))
		{
			return Ok(None);
		}

		// `AppDependenciesOuterClass.AppDependencies.parseFrom(inputStream)`; its
		// `InvalidProtocolBufferException` is an `IOException`, propagated as Java does.
		let app_dependencies = AppDependencies::parse_from_input_stream(input_stream)?;
		let content: Shared<dyn ICodeInfo> =
			Shared::new(SimpleCodeInfo::new(app_dependencies.to_jstring())).upcast(|a| a as _);
		Ok(Some(res_container::text_resource(res_file.get_deobf_name().clone(), content)))
	}
}
