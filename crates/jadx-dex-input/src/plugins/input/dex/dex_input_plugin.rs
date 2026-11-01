// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/DexInputPlugin.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.Closeable`, `java.io.InputStream`).
// Same shape as the rest of the port: `jadx_java::java::io::{Closeable, InputStream}`.
// NOTE (guide gap): `JadxPluginContext` (jadx-core `api/plugins/jadx_plugin_context.rs`) is not
// ported yet. Assumed trait shape: `fn register_options(&mut self, options: Shared<dyn JadxPluginOptions>)`,
// `fn add_code_input(&mut self, code_input: Shared<dyn JadxCodeInput>)`, `fn get_zip_reader(&self) -> ZipReader`.

use std::path::PathBuf;
use std::sync::LazyLock;

use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_core::api::plugins::utils::common_file_utils::load_bytes_input_stream;
use jadx_input_api::api::plugins::input::data::impl_::empty_code_loader::EmptyCodeLoader;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::io::{Closeable, InputStream};
use jadx_java::java::JStr;
use jadx_java::shared::Shared;
use jadx_zip::zip::zip_reader::ZipReader;
use jadx_zip::zip::zip_reader_options::ZipReaderOptions;

use crate::plugins::input::dex::dex_exception::new_string_throwable;
use crate::plugins::input::dex::dex_file_loader::DexFileLoader;
use crate::plugins::input::dex::dex_input_options::DexInputOptions;
use crate::plugins::input::dex::dex_load_result::DexLoadResult;
use crate::plugins::input::dex::dex_reader::DexReader;
use crate::plugins::input::dex::utils::i_dex_data::IDexData;

/// Java `public static final String PLUGIN_ID = "dex-input";`
pub static PLUGIN_ID: LazyLock<JStr> = LazyLock::new(|| JStr::from("dex-input"));

/// Java `public class DexInputPlugin implements JadxPlugin`.
///
/// Fields (OWNERSHIP.tsv):
/// - `options`: `DexInputOptions` (final). Held as `Shared<DexInputOptions>` because the loader
///   keeps the same object (`DexFileLoader::new(options)`) and the plugin context registers it;
///   Java aliases one object in three places (PORTING.md: caller-supplied object stored by reference).
/// - `loader`: `DexFileLoader` (final), owned.
pub struct DexInputPlugin {
	options: Shared<DexInputOptions>,
	loader: DexFileLoader,
}

jadx_java::java_object!(DexInputPlugin, "jadx.plugins.input.dex.DexInputPlugin");

impl DexInputPlugin {
	/// Java implicit `public DexInputPlugin()`: field initializers in declaration order.
	pub fn new() -> DexInputPlugin {
		let options = Shared::new(DexInputOptions::new());
		let loader = DexFileLoader::new(options.clone());
		DexInputPlugin { options, loader }
	}

	/// Java `public ICodeLoader loadFiles(List<Path> input)`.
	/// Overloaded in Java; OVERLOADS.tsv names this one `load_files_list`.
	pub fn load_files_list(&self, input: &[PathBuf]) -> Shared<dyn ICodeLoader> {
		self.load_files_list_closeable(input, None)
	}

	/// Java `public ICodeLoader loadFiles(List<Path> inputFiles, @Nullable Closeable closeable)`.
	pub fn load_files_list_closeable(
		&self,
		input_files: &[PathBuf],
		closeable: Option<Box<dyn Closeable>>,
	) -> Shared<dyn ICodeLoader> {
		let dex_readers = self.loader.collect_dex_files(input_files);
		if dex_readers.is_empty() {
			return EmptyCodeLoader::instance();
		}
		Shared::new(DexLoadResult::new(dex_readers.into_items(), closeable)).upcast(|a| a as _)
	}

	/// Java `public ICodeLoader loadDex(byte[] content, @Nullable String fileName)`.
	pub fn load_dex(&self, content: &[i8], file_name: Option<&JStr>) -> Shared<dyn ICodeLoader> {
		let file_label: JStr = match file_name {
			None => JStr::from("input.dex"),
			Some(file_name) => file_name.clone(),
		};
		let dex_readers = self.loader.load_dex_readers(&file_label, content);
		Shared::new(DexLoadResult::new(dex_readers.into_items(), None)).upcast(|a| a as _)
	}

	/// Java `public ICodeLoader loadDexFromInputStream(InputStream in, @Nullable String fileLabel)`.
	///
	/// `catch (Exception e)` also catches the unchecked exceptions thrown by `loadDex`, so every
	/// `Exception` is wrapped in `DexException`; `Error`s are not caught and keep unwinding.
	pub fn load_dex_from_input_stream(
		&self,
		in_: &mut dyn InputStream,
		file_label: Option<&JStr>,
	) -> Shared<dyn ICodeLoader> {
		match java_try(|| {
			let content = load_bytes_input_stream(in_)?;
			Ok(self.load_dex(&content, file_label))
		}) {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				throw(new_string_throwable(JStr::from("Failed to read input stream"), e))
			}
			Err(e) => throw(e),
		}
	}

	/// Java `public ICodeLoader loadDexData(List<IDexData> list)`.
	pub fn load_dex_data(&self, list: &[Shared<dyn IDexData>]) -> Shared<dyn ICodeLoader> {
		// JAVA: list.stream().flatMap(data -> loader.loadDexReaders(data.getFileName(), data.getContent()).stream())
		//   .collect(Collectors.toList());
		let mut readers: Vec<DexReader> = Vec::new();
		for dex_data in list {
			let dex_data = dex_data.get();
			let file_name = dex_data.get_file_name();
			for reader in self.loader.load_dex_readers(&file_name, dex_data.get_content()).into_items() {
				readers.push(reader);
			}
		}
		Shared::new(DexLoadResult::new(readers, None)).upcast(|a| a as _)
	}
}

impl JadxPlugin for DexInputPlugin {
	/// Java `@Override public JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			PLUGIN_ID.clone(),
			JStr::from("Dex Input"),
			JStr::from("Load .dex and .apk files"),
		)
	}

	/// Java `@Override public void init(JadxPluginContext context)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		context.register_options(self.options.clone().upcast(|a| a as _));
		// JAVA: context.addCodeInput(this::loadFiles);
		// The lambda captures `this` and calls the one-argument `loadFiles`, which reads `loader`.
		// `JadxCodeInput` needs a `Shared` handle to the plugin, and `init(&mut self)` runs under the
		// `JadxPlugin` guard with no handle to `self`. Unresolved in phase 3.
		context.add_code_input(todo!(
			"DexInputPlugin.java:33: addCodeInput(this::loadFiles) needs a Shared<dyn JadxCodeInput> handle to self; init(&mut self) has none"
		));
		// JAVA: loader.setZipReader(context.getZipReader());
		// Java shares the reader reference; `ZipReader` holds only immutable options (the security
		// object stays shared through its `Shared` handle), so an equivalent reader is built here.
		let opts = context.get_zip_reader().get_options();
		let zip_reader = ZipReader::new_zip_reader_options(ZipReaderOptions::new(opts.get_zip_security(), opts.get_flags().clone()));
		self.loader.set_zip_reader(zip_reader);
	}
}
