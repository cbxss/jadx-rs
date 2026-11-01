// Ported from jadx-plugins/jadx-xapk-input/src/main/java/jadx/plugins/input/xapk/XApkCustomInput.java

// NOTE (cross-file): assumes `XApkLoader::check_and_load(&mut self, input_path: &Path) ->
// Option<&XApkData>` (Java `@Nullable XApkData checkAndLoad(Path)`, returning the cached entry).

use std::marker::PhantomData;
use std::path::PathBuf;

use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::plugins::custom_resources_loader::CustomResourcesLoader;
use jadx_core::api::plugins::data::i_jadx_plugins::{self, IJadxPlugins};
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::resource_file::{create_resource_file_jadx_decompiler_file_resource_type, ResourceFile};
use jadx_core::api::resource_type::ResourceType;
use jadx_core::api::resources_loader::{ResourcesLoadCx, ResourcesLoader};
use jadx_core::core::utils::files::file_utils;
use jadx_dex_input::plugins::input::dex::dex_input_plugin::DexInputPlugin;
use jadx_input_api::api::plugins::input::data::impl_::empty_code_loader::EmptyCodeLoader;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;
use jadx_java::java::io::{Closeable, File};
use jadx_java::java::nio::file::JPath;
use jadx_java::java::{JList, JResult, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::xapk::x_apk_loader::XApkLoader;

/// Java `public class XApkCustomInput implements JadxCodeInput, CustomResourcesLoader`.
///
/// One object is registered both as code input and as custom resources loader
/// (`XApkInputPlugin.init`), so it is held as `Shared<XApkCustomInput>` upcast to each interface.
pub struct XApkCustomInput {
	// JAVA: `private final JadxPluginContext context;` -- the context is only lent to
	// `JadxPlugin::init` (`&mut dyn JadxPluginContext`), so the two handles this class reads from
	// it (`context.plugins()`, `context.getDecompiler()`) are taken in the constructor; both
	// getters return the same final object on every call, so reading them early is equivalent.
	plugins: Shared<dyn IJadxPlugins>,
	decompiler: Shared<JadxDecompiler>,
	// JAVA: `private final XApkLoader loader;` -- the same object as `XApkInputPlugin.loader`
	// (caller-supplied object stored by reference) -> shared handle.
	loader: Shared<XApkLoader>,
}

jadx_java::java_object!(XApkCustomInput, "jadx.plugins.input.xapk.XApkCustomInput");

impl XApkCustomInput {
	/// Java `public XApkCustomInput(JadxPluginContext context, XApkLoader loader)`.
	pub fn new(context: &dyn JadxPluginContext, loader: Shared<XApkLoader>) -> XApkCustomInput {
		XApkCustomInput { plugins: context.plugins(), decompiler: context.get_decompiler(), loader }
	}
}

impl JadxCodeInput for XApkCustomInput {
	/// Java `@Override public ICodeLoader loadFiles(List<Path> input)`.
	fn load_files(&self, input: JList<PathBuf>) -> Shared<dyn ICodeLoader> {
		// JAVA: `new ArrayList<>()` local that never escapes
		let mut apks: Vec<PathBuf> = Vec::new();
		for input_path in input.iter() {
			let mut loader = self.loader.get();
			let data = loader.check_and_load(input_path);
			if let Some(data) = data {
				apks.extend(data.get_apks().iter().cloned());
			}
		}
		if apks.is_empty() {
			return EmptyCodeLoader::instance();
		}
		// JAVA: context.plugins().getInstance(DexInputPlugin.class)
		let dex_input_plugin: Shared<DexInputPlugin> =
			i_jadx_plugins::get_instance(&self.plugins, PhantomData::<DexInputPlugin>);
		// JAVA: dexInputPlugin.loadFiles(apks) -- the `List<Path>` overload
		let code_loader = dex_input_plugin.get_ref().load_files_list(&apks);
		code_loader
	}
}

impl CustomResourcesLoader for XApkCustomInput {
	/// Java `@Override public boolean load(ResourcesLoader resLoader, List<ResourceFile> list, File file)`.
	fn load(&mut self, res_loader: &ResourcesLoader, cx: &mut ResourcesLoadCx<'_>, list: &mut JList<ResourceFile>, file: &File) -> bool {
		// JAVA: the loader guard is held for the whole method, standing in for the `xApkData`
		// reference into the loader's cache; `defaultLoadFile` never reaches the loader.
		let mut loader = self.loader.get();
		let Some(x_apk_data) = loader.check_and_load(&file.to_path()) else {
			return false;
		};
		for apk_path in x_apk_data.get_apks() {
			// JAVA: apkPath.getFileName() + "/" -- string concat prints "null" for a null name
			let file_name: Option<JStr> = apk_path.get_file_name().map(|n| n.to_jstring());
			let mut sub_dir = JStrBuilder::new();
			sub_dir.append_nullable(file_name.as_ref()).append_str("/");
			res_loader.default_load_file(cx, list, &apk_path.to_file(), &sub_dir.build());
		}
		for file_path in x_apk_data.get_files() {
			let inner_file: File = file_path.to_file();
			let relative_path: JStr = x_apk_data.get_tmp_dir().relativize(file_path).to_jstring();
			if file_utils::is_zip_file(&inner_file) {
				// zip will be unpacked by default loader
				res_loader.default_load_file(cx, list, &inner_file, &relative_path.concat(&JStr::from("/")));
			} else {
				// create resource to file in tmp folder, but with name relative to xapk root
				let type_: ResourceType = ResourceType::get_file_type(&relative_path);
				let mut res_file: ResourceFile =
					create_resource_file_jadx_decompiler_file_resource_type(&self.decompiler, &inner_file, type_);
				res_file.set_deobf_name(relative_path);
				list.add(res_file);
			}
		}
		true
	}
}

impl Closeable for XApkCustomInput {
	/// Java `@Override public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		Ok(())
	}
}
