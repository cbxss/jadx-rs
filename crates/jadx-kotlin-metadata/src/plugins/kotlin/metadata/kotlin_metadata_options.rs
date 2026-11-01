// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/KotlinMetadataOptions.kt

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

use crate::plugins::kotlin::metadata::kotlin_metadata_plugin::PLUGIN_ID;

// JAVA: `companion object { const val X = "$PLUGIN_ID.x" }`. PORTING.md 19c: a String `const val`
// follows the `static final String` pattern (`pub static LazyLock<JStr>`, like jadx-dex-input's
// `PLUGIN_ID`); Rust has no associated statics, so they are module-level statics of this file
// (`KotlinMetadataOptions.CLASS_ALIAS_OPT` -> `kotlin_metadata_options::CLASS_ALIAS_OPT`). The
// string template is built inside the `LazyLock`.

/// Kotlin `const val CLASS_ALIAS_OPT = "$PLUGIN_ID.class-alias"`.
pub static CLASS_ALIAS_OPT: LazyLock<JStr> = LazyLock::new(|| plugin_opt(".class-alias"));
/// Kotlin `const val METHOD_ARGS_OPT = "$PLUGIN_ID.method-args"`.
pub static METHOD_ARGS_OPT: LazyLock<JStr> = LazyLock::new(|| plugin_opt(".method-args"));
/// Kotlin `const val FIELDS_OPT = "$PLUGIN_ID.fields"`.
pub static FIELDS_OPT: LazyLock<JStr> = LazyLock::new(|| plugin_opt(".fields"));
/// Kotlin `const val COMPANION_OPT = "$PLUGIN_ID.companion"`.
pub static COMPANION_OPT: LazyLock<JStr> = LazyLock::new(|| plugin_opt(".companion"));
/// Kotlin `const val DATA_CLASS_OPT = "$PLUGIN_ID.data-class"`.
pub static DATA_CLASS_OPT: LazyLock<JStr> = LazyLock::new(|| plugin_opt(".data-class"));
/// Kotlin `const val TO_STRING_OPT = "$PLUGIN_ID.to-string"`.
pub static TO_STRING_OPT: LazyLock<JStr> = LazyLock::new(|| plugin_opt(".to-string"));
/// Kotlin `const val GETTERS_OPT = "$PLUGIN_ID.getters"`.
pub static GETTERS_OPT: LazyLock<JStr> = LazyLock::new(|| plugin_opt(".getters"));

/// The string template `"$PLUGIN_ID<suffix>"`.
fn plugin_opt(suffix: &str) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append(&PLUGIN_ID).append_str(suffix);
	sb.build()
}

/// Kotlin `class KotlinMetadataOptions : BasePluginOptionsBuilder()`.
///
/// The superclass is embedded as `base` (like jadx-dex-input's `DexInputOptions`); the abstract
/// `registerOptions()` is implemented through [`BasePluginOptionsBuilderImpl`].
///
/// Each `var isX: Boolean = true; private set` property is a `Shared<bool>`: the `'static` setter
/// closure registered in `registerOptions()` (`.setter { isX = it }`) writes it and cannot borrow
/// `self`. The private setters are only used by those closures, so no `set_x()` is generated.
pub struct KotlinMetadataOptions {
	/// Kotlin superclass `BasePluginOptionsBuilder` state.
	base: BasePluginOptionsBuilder,
	/// Kotlin `var isClassAlias: Boolean = true`.
	is_class_alias: Shared<bool>,
	/// Kotlin `var isMethodArgs: Boolean = true`.
	is_method_args: Shared<bool>,
	/// Kotlin `var isFields: Boolean = true`.
	is_fields: Shared<bool>,
	/// Kotlin `var isCompanion: Boolean = true`.
	is_companion: Shared<bool>,
	/// Kotlin `var isDataClass: Boolean = true`.
	is_data_class: Shared<bool>,
	/// Kotlin `var isToString: Boolean = true`.
	is_to_string: Shared<bool>,
	/// Kotlin `var isGetters: Boolean = true`.
	is_getters: Shared<bool>,
}

/// One `boolOption(name).description(desc).defaultValue(true).setter { field = it }` chain.
fn register_bool_option(base: &mut BasePluginOptionsBuilder, name: JStr, desc: &str, field: &Shared<bool>) {
	let field = field.clone();
	let option = base.bool_option(name);
	option
		.get()
		.description_string(JStr::from(desc))
		.default_value_t(true)
		.setter(Box::new(move |v: bool| {
			*field.get() = v;
		}));
}

impl BasePluginOptionsBuilderImpl for KotlinMetadataOptions {
	fn base(&self) -> &BasePluginOptionsBuilder {
		&self.base
	}

	fn base_mut(&mut self) -> &mut BasePluginOptionsBuilder {
		&mut self.base
	}

	/// Kotlin `override fun registerOptions()`.
	fn register_options(&mut self) {
		register_bool_option(&mut self.base, CLASS_ALIAS_OPT.clone(), "rename class alias", &self.is_class_alias);
		register_bool_option(
			&mut self.base,
			METHOD_ARGS_OPT.clone(),
			"rename function arguments",
			&self.is_method_args,
		);
		register_bool_option(&mut self.base, FIELDS_OPT.clone(), "rename fields", &self.is_fields);
		register_bool_option(&mut self.base, COMPANION_OPT.clone(), "rename companion object", &self.is_companion);
		register_bool_option(&mut self.base, DATA_CLASS_OPT.clone(), "add data class modifier", &self.is_data_class);
		register_bool_option(
			&mut self.base,
			TO_STRING_OPT.clone(),
			"rename fields using toString",
			&self.is_to_string,
		);
		register_bool_option(
			&mut self.base,
			GETTERS_OPT.clone(),
			"rename simple getters to field names",
			&self.is_getters,
		);
	}
}

impl KotlinMetadataOptions {
	/// Kotlin implicit primary constructor `KotlinMetadataOptions()`: property initializers
	/// (`= true`) run, then the superclass constructor body runs `registerOptions()` and validates
	/// the options.
	// JAVA: on the JVM the superclass constructor (which calls `registerOptions()`) runs before
	// the subclass property initializers; the setters only run later from `setOptions`, so the
	// order makes no difference here. Rust builds the struct first, then calls `init`.
	pub fn new() -> KotlinMetadataOptions {
		let mut this = KotlinMetadataOptions {
			base: BasePluginOptionsBuilder::new(),
			is_class_alias: Shared::new(true),
			is_method_args: Shared::new(true),
			is_fields: Shared::new(true),
			is_companion: Shared::new(true),
			is_data_class: Shared::new(true),
			is_to_string: Shared::new(true),
			is_getters: Shared::new(true),
		};
		BasePluginOptionsBuilder::init(&mut this);
		this
	}

	/// Kotlin getter of `isClassAlias`.
	pub fn is_class_alias(&self) -> bool {
		*self.is_class_alias.get()
	}

	/// Kotlin getter of `isMethodArgs`.
	pub fn is_method_args(&self) -> bool {
		*self.is_method_args.get()
	}

	/// Kotlin getter of `isFields`.
	pub fn is_fields(&self) -> bool {
		*self.is_fields.get()
	}

	/// Kotlin getter of `isCompanion`.
	pub fn is_companion(&self) -> bool {
		*self.is_companion.get()
	}

	/// Kotlin getter of `isDataClass`.
	pub fn is_data_class(&self) -> bool {
		*self.is_data_class.get()
	}

	/// Kotlin getter of `isToString`.
	pub fn is_to_string(&self) -> bool {
		*self.is_to_string.get()
	}

	/// Kotlin getter of `isGetters`.
	pub fn is_getters(&self) -> bool {
		*self.is_getters.get()
	}

	/// Kotlin `fun isPreparePassNeeded(): Boolean = isClassAlias`.
	pub fn is_prepare_pass_needed(&self) -> bool {
		self.is_class_alias()
	}

	/// Kotlin `fun isDecompilePassNeeded(): Boolean`.
	pub fn is_decompile_pass_needed(&self) -> bool {
		self.is_method_args()
			|| self.is_fields()
			|| self.is_companion()
			|| self.is_data_class()
			|| self.is_to_string()
			|| self.is_getters()
	}
}

/// Kotlin inherited members of `BasePluginOptionsBuilder` (its `JadxPluginOptions`
/// implementation), delegated to the embedded superclass state.
impl JadxPluginOptions for KotlinMetadataOptions {
	fn set_options(&mut self, options: &HashMap<JStr, JStr>) {
		<BasePluginOptionsBuilder as JadxPluginOptions>::set_options(&mut self.base, options);
	}

	fn get_options_descriptions(&self) -> Option<&JList<Shared<dyn OptionDescription>>> {
		<BasePluginOptionsBuilder as JadxPluginOptions>::get_options_descriptions(&self.base)
	}
}
