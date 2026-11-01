// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/ICodeLoader.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.Closeable`). This file uses
// `jadx_java::java::io::Closeable` with the same shape `IZipParser` assumes: `fn close(&mut self)
// -> JResult<()>` plus `to_jstring`. Phase 4 reports the missing module.
use jadx_java::java::io::Closeable;
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_class_data::IClassData;

/// Java `public interface ICodeLoader extends Closeable`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity` and an empty Rust column, so every holder is
/// `Shared<dyn ICodeLoader>`. Implementors: `EmptyCodeLoader`, `MergeCodeLoader` and `DexLoadResult`
/// (`jadx.plugins.input.dex`); `JavaLoadResult` (`jadx.plugins.input.java`) implements it too.
///
/// `Closeable` is a supertrait, mirroring Java's `extends Closeable`. The inherited
/// `close() throws IOException` is a checked exception, so it returns `JResult<()>`.
///
/// Mutation: `visitClasses` takes `&mut self`. The implementors read lazily loaded readers and
/// forward to them (`MergeCodeLoader` iterates its `codeLoaders`), so the receiver is mutable.
/// `isEmpty` only reads state.
pub trait ICodeLoader: Closeable {
	/// Java `void visitClasses(Consumer<IClassData> consumer)`.
	/// `Consumer<T>` is passed as `&mut dyn FnMut(T)` so the trait stays object-safe.
	fn visit_classes(&mut self, consumer: &mut dyn FnMut(Shared<dyn IClassData>));

	/// Java `boolean isEmpty()`.
	fn is_empty(&self) -> bool;
}
