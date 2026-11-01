// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaLoadResult.java

use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_java::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use jadx_java::java::io::Closeable;
use jadx_java::shared::Shared;

use crate::plugins::input::java::java_class_reader::JavaClassReader;

/// Java `public class JavaLoadResult implements ICodeLoader`.
///
/// Fields (OWNERSHIP.tsv, `final`):
/// - `readers`: `List<JavaClassReader>`, never null. OWNERSHIP.tsv gives `Vec<JavaClassReader>`
///   (owned; the caller's list is taken by value).
/// - `closeable`: `@Nullable Closeable`, `Option<Box<dyn Closeable>>`.
pub struct JavaLoadResult {
	readers: Vec<JavaClassReader>,
	closeable: Option<Box<dyn Closeable>>,
}

impl JavaLoadResult {
	/// Java `public JavaLoadResult(List<JavaClassReader> readers)`: `this(readers, null)`.
	/// OVERLOADS.tsv: `new_list`.
	pub fn new_list(readers: Vec<JavaClassReader>) -> JavaLoadResult {
		JavaLoadResult::new_list_closeable(readers, None)
	}

	/// Java `public JavaLoadResult(List<JavaClassReader> readers, @Nullable Closeable closeable)`.
	/// OVERLOADS.tsv: `new_list_closeable`.
	pub fn new_list_closeable(
		readers: Vec<JavaClassReader>,
		closeable: Option<Box<dyn Closeable>>,
	) -> JavaLoadResult {
		JavaLoadResult { readers, closeable }
	}
}

impl ICodeLoader for JavaLoadResult {
	/// Java `public void visitClasses(Consumer<IClassData> consumer)`.
	fn visit_classes(&mut self, consumer: &mut dyn FnMut(Shared<dyn IClassData>)) {
		for reader in self.readers.iter() {
			// JAVA: try { consumer.accept(reader.loadClassData()); } catch (Exception e) { LOG.error(..); }
			// The consumer call sits inside the try in Java, so its exceptions are caught as well.
			let r = java_try(|| {
				consumer(reader.load_class_data());
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: LOG.error("Failed to load class data for file: {}", reader.getFileName(), e);
					tracing::error!(error = %e, "Failed to load class data for file: {}", reader.get_file_name());
				}
				// JAVA: non-Exception Throwables (Errors) are not caught.
				Err(e) => throw(e),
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
		if let Some(closeable) = self.closeable.as_mut() {
			closeable.close()?;
		}
		Ok(())
	}
}
