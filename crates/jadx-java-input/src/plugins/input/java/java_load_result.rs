// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaLoadResult.java

use std::sync::Arc;

use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_java::java::exceptions::{java_try, JResult, EXCEPTION};
use jadx_java::java::io::Closeable;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::java_class_reader::JavaClassReader;

/// Java `public class JavaLoadResult implements ICodeLoader`.
pub struct JavaLoadResult {
	readers: Vec<Arc<JavaClassReader>>,
	closeable: Option<Box<dyn Closeable>>,
}

jadx_java::java_object!(JavaLoadResult, "jadx.plugins.input.java.JavaLoadResult");

impl JavaLoadResult {
	/// Java `public JavaLoadResult(List<JavaClassReader> readers)`.
	pub fn new_list(readers: Vec<Arc<JavaClassReader>>) -> JavaLoadResult {
		JavaLoadResult::new_list_closeable(readers, None)
	}

	/// Java `public JavaLoadResult(List<JavaClassReader> readers, @Nullable Closeable closeable)`.
	pub fn new_list_closeable(readers: Vec<Arc<JavaClassReader>>, closeable: Option<Box<dyn Closeable>>) -> JavaLoadResult {
		JavaLoadResult { readers, closeable }
	}
}

impl ICodeLoader for JavaLoadResult {
	/// Java `public void visitClasses(Consumer<IClassData> consumer)`.
	fn visit_classes(&mut self, consumer: &mut dyn FnMut(Shared<dyn IClassData>)) {
		for reader in &self.readers {
			match java_try(|| {
				consumer(reader.load_class_data());
				Ok(())
			}) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::error!(error = %e, "Failed to load class data for file: {}", reader.get_file_name());
				}
				Err(e) => {
					let _: JResult<()> = e.rethrow();
				}
			}
		}
	}

	/// Java `public boolean isEmpty()`.
	fn is_empty(&self) -> bool {
		self.readers.is_empty()
	}
}

impl Closeable for JavaLoadResult {
	/// Java `public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		if let Some(closeable) = &mut self.closeable {
			closeable.close()?;
		}
		Ok(())
	}
}
