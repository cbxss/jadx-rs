// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/DexLoadResult.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.Closeable`). Same shape as
// `jadx-input-api/.../i_code_loader.rs`: `jadx_java::java::io::Closeable` with `fn close(&mut self)
// -> JResult<()>`. Phase 4 reports the missing module.
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::Closeable;
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_reader::DexReader;

/// Java `public class DexLoadResult implements ICodeLoader`.
///
/// Fields (OWNERSHIP.tsv, `final`):
/// - `dexReaders`: `List<DexReader>`, never null. OWNERSHIP.tsv gives `Vec<DexReader>` (owned; the
///   caller's list is taken by value).
/// - `closeable`: `@Nullable Closeable`, `Option<Box<dyn Closeable>>`.
pub struct DexLoadResult {
	dex_readers: Vec<DexReader>,
	closeable: Option<Box<dyn Closeable>>,
}

impl DexLoadResult {
	/// Java `public DexLoadResult(List<DexReader> dexReaders, @Nullable Closeable closeable)`.
	/// Single constructor, so it is `new` (not overloaded in OVERLOADS.tsv).
	pub fn new(dex_readers: Vec<DexReader>, closeable: Option<Box<dyn Closeable>>) -> DexLoadResult {
		DexLoadResult { dex_readers, closeable }
	}
}

impl ICodeLoader for DexLoadResult {
	/// Java `public void visitClasses(Consumer<IClassData> consumer)`.
	fn visit_classes(&mut self, consumer: &mut dyn FnMut(Shared<dyn IClassData>)) {
		// JAVA: for (DexReader dexReader : dexReaders) dexReader.visitClasses(consumer);
		for dex_reader in self.dex_readers.iter() {
			dex_reader.visit_classes(&mut *consumer);
		}
	}

	/// Java `public boolean isEmpty()`.
	fn is_empty(&self) -> bool {
		self.dex_readers.is_empty()
	}
}

impl Closeable for DexLoadResult {
	/// Java `public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		if let Some(closeable) = self.closeable.as_mut() {
			closeable.close()?;
		}
		Ok(())
	}
}
