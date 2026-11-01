// Ported from jadx-core/src/main/java/jadx/core/plugins/JadxPluginsData.java

use std::any::Any;
use std::marker::PhantomData;

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::data::i_jadx_plugins::IJadxPlugins;
use crate::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::core::plugins::jadx_plugin_manager::JadxPluginManager;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::{Shared, WeakShared};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JStr, JStrBuilder};

/// Java `public class JadxPluginsData implements IJadxPlugins`. TYPES.tsv: scope `value`, equality
/// `identity`.
///
/// Field types (OWNERSHIP.tsv, adjusted for aliasing, as in `JadxPluginManager`):
/// - `decompiler`: the table says `JadxDecompiler` by value, but the decompiler owns the plugin
///   manager, which owns this object (back-reference), and this object is built while the
///   decompiler is still inside its `new_cyclic`, so `WeakShared<JadxDecompiler>`. Java never
///   reads it here, so it is kept only for shape (`#[allow(dead_code)]`).
/// - `pluginManager`: OWNERSHIP.tsv `WeakShared<JadxPluginManager>` (resolved question 13b): the
///   manager owns this object through `pluginsData` and builds it inside its own `new_cyclic`.
///   Reads use `get_ref` because they re-enter while `JadxPluginManager::init`/`unload` holds a
///   shared borrow (question 13e).
pub struct JadxPluginsData {
	/// Java `private final JadxDecompiler decompiler`.
	#[allow(dead_code)]
	decompiler: WeakShared<JadxDecompiler>,
	/// Java `private final JadxPluginManager pluginManager`.
	plugin_manager: WeakShared<JadxPluginManager>,
}

impl JadxPluginsData {
	/// Java `public JadxPluginsData(JadxDecompiler decompiler, JadxPluginManager pluginManager)`.
	pub fn new(decompiler: WeakShared<JadxDecompiler>, plugin_manager: WeakShared<JadxPluginManager>) -> JadxPluginsData {
		JadxPluginsData { decompiler, plugin_manager }
	}
}

impl IJadxPlugins for JadxPluginsData {
	/// Java `JadxPluginRuntimeData getById(String pluginId)`.
	fn get_by_id(&self, plugin_id: JStr) -> Shared<dyn JadxPluginRuntimeData> {
		// JAVA: pluginManager.getResolvedPluginContexts().stream() -- the manager guard is held for the
		// whole scan; the body never calls back into the manager and never borrows a context.
		let manager_handle = self.plugin_manager.upgrade();
		let manager = manager_handle.get_ref();
		for p in manager.get_resolved_plugin_contexts().iter() {
			// JAVA: p.getPluginId().equals(pluginId)
			// The key caches the (final) plugin id, so the context is never borrowed: a plugin may call
			// this from its own `init`, while its context is exclusively held by `PluginContext::init`.
			if p.plugin_id() == &plugin_id {
				// `.findFirst()`: the `PluginContext` handle itself (same object as in the manager).
				return p.context().clone().upcast(|a| a as _);
			}
		}
		// JAVA: .orElseThrow(() -> new JadxRuntimeException("Plugin with id '" + pluginId + "' not found"))
		let mut sb = JStrBuilder::new();
		sb.append_str("Plugin with id '").append(&plugin_id).append_str("' not found");
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	}

	/// Java `JadxPluginRuntimeData getProviding(String provideId)`.
	fn get_providing(&self, provide_id: JStr) -> Shared<dyn JadxPluginRuntimeData> {
		let manager_handle = self.plugin_manager.upgrade();
		let manager = manager_handle.get_ref();
		for p in manager.get_resolved_plugin_contexts().iter() {
			// JAVA: p.getPluginInfo().getProvides().equals(provideId)
			// Cached (final) `provides` on the key: no context borrow (re-entry from a plugin's `init`).
			if p.provides() == &provide_id {
				return p.context().clone().upcast(|a| a as _);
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
	/// filter, so the first match is the one returned.
	fn get_instance<P: JadxPlugin + Any>(&self, plugin_cls: PhantomData<P>) -> Shared<P>
	where
		Self: Sized,
	{
		let manager_handle = self.plugin_manager.upgrade();
		let manager = manager_handle.get_ref();
		for p in manager.get_resolved_plugin_contexts().iter() {
			// JAVA: p.getPluginInstance() -- cached (final) on the key: no context borrow (re-entry
			// from a plugin's `init`).
			let instance = p.plugin_instance().clone();
			// JAVA: .filter(p -> p.getPluginInstance().getClass().equals(pluginCls)).map(p -> (P) ...)
			// `Shared::downcast` checks the recorded type id and never calls the `as_any` closure, so no
			// `JadxPlugin: Any` supertrait is needed.
			if let Some(found) = instance.downcast::<P>(|_| unreachable!("Shared::downcast does not call as_any")) {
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
