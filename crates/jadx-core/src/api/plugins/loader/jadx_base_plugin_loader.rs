// Ported from jadx-core/src/main/java/jadx/api/plugins/loader/JadxBasePluginLoader.java

// NOTE (guide gap): `ServiceLoader.load(JadxPlugin.class)` (classpath SPI lookup) has no
// counterpart in the shared core: no `crate::java::util::ServiceLoader` exists and TYPES.tsv has
// no `java.util.ServiceLoader` row. `load()` is unresolved until the shared core provides it.
// The `Closeable` supertrait is the same unresolved import as in `jadx_plugin_loader.rs`
// (`crate::java::io::Closeable`, see the note there).

use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::api::plugins::loader::jadx_plugin_loader::JadxPluginLoader;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::{JList, JResult};

/// Java `public class JadxBasePluginLoader implements JadxPluginLoader`.
///
/// Loading plugins from current classpath. No fields; default constructor -> `new()`.
/// TYPES.tsv: scope `value`, equality `identity`, so no `PartialEq` is derived.
pub struct JadxBasePluginLoader;

impl JadxBasePluginLoader {
	/// Java implicit default constructor.
	pub fn new() -> Self {
		JadxBasePluginLoader
	}
}

impl JadxPluginLoader for JadxBasePluginLoader {
	/// Java `public List<JadxPlugin> load()`.
	fn load(&mut self) -> JList<Shared<dyn JadxPlugin>> {
		let mut list: JList<Shared<dyn JadxPlugin>> = JList::new();
		// JAVA: ServiceLoader<JadxPlugin> plugins = ServiceLoader.load(JadxPlugin.class);
		todo!("JadxBasePluginLoader.java:18: needs crate::java::util::ServiceLoader: ServiceLoader.load(JadxPlugin.class) classpath SPI lookup, not in shared core");
		// JAVA: for (JadxPlugin plugin : plugins) { list.add(plugin); }
		list
	}
}

impl Closeable for JadxBasePluginLoader {
	/// Java `public void close() throws IOException`; "nothing to close".
	fn close(&mut self) -> JResult<()> {
		Ok(())
	}
}
