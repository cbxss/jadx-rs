// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/KotlinSmapOptions.kt

use std::sync::LazyLock;

use jadx_core::api::plugins::options::impl_::base_plugin_options_builder::{
	BasePluginOptionsBuilder, BasePluginOptionsBuilderImpl,
};
use jadx_core::api::plugins::options::impl_::option_builder::OptionBuilder;
use jadx_core::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use jadx_core::api::plugins::options::option_description::OptionDescription;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::kotlin::smap::kotlin_smap_plugin::PLUGIN_ID;

// JAVA: `companion object { const val CLASS_ALIAS_SOURCE_DBG_OPT = "$PLUGIN_ID.class-alias-source-dbg" }`.
// PORTING.md 19c: a String `const val` follows the `static final String` pattern (`pub static
// LazyLock<JStr>`, like jadx-dex-input's `PLUGIN_ID`); Rust has no associated statics, so it is a
// module-level static of this file (`KotlinSmapOptions.CLASS_ALIAS_SOURCE_DBG_OPT` ->
// `kotlin_smap_options::CLASS_ALIAS_SOURCE_DBG_OPT`). The string template is built inside the
// `LazyLock`.

/// Kotlin `const val CLASS_ALIAS_SOURCE_DBG_OPT = "$PLUGIN_ID.class-alias-source-dbg"`.
pub static CLASS_ALIAS_SOURCE_DBG_OPT: LazyLock<JStr> = LazyLock::new(|| {
	let mut sb = JStrBuilder::new();
	sb.append(&PLUGIN_ID).append_str(".class-alias-source-dbg");
	sb.build()
});

/// Kotlin `class KotlinSmapOptions : BasePluginOptionsBuilder()`.
///
/// The superclass is embedded as `base` (like jadx-dex-input's `DexInputOptions`); the abstract
/// `registerOptions()` is implemented through [`BasePluginOptionsBuilderImpl`].
pub struct KotlinSmapOptions {
	/// Kotlin superclass `BasePluginOptionsBuilder` state.
	base: BasePluginOptionsBuilder,
	/// Kotlin `var isClassAliasSourceDbg: Boolean = true; private set`.
	// JAVA: a `Shared<bool>` because the `'static` setter closure registered in
	// `registerOptions()` (`.setter { isClassAliasSourceDbg = it }`) writes it and cannot borrow
	// `self`. The private setter is only used by that closure, so no `set_class_alias_source_dbg()`.
	is_class_alias_source_dbg: Shared<bool>,
}

impl BasePluginOptionsBuilderImpl for KotlinSmapOptions {
	fn base(&self) -> &BasePluginOptionsBuilder {
		&self.base
	}

	fn base_mut(&mut self) -> &mut BasePluginOptionsBuilder {
		&mut self.base
	}

	/// Kotlin `override fun registerOptions()`.
	fn register_options(&mut self) {
		let field = self.is_class_alias_source_dbg.clone();
		let option = self.base.bool_option(CLASS_ALIAS_SOURCE_DBG_OPT.clone());
		// JAVA: the option default is `false` although the property initializer is `true`; kept
		// exactly as in the Kotlin source.
		option
			.get()
			.description_string(JStr::from("rename class alias from SourceDebugExtension"))
			.default_value_t(false)
			.setter(Box::new(move |v: bool| {
				*field.get() = v;
			}));
	}
}

impl KotlinSmapOptions {
	/// Kotlin implicit primary constructor `KotlinSmapOptions()`: the property initializer
	/// (`= true`) runs, then the superclass constructor body runs `registerOptions()` and validates
	/// the options.
	// JAVA: on the JVM the superclass constructor (which calls `registerOptions()`) runs before
	// the subclass property initializer; the setter only runs later from `setOptions`, so the
	// order makes no difference here. Rust builds the struct first, then calls `init`.
	pub fn new() -> KotlinSmapOptions {
		let mut this = KotlinSmapOptions {
			base: BasePluginOptionsBuilder::new(),
			is_class_alias_source_dbg: Shared::new(true),
		};
		BasePluginOptionsBuilder::init(&mut this);
		this
	}

	/// Kotlin getter of `isClassAliasSourceDbg`.
	pub fn is_class_alias_source_dbg(&self) -> bool {
		*self.is_class_alias_source_dbg.get()
	}

	/// Kotlin `fun isClassSourceDbg(): Boolean = isClassAliasSourceDbg`.
	pub fn is_class_source_dbg(&self) -> bool {
		self.is_class_alias_source_dbg()
	}
}

/// Kotlin inherited members of `BasePluginOptionsBuilder` (its `JadxPluginOptions`
/// implementation), delegated to the embedded superclass state.
impl JadxPluginOptions for KotlinSmapOptions {
	fn set_options(&mut self, options: &HashMap<JStr, JStr>) {
		<BasePluginOptionsBuilder as JadxPluginOptions>::set_options(&mut self.base, options);
	}

	fn get_options_descriptions(&self) -> Option<&JList<Shared<dyn OptionDescription>>> {
		<BasePluginOptionsBuilder as JadxPluginOptions>::get_options_descriptions(&self.base)
	}
}
