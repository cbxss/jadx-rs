// Ported from jadx-core/src/main/java/jadx/api/plugins/data/IJadxPlugins.java

use std::any::Any;
use std::marker::PhantomData;

use crate::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public interface IJadxPlugins`.
///
/// Interface with open implementors (`JadxPluginsData`, `jadx.core.plugins.JadxPluginsData`), so it
/// is a `trait` (PORTING.md: interface with open impls). TYPES.tsv: scope `value`, equality
/// `identity`.
///
/// Return values:
/// - `JadxPluginRuntimeData` is an interface whose runtime objects live in the plugin manager, so a
///   handle is returned: `Shared<dyn JadxPluginRuntimeData>` (PORTING.md resolved question 9).
/// - Java never returns null here: the implementor throws `JadxRuntimeException` when nothing
///   matches, so no `Option`.
///
/// `getInstance(Class<P>)` is a generic method: `Class<P>` only fixes the type parameter, so it is
/// `PhantomData<P>` (same convention as `option_string_class`). Java
/// `JadxPluginContext.plugins()` returns `IJadxPlugins` as an interface handle, so the trait must
/// be dyn-compatible (`Shared<dyn IJadxPlugins>`). The Java `Class<P>` argument is therefore split
/// in two:
/// - `get_instance_dyn` is the dyn-callable part every implementor provides: the `Class<P>` becomes
///   a class test (`getClass().equals(pluginCls)`, i.e. `Shared::is::<P>`) plus the class name for
///   the "not found" message;
/// - the generic `get_instance` (trait method gated by `Self: Sized`, and the free helpers
///   `get_instance` / `get_plugin_instance` for `dyn IJadxPlugins` callers) builds that test and does
///   the Java `(P)` cast with `Shared::downcast`, hence the `Any` bound.
pub trait IJadxPlugins {
	/// Java `JadxPluginRuntimeData getById(String pluginId)`.
	fn get_by_id(&self, plugin_id: JStr) -> Shared<dyn JadxPluginRuntimeData>;

	/// Java `JadxPluginRuntimeData getProviding(String provideId)`.
	fn get_providing(&self, provide_id: JStr) -> Shared<dyn JadxPluginRuntimeData>;

	/// Dyn-callable body of Java `<P extends JadxPlugin> P getInstance(Class<P> pluginCls)`.
	///
	/// `is_plugin_cls` is the Java `p.getPluginInstance().getClass().equals(pluginCls)` test and
	/// `plugin_cls_name` is the class name used in the `"Plugin class '" + pluginCls + "' not found"`
	/// message. Returns the first matching plugin instance (Java `findFirst()`), throws
	/// `JadxRuntimeException` when none matches.
	fn get_instance_dyn(
		&self,
		is_plugin_cls: &dyn Fn(&Shared<dyn JadxPlugin>) -> bool,
		plugin_cls_name: &'static str,
	) -> Shared<dyn JadxPlugin>;

	/// Java `<P extends JadxPlugin> P getInstance(Class<P> pluginCls)`.
	fn get_instance<P: JadxPlugin + Any>(&self, plugin_cls: PhantomData<P>) -> Shared<P>
	where
		Self: Sized,
	{
		let _ = plugin_cls;
		get_plugin_instance::<P>(self)
	}
}

/// Java `plugins.getInstance(pluginCls)` on an `IJadxPlugins` interface reference
/// (`&dyn IJadxPlugins`): calls `get_instance_dyn` with an exact class test for `P`, then the Java
/// `(P)` cast.
pub fn get_plugin_instance<P: JadxPlugin + Any>(plugins: &dyn IJadxPlugins) -> Shared<P> {
	// JAVA: .filter(p -> p.getPluginInstance().getClass().equals(pluginCls))
	let found = plugins.get_instance_dyn(&|p: &Shared<dyn JadxPlugin>| p.is::<P>(), std::any::type_name::<P>());
	// JAVA: .map(p -> (P) p.getPluginInstance()) -- guaranteed by the class filter above.
	// `Shared::downcast` checks the recorded type id and never calls the `as_any` closure, so no
	// `JadxPlugin: Any` supertrait is needed.
	match found.downcast::<P>(|_| unreachable!("Shared::downcast does not call as_any")) {
		Some(instance) => instance,
		None => unreachable!("get_instance_dyn returned a plugin not matching the class filter"),
	}
}

/// Java `context.plugins().getInstance(pluginCls)` on the `Shared<dyn IJadxPlugins>` handle returned
/// by `JadxPluginContext.plugins()`.
pub fn get_instance<P: JadxPlugin + Any>(plugins: &Shared<dyn IJadxPlugins>, plugin_cls: PhantomData<P>) -> Shared<P> {
	let _ = plugin_cls;
	let guard = plugins.get_ref();
	get_plugin_instance::<P>(&*guard)
}
