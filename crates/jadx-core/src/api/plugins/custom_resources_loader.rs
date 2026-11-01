// Ported from jadx-core/src/main/java/jadx/api/plugins/CustomResourcesLoader.java

// NOTE (guide gap): `crate::java::io::Closeable` and `crate::java::io::File` do not exist yet
// (jadx-java/src/java/mod.rs declares no `io` module). Same supertrait shape as `ICodeCache` and
// `JadxPluginLoader`; phase 4 reports the missing module together with the rest of `java.io`.

use crate::api::resource_file::ResourceFile;
use crate::api::resources_loader::{ResourcesLoadCx, ResourcesLoader};
use crate::java::io::{Closeable, File};
use crate::java::JList;

/// Java `public interface CustomResourcesLoader extends Closeable`.
///
/// Interface with open implementors (plugin-provided loaders), so it is a `trait` (PORTING.md:
/// interface with open impls -> `trait`). TYPES.tsv: scope `value`, equality `identity`, empty
/// Rust column, so the holders are `Vec<Box<dyn CustomResourcesLoader>>`-style owned values
/// (`JadxDecompiler.customResourcesLoaders` is owned, OWNERSHIP.tsv).
///
/// `Closeable` is the supertrait, mirroring Java's `extends Closeable`. The inherited
/// `close() throws IOException` is declared by `Closeable`, not here, so it is not repeated.
///
/// Mutation: an implementor may keep state across `load` calls, so `load` takes `&mut self`
/// (same convention as `JadxPluginLoader::load`).
pub trait CustomResourcesLoader: Closeable {
	/// Java `boolean load(ResourcesLoader loader, List<ResourceFile> list, File file)`.
	///
	/// Loads resources from `file` and appends the resulting `ResourceFile`s to `list`.
	/// Returns `true` if the file was loaded. No checked exceptions are declared, so no `JResult`.
	///
	/// `cx` is the borrowed decompiler context (rule 13e) so an implementor can call back into
	/// `loader.default_load_file(cx, ...)` / `add_entry`, which need it.
	fn load(&mut self, loader: &ResourcesLoader, cx: &mut ResourcesLoadCx<'_>, list: &mut JList<ResourceFile>, file: &File) -> bool;
}
