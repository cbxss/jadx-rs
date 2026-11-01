// Ported from jadx-core/src/main/java/jadx/api/plugins/loader/JadxPluginLoader.java

// NOTE (guide gap): `crate::java::io::Closeable` does not exist yet. jadx-java/src/java/mod.rs
// declares no `io` module and no `Closeable` type, and TYPES.tsv has no `java.io.Closeable` row.
// The supertrait below is kept Java-shaped (`extends Closeable`); it stays unresolved until the
// shared core provides it: needs crate::java::io::Closeable: java.io.Closeable interface with
// `close() -> JResult<()>`, object-safe. Do not invent a local Closeable trait here.

use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::JList;

/// Java `public interface JadxPluginLoader extends Closeable`.
///
/// Open implementors (`JadxBasePluginLoader`, `JadxExternalPluginsLoader` in jadx-plugins-tools)
/// -> `trait`. TYPES.tsv: scope `value`, equality `identity`, empty Rust column, so the
/// `JadxPlugin` elements of the returned `List<JadxPlugin>` are `Shared<dyn JadxPlugin>` handles
/// (PORTING.md resolved question 9). `Closeable` is the supertrait; `close()` comes from it and is
/// not redeclared here.
///
/// The method takes `&mut self`: implementors may mutate their own state inside `load()`.
/// `JadxExternalPluginsLoader.load()` calls its own `close()` (which closes and clears its
/// `classLoaders`) before collecting plugins, so the trait must allow that mutation. Callers reach
/// the loader through the owned `Option<Box<dyn JadxPluginLoader>>` in `JadxArgs`, so `&mut` is
/// available at the call sites (`JadxDecompiler.java:217`, `JCommanderWrapper.java:280`).
pub trait JadxPluginLoader: Closeable {
	/// Java `List<JadxPlugin> load()`. No checked exceptions are declared, so no `JResult`.
	fn load(&mut self) -> JList<Shared<dyn JadxPlugin>>;
}
