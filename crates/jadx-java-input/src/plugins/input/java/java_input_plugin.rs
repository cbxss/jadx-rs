// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaInputPlugin.java

use std::path::PathBuf;

use jadx_core::api::plugins::data::i_jadx_files::IJadxFiles;
use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_input_api::api::plugins::input::data::impl_::empty_code_loader::EmptyCodeLoader;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::io::{Closeable, InputStream};
use jadx_java::java::{JList, JStr};
use jadx_java::shared::Shared;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::plugins::input::java::java_class_reader::JavaClassReader;
use crate::plugins::input::java::java_input_loader::JavaInputLoader;
use crate::plugins::input::java::java_load_result::JavaLoadResult;
use crate::plugins::input::java::utils::java_class_parse_exception::new_string_throwable;

/// Java `public class JavaInputPlugin implements JadxPlugin`. No fields.
pub struct JavaInputPlugin;

jadx_java::java_object!(JavaInputPlugin, "jadx.plugins.input.java.JavaInputPlugin");

impl JavaInputPlugin {
	/// Java implicit `public JavaInputPlugin()`. Returns a handle because plugins are always held
	/// as `Shared<dyn JadxPlugin>` (ServiceLoader registration in lib.rs).
	pub fn new() -> Shared<JavaInputPlugin> {
		Shared::new(JavaInputPlugin)
	}

	/// Java `public static ICodeLoader loadClassFiles(List<Path> inputFiles)`.
	/// OVERLOADS.tsv: `load_class_files_list`.
	pub fn load_class_files_list(input_files: &[PathBuf]) -> Shared<dyn ICodeLoader> {
		Self::load_class_files_list_closeable(input_files, None)
	}

	/// Java `public static ICodeLoader loadClassFiles(List<Path> inputFiles, @Nullable Closeable closeable)`.
	/// OVERLOADS.tsv: `load_class_files_list_closeable`.
	pub fn load_class_files_list_closeable(
		input_files: &[PathBuf],
		closeable: Option<Box<dyn Closeable>>,
	) -> Shared<dyn ICodeLoader> {
		// JAVA: `new JavaInputLoader()` is the @Deprecated no-arg constructor.
		#[allow(deprecated)]
		let readers = JavaInputLoader::new().collect_files(input_files);
		if readers.is_empty() {
			return EmptyCodeLoader::instance();
		}
		Shared::new(JavaLoadResult::new_list_closeable(readers.into_items(), closeable)).upcast(|a| a as _)
	}

	/// Method for provide several inputs by using load methods from {@link JavaInputLoader} class.
	///
	/// Java `public static ICodeLoader load(Function<JavaInputLoader, List<JavaClassReader>> loader)`.
	// JAVA: the `Function` is applied once to a fresh loader; the loader's methods are `&self`, so
	// the closure borrows it.
	pub fn load(loader: impl FnOnce(&JavaInputLoader) -> JList<JavaClassReader>) -> Shared<dyn ICodeLoader> {
		#[allow(deprecated)]
		let input_loader = JavaInputLoader::new();
		Self::wrap_class_readers(loader(&input_loader))
	}

	/// Convenient method for load class file or jar from input stream.
	/// Should be used only once per JadxDecompiler instance.
	/// For load several times use {@link JavaInputPlugin#load(Function)} method.
	///
	/// Java `public static ICodeLoader loadFromInputStream(InputStream in, String fileName)`.
	///
	/// `catch (Exception e)` also catches unchecked exceptions from the loader, so every
	/// `Exception` is wrapped in `JavaClassParseException` (unchecked, thrown); `Error`s keep unwinding.
	pub fn load_from_input_stream(in_: &mut dyn InputStream, file_name: &JStr) -> Shared<dyn ICodeLoader> {
		match java_try(|| {
			#[allow(deprecated)]
			let input_loader = JavaInputLoader::new();
			let readers = input_loader.load_input_stream(in_, file_name)?;
			Ok(Self::wrap_class_readers(readers))
		}) {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				throw(new_string_throwable(JStr::from("Failed to read input stream"), e))
			}
			Err(e) => throw(e),
		}
	}

	/// Convenient method for load single class file by content.
	/// Should be used only once per JadxDecompiler instance.
	/// For load several times use {@link JavaInputPlugin#load(Function)} method.
	///
	/// Java `public static ICodeLoader loadSingleClass(byte[] content, String fileName)`.
	pub fn load_single_class(content: Box<[i8]>, file_name: &JStr) -> Shared<dyn ICodeLoader> {
		#[allow(deprecated)]
		let reader = JavaInputLoader::new().load_class(content, file_name);
		// JAVA: Collections.singletonList(reader)
		Shared::new(JavaLoadResult::new_list(vec![reader])).upcast(|a| a as _)
	}

	/// Java `public static ICodeLoader wrapClassReaders(List<JavaClassReader> readers)`.
	pub fn wrap_class_readers(readers: JList<JavaClassReader>) -> Shared<dyn ICodeLoader> {
		if readers.is_empty() {
			return EmptyCodeLoader::instance();
		}
		Shared::new(JavaLoadResult::new_list(readers.into_items())).upcast(|a| a as _)
	}
}

impl JadxPlugin for JavaInputPlugin {
	/// Java `@Override public JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			JStr::from("java-input"),
			JStr::from("Java Input"),
			JStr::from("Load .class and .jar files"),
		)
	}

	/// Java `@Override public void init(JadxPluginContext context)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		// JAVA: context.addCodeInput(inputFiles -> { ... });
		// The lambda captures `context` and calls `context.getZipReader()` and
		// `context.files().getPluginTempDir()` on every invocation. The `&mut` context cannot be
		// captured past `init`, so the lambda (`InitCodeInput`) captures the handles those getters
		// return: both return the same object every time, and `getPluginTempDir()` is still called
		// per invocation on the captured `IJadxFiles`.
		let code_input = InitCodeInput { zip_reader: context.get_zip_reader(), files: context.files() };
		context.add_code_input(Shared::new(code_input).upcast(|a| a as _));
	}
}

/// The lambda passed to `context.addCodeInput` in `JavaInputPlugin.init`.
struct InitCodeInput {
	zip_reader: Shared<ZipReader>,
	files: Shared<dyn IJadxFiles>,
}

impl JadxCodeInput for InitCodeInput {
	fn load_files(&self, input_files: JList<PathBuf>) -> Shared<dyn ICodeLoader> {
		let temp_dir = self.files.get_ref().get_plugin_temp_dir();
		let loader = JavaInputLoader::new_zip_reader_path(self.zip_reader.clone(), temp_dir);
		let readers = loader.collect_files(&input_files);
		if readers.is_empty() {
			return EmptyCodeLoader::instance();
		}
		Shared::new(JavaLoadResult::new_list_closeable(readers.into_items(), None)).upcast(|a| a as _)
	}
}
