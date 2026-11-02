// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/RenameMappingsOptions.java

use std::marker::PhantomData;
use std::sync::LazyLock;

use jadx_core::api::plugins::options::impl_::base_plugin_options_builder::{
	BasePluginOptionsBuilder, BasePluginOptionsBuilderImpl,
};
use jadx_core::api::plugins::options::impl_::option_builder::OptionBuilder;
use jadx_core::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use jadx_core::api::plugins::options::option_description::OptionDescription;
use jadx_core::api::plugins::options::option_flag::OptionFlag;
use jadx_core::core::utils::list_utils;
use jadx_core::ir::context::JavaToStringNoCx;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::ext::mapping_io::format::mapping_format::MappingFormat;
use crate::plugins::mappings::rename_mappings_plugin::PLUGIN_ID;

/// Java `public static final String INVERT_OPT = PLUGIN_ID + ".invert";`
pub static INVERT_OPT: LazyLock<JStr> = LazyLock::new(|| PLUGIN_ID.concat(&JStr::from(".invert")));
/// Java `public static final String FORMAT_OPT = PLUGIN_ID + ".format";`
pub static FORMAT_OPT: LazyLock<JStr> = LazyLock::new(|| PLUGIN_ID.concat(&JStr::from(".format")));

/// Java `@Nullable MappingFormat` as an option value (null = 'auto'). A local newtype so that
/// `String.valueOf(value)` in `BasePluginOptionsBuilder.parseOption` can be implemented here
/// (`JavaToStringNoCx` and `Option` are both foreign to this crate).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct NullableMappingFormat(Option<MappingFormat>);

impl JavaToStringNoCx for NullableMappingFormat {
	/// Java `String.valueOf(format)`: "null", or `Enum.toString()` == `name()` (MappingFormat does
	/// not override `toString`).
	fn java_to_string_no_cx(&self) -> JStr {
		match self.0 {
			None => JStr::from("null"),
			Some(f) => JStr::from(f.name()),
		}
	}
}

/// Java `public class RenameMappingsOptions extends BasePluginOptionsBuilder`.
///
/// The superclass is embedded as `base` (like jadx-dex-input's `DexInputOptions`); the abstract
/// `registerOptions()` is implemented through [`BasePluginOptionsBuilderImpl`]. The fields are
/// `Shared` because the `'static` setter closures registered in `registerOptions()` write them
/// and cannot borrow `self`.
pub struct RenameMappingsOptions {
	/// Java superclass `BasePluginOptionsBuilder` state.
	base: BasePluginOptionsBuilder,
	/// Java `private boolean invert = false;`
	invert: Shared<bool>,
	/// Java `private @Nullable MappingFormat format = null;`
	///
	/// null value - used for 'auto' option
	format: Shared<Option<MappingFormat>>,
}

impl BasePluginOptionsBuilderImpl for RenameMappingsOptions {
	fn base(&self) -> &BasePluginOptionsBuilder {
		&self.base
	}

	fn base_mut(&mut self) -> &mut BasePluginOptionsBuilder {
		&mut self.base
	}

	/// Java `@Override public void registerOptions()`.
	fn register_options(&mut self) {
		// JAVA: option(FORMAT_OPT, MappingFormat.class) is an `OptionBuilder<MappingFormat>` whose
		// values may be null ('auto'). The Rust type argument is the local `NullableMappingFormat`
		// (an `Option<MappingFormat>`) because `parseOption` needs `String.valueOf(value)`
		// (`JavaToStringNoCx`), which the orphan rule forbids implementing here for `Option<_>`.
		let format = self.format.clone();
		let option = self
			.base
			.option_string_class::<NullableMappingFormat>(FORMAT_OPT.clone(), PhantomData);
		// JAVA: ListUtils.concat(null, MappingFormat.values())
		let all_values: Vec<NullableMappingFormat> =
			MappingFormat::values().iter().map(|v| NullableMappingFormat(Some(*v))).collect();
		option
			.get()
			.description_string(JStr::from("mapping format"))
			.parser(Box::new(|name: JStr| NullableMappingFormat(parse_mapping_format(name))))
			.formatter(Box::new(|v: NullableMappingFormat| -> JStr {
				match v.0 {
					None => JStr::from("AUTO"),
					Some(v) => JStr::from(v.name()),
				}
			}))
			.values_list(list_utils::concat(NullableMappingFormat(None), &all_values))
			.default_value_t(NullableMappingFormat(None))
			.flags(&[OptionFlag::PER_PROJECT, OptionFlag::DISABLE_IN_GUI])
			.setter(Box::new(move |v: NullableMappingFormat| {
				*format.get() = v.0;
			}));

		let invert = self.invert.clone();
		let option = self.base.bool_option(INVERT_OPT.clone());
		option
			.get()
			.description_string(JStr::from("invert mapping on load"))
			.default_value_t(false)
			.flags(&[OptionFlag::PER_PROJECT])
			.setter(Box::new(move |v: bool| {
				*invert.get() = v;
			}));
	}
}

/// Java `private static MappingFormat parseMappingFormat(String name)` (returns null for 'auto').
fn parse_mapping_format(name: JStr) -> Option<MappingFormat> {
	let up_name: JStr = name.to_upper_case_root();
	if up_name == "AUTO" {
		return None;
	}
	Some(MappingFormat::value_of(up_name))
}

impl RenameMappingsOptions {
	/// Java implicit `public RenameMappingsOptions()`: the superclass constructor runs
	/// `registerOptions()` and validates the options. Rust runs that after the struct is built
	/// (see [`BasePluginOptionsBuilder::init`]).
	pub fn new() -> RenameMappingsOptions {
		let mut this = RenameMappingsOptions {
			base: BasePluginOptionsBuilder::new(),
			invert: Shared::new(false),
			format: Shared::new(None),
		};
		BasePluginOptionsBuilder::init(&mut this);
		this
	}

	/// Java `public @Nullable MappingFormat getFormat()`.
	pub fn get_format(&self) -> Option<MappingFormat> {
		*self.format.get()
	}

	/// Java `public boolean isInvert()`.
	pub fn is_invert(&self) -> bool {
		*self.invert.get()
	}

	/// Java `public String getOptionsHashString()`: `format + ":" + invert`
	/// (string concatenation: null -> "null", enum -> `toString()` = `name()`).
	pub fn get_options_hash_string(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		match self.get_format() {
			None => {
				sb.append_str("null");
			}
			Some(f) => {
				sb.append_str(f.name());
			}
		}
		sb.append_str(":").append_str(if self.is_invert() { "true" } else { "false" });
		sb.build()
	}
}

/// Java inherited members of `BasePluginOptionsBuilder` (its `JadxPluginOptions` implementation),
/// delegated to the embedded superclass state.
impl JadxPluginOptions for RenameMappingsOptions {
	fn set_options(&mut self, options: &HashMap<JStr, JStr>) {
		<BasePluginOptionsBuilder as JadxPluginOptions>::set_options(&mut self.base, options);
	}

	fn get_options_descriptions(&self) -> Option<&JList<Shared<dyn OptionDescription>>> {
		<BasePluginOptionsBuilder as JadxPluginOptions>::get_options_descriptions(&self.base)
	}
}
