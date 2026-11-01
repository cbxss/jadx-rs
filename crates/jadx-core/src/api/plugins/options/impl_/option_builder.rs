// Ported from jadx-core/src/main/java/jadx/api/plugins/options/impl/OptionBuilder.java

use crate::api::plugins::options::option_flag::OptionFlag;
use crate::api::plugins::options::option_type::OptionType;
use crate::java::jstr::JStr;
use crate::java::list::JList;

/// Java `public interface OptionBuilder<T>`. Interface with open impls → trait
/// (`OptionData` in `BasePluginOptionsBuilder.java`). Every setter returns `this` in Java, so the
/// Rust methods return `&mut Self` for chaining.
///
/// Nullable Java type parameters: `T` is the Java type argument as a whole, so a Java `T` that real
/// code passes as null is instantiated as `T = Option<X>` at the call site, and every method that
/// takes or returns `T` then carries the null through. Example: `RenameMappingsOptions.java:29-34`
/// calls `.defaultValue(null)`, `.parser(..)` returning null for AUTO, `.setter(v -> format = v)`
/// receiving null, `.formatter(v -> v == null ? "AUTO" : ..)` and `.values(ListUtils.concat(null, ..))`
/// on `OptionBuilder<MappingFormat>`; the Rust caller must use `OptionBuilder<Option<MappingFormat>>`.
/// The method signatures are the same for every `T`.
pub trait OptionBuilder<T> {
	/// Option description (required)
	fn description_string(&mut self, desc: JStr) -> &mut Self;

	/// Java `defaultValue(T defValue)` (`@Nullable T defValue` on the `OptionData` impl). A Java null
	/// default is `def_value` = `None` when `T = Option<X>` (see the trait doc).
	fn default_value_t(&mut self, def_value: T) -> &mut Self;

	/// Function to parse input string into option value (required)
	/// Java `Function<String, T>` → `Box<dyn Fn(JStr) -> T>`; rows in OWNERSHIP.tsv
	/// `BasePluginOptionsBuilder.OptionData.parser` (`Option<Box<dyn Fn/*Function<JStr, T>*/>>`).
	fn parser(&mut self, parser: Box<dyn Fn(JStr) -> T>) -> &mut Self;

	/// Function to format option value into string for build help (required)
	/// Java `Function<T, String>` → `Box<dyn Fn(T) -> JStr>`; rows in OWNERSHIP.tsv
	/// `BasePluginOptionsBuilder.OptionData.formatter` (`Option<Box<dyn Fn/*Function<T, JStr>*/>>`).
	fn formatter(&mut self, formatter: Box<dyn Fn(T) -> JStr>) -> &mut Self;

	/// Function to save/apply parsed option value (required)
	/// Java `Consumer<T>` → `Box<dyn Fn(T)>`; rows in OWNERSHIP.tsv
	/// `BasePluginOptionsBuilder.OptionData.setter` (`Option<Box<dyn Fn/*Consumer<T>*/>>`).
	fn setter(&mut self, setter: Box<dyn Fn(T)>) -> &mut Self;

	/// Possible option values
	fn values_list(&mut self, values: JList<T>) -> &mut Self;

	fn r#type(&mut self, option_type: OptionType) -> &mut Self;

	/// Java varargs `OptionFlag... flags` → slice.
	fn flags(&mut self, flags: &[OptionFlag]) -> &mut Self;
}
