// Ported from jadx-core/src/main/java/jadx/core/plugins/JadxPluginsData.java

use std::any::Any;
use std::marker::PhantomData;

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::data::i_jadx_plugins::IJadxPlugins;
use crate::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::core::plugins::jadx_plugin_manager::JadxPluginManager;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::Shared;
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JStr, JStrBuilder};

/// Java `public class JadxPluginsData implements IJadxPlugins`. TYPES.tsv: scope `value`, equality
/// `identity`.
///
/// Field types (OWNERSHIP.tsv, adjusted for aliasing, as in `JadxPluginManager`):
/// - `decompiler`: the table says `JadxDecompiler` by value, but the decompiler owns the plugin
///   manager, which owns this object (back-reference), so `Shared<JadxDecompiler>`. Java never
///   reads it here, so it is kept only for shape (`#[allow(dead_code)]`).
/// - `pluginManager`: the manager owns this object through `pluginsData` and this object points back
///   at it, so `Shared<JadxPluginManager>`.
pub struct JadxPluginsData {
	/// Java `private final JadxDecompiler decompiler`.
	#[allow(dead_code)]
	decompiler: Shared<JadxDecompiler>,
	/// Java `private final JadxPluginManager pluginManager`.
	plugin_manager: Shared<JadxPluginManager>,
}

impl JadxPluginsData {
	/// Java `public JadxPluginsData(JadxDecompiler decompiler, JadxPluginManager pluginManager)`.
	pub fn new(decompiler: Shared<JadxDecompiler>, plugin_manager: Shared<JadxPluginManager>) -> JadxPluginsData {
		JadxPluginsData { decompiler, plugin_manager }
	}
}

impl IJadxPlugins for JadxPluginsData {
	/// Java `JadxPluginRuntimeData getById(String pluginId)`.
	fn get_by_id(&self, plugin_id: JStr) -> Shared<dyn JadxPluginRuntimeData> {
		// JAVA: pluginManager.getResolvedPluginContexts().stream() -- the manager guard is held for the
		// whole scan; the body never calls back into the manager.
		let manager = self.plugin_manager.get();
		for p in manager.get_resolved_plugin_contexts().iter() {
			let context = p.context();
			// JAVA: p.getPluginId().equals(pluginId)
			if context.get().get_plugin_id() == &plugin_id {
				// `.findFirst()`: the `PluginContext` handle itself (same object as in the manager).
				return context.clone().upcast(|a| a as _);
			}
		}
		// JAVA: .orElseThrow(() -> new JadxRuntimeException("Plugin with id '" + pluginId + "' not found"))
		let mut sb = JStrBuilder::new();
		sb.append_str("Plugin with id '").append(&plugin_id).append_str("' not found");
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	}

	/// Java `JadxPluginRuntimeData getProviding(String provideId)`.
	fn get_providing(&self, provide_id: JStr) -> Shared<dyn JadxPluginRuntimeData> {
		let manager = self.plugin_manager.get();
		for p in manager.get_resolved_plugin_contexts().iter() {
			let context = p.context();
			// JAVA: p.getPluginInfo().getProvides().equals(provideId)
			if context.get().get_plugin_info().get_provides() == &provide_id {
				return context.clone().upcast(|a| a as _);
			}
		}
		// JAVA: .orElseThrow(() -> new JadxRuntimeException("Plugin providing '" + provideId + "' not found"))
		let mut sb = JStrBuilder::new();
		sb.append_str("Plugin providing '").append(&provide_id).append_str("' not found");
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	}

	/// Java `<P extends JadxPlugin> P getInstance(Class<P> pluginCls)`.
	///
	/// `p.getPluginInstance().getClass().equals(pluginCls)` is an exact class match, which is what
	/// `Shared::downcast::<P>` checks (`is::<P>()`); the Java `(P)` cast is then guaranteed by the
	/// filter, so the first match is the one returned. The `dyn JadxPlugin` -> `&dyn Any` coercion
	/// needs `JadxPlugin: Any` (guide gap: the trait has no `Any` supertrait yet).
	fn get_instance<P: JadxPlugin + Any>(&self, plugin_cls: PhantomData<P>) -> Shared<P> {
		let manager = self.plugin_manager.get();
		for p in manager.get_resolved_plugin_contexts().iter() {
			let instance = p.context().get().get_plugin_instance();
			// JAVA: .filter(p -> p.getPluginInstance().getClass().equals(pluginCls)).map(p -> (P) ...)
			if let Some(found) = instance.downcast::<P>(|a| a) {
				return found;
			}
		}
		// JAVA: .orElseThrow(() -> new JadxRuntimeException("Plugin class '" + pluginCls + "' not found"))
		// `Class.toString()` is "class <fqcn>" from the JVM; there is no Java `Class` object here, so the
		// Rust type name stands in (DIVERGENCES.md: class names in messages).
		let mut sb = JStrBuilder::new();
		sb.append_str("Plugin class '")
			.append_str("class ")
			.append_str(std::any::type_name::<P>())
			.append_str("' not found");
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	}
}
