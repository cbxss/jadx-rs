// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/EmptyCodeLoader.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.Closeable`). Same path as
// `i_code_loader.rs` uses, so the supertrait resolves once that module lands.
use jadx_java::java::io::Closeable;
use jadx_java::java::JResult;
use jadx_java::shared::Shared;

use crate::api::plugins::input::i_code_loader::ICodeLoader;
use crate::api::plugins::input::data::i_class_data::IClassData;

/// Java `public class EmptyCodeLoader implements ICodeLoader`.
///
/// Stateless value type (no fields). Java `==` on it is never used (`EmptyCodeLoader.INSTANCE` is
/// only returned as an `ICodeLoader` by the input plugins), so `instance()` hands out a
/// `Shared<dyn ICodeLoader>` handle to a fresh stateless value (PORTING.md rule 5).
pub struct EmptyCodeLoader;

impl EmptyCodeLoader {
	/// Java implicit `public EmptyCodeLoader()`.
	pub fn new() -> Self {
		EmptyCodeLoader
	}

	/// Java `public static final EmptyCodeLoader INSTANCE = new EmptyCodeLoader();`, typed as the
	/// `ICodeLoader` handle every caller holds.
	pub fn instance() -> Shared<dyn ICodeLoader> {
		Shared::new(EmptyCodeLoader::new()).upcast(|a| a as _)
	}
}

impl ICodeLoader for EmptyCodeLoader {
	/// Java `public boolean isEmpty()`.
	fn is_empty(&self) -> bool {
		true
	}

	/// Java `public void visitClasses(Consumer<IClassData> consumer)`.
	fn visit_classes(&mut self, _consumer: &mut dyn FnMut(Shared<dyn IClassData>)) {}
}

impl Closeable for EmptyCodeLoader {
	/// Java `public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		Ok(())
	}
}
