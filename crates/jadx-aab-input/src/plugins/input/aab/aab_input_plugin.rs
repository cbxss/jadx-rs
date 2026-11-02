// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/AabInputPlugin.java

use std::sync::LazyLock;

use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_core::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use jadx_core::api::plugins::resources::i_resources_loader::IResourcesLoader;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::aab::factories::proto_app_dependencies_res_container_factory::ProtoAppDependenciesResContainerFactory;
use crate::plugins::input::aab::factories::proto_assets_config_res_container_factory::ProtoAssetsConfigResContainerFactory;
use crate::plugins::input::aab::factories::proto_bundle_config_res_container_factory::ProtoBundleConfigResContainerFactory;
use crate::plugins::input::aab::factories::proto_native_config_res_container_factory::ProtoNativeConfigResContainerFactory;
use crate::plugins::input::aab::factories::proto_table_res_container_factory::ProtoTableResContainerFactory;
use crate::plugins::input::aab::factories::proto_xml_res_container_factory::ProtoXmlResContainerFactory;
use crate::plugins::input::aab::res_table_proto_parser_provider::ResTableProtoParserProvider;

/// Java `public static final String PLUGIN_ID = "aab-input";`
pub static PLUGIN_ID: LazyLock<JStr> = LazyLock::new(|| JStr::from("aab-input"));

/// Java `public class AabInputPlugin implements JadxPlugin`. No instance fields.
pub struct AabInputPlugin;

jadx_java::java_object!(AabInputPlugin, "jadx.plugins.input.aab.AabInputPlugin");

impl AabInputPlugin {
	/// Java implicit `public AabInputPlugin()`. Returns a handle because plugins are always held
	/// as `Shared<dyn JadxPlugin>` (ServiceLoader registration in lib.rs).
	pub fn new() -> Shared<AabInputPlugin> {
		Shared::new(AabInputPlugin)
	}
}

impl JadxPlugin for AabInputPlugin {
	/// Java `@Override public JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			PLUGIN_ID.clone(),
			JStr::from(".AAB Input"),
			JStr::from("Loads .AAB files."),
		)
	}

	/// Java `@Override public synchronized void init(JadxPluginContext context)`.
	// JAVA: synchronized(this) — dropped (single-threaded, PORTING.md); `&mut self` already
	// excludes concurrent calls.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		let resources_loader: Shared<dyn IResourcesLoader> = context.get_resources_loader();
		// JAVA: the one provider object is registered with the loader and also stored by
		// `ProtoTableResContainerFactory`, so it is an aliased `Shared` handle (PORTING.md rule 9).
		let table_parser_provider: Shared<dyn IResTableParserProvider> =
			Shared::new(ResTableProtoParserProvider::new()).upcast(|a| a as _);
		resources_loader.get().add_res_table_parser_provider(table_parser_provider.clone());

		resources_loader.get().add_res_container_factory(
			Shared::new(ProtoTableResContainerFactory::new(table_parser_provider)).upcast(|a| a as _),
		);
		resources_loader
			.get()
			.add_res_container_factory(Shared::new(ProtoXmlResContainerFactory::new()).upcast(|a| a as _));
		resources_loader
			.get()
			.add_res_container_factory(Shared::new(ProtoBundleConfigResContainerFactory::new()).upcast(|a| a as _));
		resources_loader
			.get()
			.add_res_container_factory(Shared::new(ProtoAssetsConfigResContainerFactory::new()).upcast(|a| a as _));
		resources_loader
			.get()
			.add_res_container_factory(Shared::new(ProtoNativeConfigResContainerFactory::new()).upcast(|a| a as _));
		resources_loader
			.get()
			.add_res_container_factory(Shared::new(ProtoAppDependenciesResContainerFactory::new()).upcast(|a| a as _));
	}
}
