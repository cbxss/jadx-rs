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
/// `PhantomData<P>` (same convention as `option_string_class`). The Java `(P)` cast is checked at
/// the implementor with `Shared::downcast`, hence the `Any` bound. A generic method makes the trait
/// non-object-safe; nothing in Java uses `IJadxPlugins` as a dynamic type.
pub trait IJadxPlugins {
	/// Java `JadxPluginRuntimeData getById(String pluginId)`.
	fn get_by_id(&self, plugin_id: JStr) -> Shared<dyn JadxPluginRuntimeData>;

	/// Java `JadxPluginRuntimeData getProviding(String provideId)`.
	fn get_providing(&self, provide_id: JStr) -> Shared<dyn JadxPluginRuntimeData>;

	/// Java `<P extends JadxPlugin> P getInstance(Class<P> pluginCls)`.
	fn get_instance<P: JadxPlugin + Any>(&self, plugin_cls: PhantomData<P>) -> Shared<P>;
}
