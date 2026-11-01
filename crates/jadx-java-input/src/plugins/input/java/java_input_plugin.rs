// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaInputPlugin.java

use std::path::PathBuf;
use std::sync::Arc;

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
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public class JavaInputPlugin implements JadxPlugin`.
pub struct JavaInputPlugin;

jadx_java::java_object!(JavaInputPlugin, "jadx.plugins.input.java.JavaInputPlugin");

impl JavaInputPlugin {
	/// Java implicit `public JavaInputPlugin()`.
	pub fn new() -> Shared<JavaInputPlugin> {
		Shared::new(JavaInputPlugin)
	}
}

impl JadxPlugin for JavaInputPlugin {
	/// Java `public JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			JStr::from("java-input"),
			JStr::from("Java Input"),
			JStr::from("Load .class and .jar files"),
		)
	}

	/// Java `public void init(JadxPluginContext context)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		// JAVA: context.addCodeInput(inputFiles -> { new JavaInputLoader(context.getZipReader(),
		//   context.files().getPluginTempDir()) ... });
		// The lambda captures `context`; the objects it reads from it are captured here instead:
		// the zip reader handle (same object) and the plugin's files handle, whose temp dir is
		// still read at call time.
		let code_input = JavaCodeInput { zip_reader: context.get_zip_reader(), files: context.files() };
		context.add_code_input(Shared::new(code_input).upcast(|a| a as _));
	}
}

/// The `JadxCodeInput` lambda registered by `JavaInputPlugin.init`.
struct JavaCodeInput {
	zip_reader: Shared<ZipReader>,
	files: Shared<dyn IJadxFiles>,
}

impl JadxCodeInput for JavaCodeInput {
	fn load_files(&self, input_files: JList<PathBuf>) -> Shared<dyn ICodeLoader> {
		let temp_dir = self.files.get_ref().get_plugin_temp_dir();
		let mut loader = JavaInputLoader::new(self.zip_reader.clone(), temp_dir);
		let readers = loader.collect_files(&input_files);
		if readers.is_empty() {
			return EmptyCodeLoader::instance();
		}
		Shared::new(JavaLoadResult::new_list_closeable(readers, None)).upcast(|a| a as _)
	}
}

/// Java `public static ICodeLoader loadClassFiles(List<Path> inputFiles)`.
pub fn load_class_files_list(input_files: &[PathBuf]) -> Shared<dyn ICodeLoader> {
	load_class_files_list_closeable(input_files, None)
}

/// Java `public static ICodeLoader loadClassFiles(List<Path> inputFiles, @Nullable Closeable closeable)`.
#[allow(deprecated)]
pub fn load_class_files_list_closeable(
	input_files: &[PathBuf],
	closeable: Option<Box<dyn Closeable>>,
) -> Shared<dyn ICodeLoader> {
	let readers = JavaInputLoader::new_default().collect_files(input_files);
	if readers.is_empty() {
		return EmptyCodeLoader::instance();
	}
	Shared::new(JavaLoadResult::new_list_closeable(readers, closeable)).upcast(|a| a as _)
}

/// Method for provide several inputs by using load methods from `JavaInputLoader` class.
///
/// Java `public static ICodeLoader load(Function<JavaInputLoader, List<JavaClassReader>> loader)`.
#[allow(deprecated)]
pub fn load(loader: impl FnOnce(&mut JavaInputLoader) -> Vec<Arc<JavaClassReader>>) -> Shared<dyn ICodeLoader> {
	wrap_class_readers(loader(&mut JavaInputLoader::new_default()))
}

/// Convenient method for load class file or jar from input stream.
/// Should be used only once per JadxDecompiler instance.
/// For load several times use `JavaInputPlugin#load(Function)` method.
///
/// Java `public static ICodeLoader loadFromInputStream(InputStream in, String fileName)`.
#[allow(deprecated)]
pub fn load_from_input_stream(in_: &mut dyn InputStream, file_name: &JStr) -> Shared<dyn ICodeLoader> {
	match java_try(|| JavaInputLoader::new_default().load_input_stream(in_, file_name)) {
		Ok(readers) => wrap_class_readers(readers),
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			throw(java_class_parse_exception::new_string_throwable(JStr::from("Failed to read input stream"), e))
		}
		Err(e) => throw(e),
	}
}

/// Convenient method for load single class file by content.
/// Should be used only once per JadxDecompiler instance.
/// For load several times use `JavaInputPlugin#load(Function)` method.
///
/// Java `public static ICodeLoader loadSingleClass(byte[] content, String fileName)`.
#[allow(deprecated)]
pub fn load_single_class(content: Vec<i8>, file_name: &JStr) -> Shared<dyn ICodeLoader> {
	let reader = JavaInputLoader::new_default().load_class(content, file_name);
	Shared::new(JavaLoadResult::new_list(vec![reader])).upcast(|a| a as _)
}

/// Java `public static ICodeLoader wrapClassReaders(List<JavaClassReader> readers)`.
pub fn wrap_class_readers(readers: Vec<Arc<JavaClassReader>>) -> Shared<dyn ICodeLoader> {
	if readers.is_empty() {
		return EmptyCodeLoader::instance();
	}
	Shared::new(JavaLoadResult::new_list(readers)).upcast(|a| a as _)
}
