// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/KotlinMetadataOptions.kt

use std::sync::LazyLock;

use crate::api::plugins::options::impl_::base_plugin_options_builder::{
	BasePluginOptionsBuilder, BasePluginOptionsBuilderImpl,
};
use crate::api::plugins::options::impl_::option_builder::OptionBuilder;
use crate::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use crate::api::plugins::options::option_description::OptionDescription;
use crate::ir::Shared;
use crate::java::util::HashMap;
use crate::java::{JList, JStr};
use crate::plugins::kotlin::metadata::kotlin_metadata_plugin::PLUGIN_ID;

/// Kotlin `const val CLASS_ALIAS_OPT = "$PLUGIN_ID.class-alias"` (companion object constants).
pub static CLASS_ALIAS_OPT: LazyLock<JStr> = LazyLock::new(|| opt_name(".class-alias"));
pub static METHOD_ARGS_OPT: LazyLock<JStr> = LazyLock::new(|| opt_name(".method-args"));
pub static FIELDS_OPT: LazyLock<JStr> = LazyLock::new(|| opt_name(".fields"));
pub static COMPANION_OPT: LazyLock<JStr> = LazyLock::new(|| opt_name(".companion"));
pub static DATA_CLASS_OPT: LazyLock<JStr> = LazyLock::new(|| opt_name(".data-class"));
pub static TO_STRING_OPT: LazyLock<JStr> = LazyLock::new(|| opt_name(".to-string"));
pub static GETTERS_OPT: LazyLock<JStr> = LazyLock::new(|| opt_name(".getters"));

fn opt_name(suffix: &str) -> JStr {
	JStr::from(PLUGIN_ID).concat(&JStr::from(suffix))
}

/// Kotlin `class KotlinMetadataOptions : BasePluginOptionsBuilder()`.
///
/// The superclass is embedded as `base`; the `var isX: Boolean = true; private set` properties
/// are `Shared<bool>` cells because the `'static` option setter closures write them
/// (same scheme as `DexInputOptions`).
pub struct KotlinMetadataOptions {
	base: BasePluginOptionsBuilder,
	is_class_alias: Shared<bool>,
	is_method_args: Shared<bool>,
	is_fields: Shared<bool>,
	is_companion: Shared<bool>,
	is_data_class: Shared<bool>,
	is_to_string: Shared<bool>,
	is_getters: Shared<bool>,
}

impl KotlinMetadataOptions {
	/// Kotlin primary constructor: the superclass constructor runs `registerOptions()` and
	/// validates the options; Rust runs that after the struct is built.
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

	pub fn is_class_alias(&self) -> bool {
		*self.is_class_alias.get_ref()
	}

	pub fn is_method_args(&self) -> bool {
		*self.is_method_args.get_ref()
	}

	pub fn is_fields(&self) -> bool {
		*self.is_fields.get_ref()
	}

	pub fn is_companion(&self) -> bool {
		*self.is_companion.get_ref()
	}

	pub fn is_data_class(&self) -> bool {
		*self.is_data_class.get_ref()
	}

	pub fn is_to_string(&self) -> bool {
		*self.is_to_string.get_ref()
	}

	pub fn is_getters(&self) -> bool {
		*self.is_getters.get_ref()
	}

	/// Kotlin `fun isPreparePassNeeded(): Boolean = isClassAlias`.
	pub fn is_prepare_pass_needed(&self) -> bool {
		self.is_class_alias()
	}

	/// Kotlin `fun isDecompilePassNeeded(): Boolean = isMethodArgs || isFields || isCompanion ||
	/// isDataClass || isToString || isGetters`.
	pub fn is_decompile_pass_needed(&self) -> bool {
		self.is_method_args()
			|| self.is_fields()
			|| self.is_companion()
			|| self.is_data_class()
			|| self.is_to_string()
			|| self.is_getters()
	}

	/// `boolOption(name).description(desc).defaultValue(true).setter { field = it }`.
	fn register_bool(&mut self, name: &JStr, desc: &str, field: Shared<bool>) {
		let option = self.base_mut().bool_option(name.clone());
		option
			.get()
			.description_string(JStr::from(desc))
			.default_value_t(true)
			.setter(Box::new(move |v: bool| {
				*field.get() = v;
			}));
	}
}

impl Default for KotlinMetadataOptions {
	fn default() -> Self {
		Self::new()
	}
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
		let f = self.is_class_alias.clone();
		self.register_bool(&CLASS_ALIAS_OPT, "rename class alias", f);
		let f = self.is_method_args.clone();
		self.register_bool(&METHOD_ARGS_OPT, "rename function arguments", f);
		let f = self.is_fields.clone();
		self.register_bool(&FIELDS_OPT, "rename fields", f);
		let f = self.is_companion.clone();
		self.register_bool(&COMPANION_OPT, "rename companion object", f);
		let f = self.is_data_class.clone();
		self.register_bool(&DATA_CLASS_OPT, "add data class modifier", f);
		let f = self.is_to_string.clone();
		self.register_bool(&TO_STRING_OPT, "rename fields using toString", f);
		let f = self.is_getters.clone();
		self.register_bool(&GETTERS_OPT, "rename simple getters to field names", f);
	}
}

/// Inherited `BasePluginOptionsBuilder` members (its `JadxPluginOptions` implementation).
impl JadxPluginOptions for KotlinMetadataOptions {
	fn set_options(&mut self, options: &HashMap<JStr, JStr>) {
		<BasePluginOptionsBuilder as JadxPluginOptions>::set_options(&mut self.base, options);
	}

	fn get_options_descriptions(&self) -> Option<&JList<Shared<dyn OptionDescription>>> {
		<BasePluginOptionsBuilder as JadxPluginOptions>::get_options_descriptions(&self.base)
	}
}
