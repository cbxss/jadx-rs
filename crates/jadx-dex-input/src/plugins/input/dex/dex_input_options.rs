// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/DexInputOptions.java

use jadx_core::api::plugins::options::impl_::base_plugin_options_builder::{
	BasePluginOptionsBuilder, BasePluginOptionsBuilderImpl,
};
use jadx_core::api::plugins::options::impl_::option_builder::OptionBuilder;
use jadx_core::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use jadx_core::api::plugins::options::option_description::OptionDescription;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr};
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_input_plugin::PLUGIN_ID;

/// Java `public class DexInputOptions extends BasePluginOptionsBuilder`.
///
/// The superclass is embedded as `base` (PORTING.md rule 5); the subclass implements the abstract
/// `registerOptions()` through [`BasePluginOptionsBuilderImpl`].
pub struct DexInputOptions {
	/// Java superclass `BasePluginOptionsBuilder` state.
	base: BasePluginOptionsBuilder,
	/// Java `private boolean verifyChecksum;` (no initializer, so `false`). Shared with the
	/// `'static` setter closure, which writes it (`v -> verifyChecksum = v`); the closure cannot
	/// borrow `self`. OWNERSHIP.tsv says plain `bool` — see guide_gaps.
	verify_checksum: Shared<bool>,
}

impl BasePluginOptionsBuilderImpl for DexInputOptions {
	fn base(&self) -> &BasePluginOptionsBuilder {
		&self.base
	}

	fn base_mut(&mut self) -> &mut BasePluginOptionsBuilder {
		&mut self.base
	}

	/// Java `@Override public void registerOptions()`.
	fn register_options(&mut self) {
		let name = PLUGIN_ID.concat(&JStr::from(".verify-checksum"));
		let verify_checksum = self.verify_checksum.clone();
		let option = self.base_mut().bool_option(name);
		option
			.get()
			.description_string(JStr::from("verify dex file checksum before load"))
			.default_value_t(true)
			.setter(Box::new(move |v: bool| {
				*verify_checksum.get() = v;
			}));
	}
}

impl DexInputOptions {
	/// Java implicit `public DexInputOptions()`: the superclass constructor runs
	/// `registerOptions()` and validates the options. Rust runs that after the struct is built
	/// (see [`BasePluginOptionsBuilder::init`]).
	pub fn new() -> DexInputOptions {
		let mut this = DexInputOptions {
			base: BasePluginOptionsBuilder::new(),
			verify_checksum: Shared::new(false),
		};
		BasePluginOptionsBuilder::init(&mut this);
		this
	}

	/// Java `public boolean isVerifyChecksum()`.
	pub fn is_verify_checksum(&self) -> bool {
		*self.verify_checksum.get()
	}
}

/// Java inherited members of `BasePluginOptionsBuilder` (its `JadxPluginOptions` implementation),
/// delegated to the embedded superclass state.
impl JadxPluginOptions for DexInputOptions {
	fn set_options(&mut self, options: &HashMap<JStr, JStr>) {
		<BasePluginOptionsBuilder as JadxPluginOptions>::set_options(&mut self.base, options);
	}

	fn get_options_descriptions(&self) -> Option<&JList<Shared<dyn OptionDescription>>> {
		<BasePluginOptionsBuilder as JadxPluginOptions>::get_options_descriptions(&self.base)
	}
}
