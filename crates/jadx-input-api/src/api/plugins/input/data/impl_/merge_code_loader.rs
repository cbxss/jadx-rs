// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/MergeCodeLoader.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.Closeable`). Same shape as
// `i_code_loader.rs`: `fn close(&mut self) -> JResult<()>`. Phase 4 reports the missing module.
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::Closeable;
use jadx_java::java::JList;
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_class_data::IClassData;
use crate::api::plugins::input::i_code_loader::ICodeLoader;

/// Java `public class MergeCodeLoader implements ICodeLoader`.
///
/// Fields (OWNERSHIP.tsv, `final`):
/// - `codeLoaders`: `List<ICodeLoader>`, never null. The caller's list is stored by reference in
///   Java; the port takes ownership (PORTING.md, caller-supplied list). Holders of `ICodeLoader`
///   are `Shared<dyn ICodeLoader>` (rule 9, TYPES.tsv identity with empty Rust column), so the list
///   is `JList<Shared<dyn ICodeLoader>>` (PORTING.md, `List` field -> `JList<T>`). OWNERSHIP.tsv
///   says `Vec<ICodeLoader>`; that row needs an `overrides.tsv` entry, not a hand edit here.
/// - `closeable`: `@Nullable Closeable`, `Option<Box<dyn Closeable>>`.
pub struct MergeCodeLoader {
	code_loaders: JList<Shared<dyn ICodeLoader>>,
	closeable: Option<Box<dyn Closeable>>,
}

impl MergeCodeLoader {
	/// Java `public MergeCodeLoader(List<ICodeLoader> codeLoaders)`: `this(codeLoaders, null)`.
	pub fn new_list(code_loaders: JList<Shared<dyn ICodeLoader>>) -> MergeCodeLoader {
		MergeCodeLoader::new_list_closeable(code_loaders, None)
	}

	/// Java `public MergeCodeLoader(List<ICodeLoader> codeLoaders, @Nullable Closeable closeable)`.
	pub fn new_list_closeable(
		code_loaders: JList<Shared<dyn ICodeLoader>>,
		closeable: Option<Box<dyn Closeable>>,
	) -> MergeCodeLoader {
		MergeCodeLoader { code_loaders, closeable }
	}
}

impl ICodeLoader for MergeCodeLoader {
	/// Java `public void visitClasses(Consumer<IClassData> consumer)`.
	fn visit_classes(&mut self, consumer: &mut dyn FnMut(Shared<dyn IClassData>)) {
		// JAVA: for (ICodeLoader codeLoader : codeLoaders) codeLoader.visitClasses(consumer);
		for code_loader in self.code_loaders.iter() {
			code_loader.get().visit_classes(&mut *consumer);
		}
	}

	/// Java `public boolean isEmpty()`.
	fn is_empty(&self) -> bool {
		for code_loader in self.code_loaders.iter() {
			if !code_loader.get().is_empty() {
				return false;
			}
		}
		true
	}
}

impl Closeable for MergeCodeLoader {
	/// Java `public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		for code_loader in self.code_loaders.iter() {
			code_loader.get().close()?;
		}
		if let Some(closeable) = self.closeable.as_mut() {
			closeable.close()?;
		}
		Ok(())
	}
}
