// Ported from jadx-core/src/main/java/jadx/api/plugins/options/impl/BasePluginOptionsBuilder.java

use std::marker::PhantomData;

use crate::api::plugins::options::impl_::option_builder::OptionBuilder;
use crate::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use crate::api::plugins::options::option_description::OptionDescription;
use crate::api::plugins::options::option_flag::OptionFlag;
use crate::api::plugins::options::option_type::OptionType;
use crate::ir::context::JavaToStringNoCx;
use crate::ir::Shared;
use crate::java::exceptions::{self, java_try, EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, RUNTIME_EXCEPTION};
use crate::java::util::{EnumSet, HashMap, JavaEnum};
use crate::java::{Integer, JList, JStr, JStrBuilder, JavaThrowable};
use crate::jthrow;

/// Java `public abstract class BasePluginOptionsBuilder implements JadxPluginOptions`.
///
/// Base class for `JadxPluginOptions` implementation.
/// Override `registerOptions()` method and use *option methods to add option info.
///
/// The abstract class has an implementor in another crate (`DexInputOptions` in jadx-dex-input),
/// so it can't be a closed `kind` enum: this struct holds the base fields, and the subclass embeds
/// it and implements [`BasePluginOptionsBuilderImpl`] (the abstract `registerOptions()`).
/// TYPES.tsv: scope `value`, equality `identity` (no `PartialEq`).
pub struct BasePluginOptionsBuilder {
	/// Java `List<OptionData<?>>` (ArrayList). Each wildcard element is held through two `Shared`
	/// views of the same `OptionData<T>` object (`ptr_eq` identity is the same allocation), kept
	/// index-for-index in step by `add_option`: `options` is the type-erased view used by
	/// `validate`/`parseOption`, `descriptions` the `OptionDescription` view that
	/// `getOptionsDescriptions` returns as a live read-only borrow.
	options: JList<Shared<dyn ErasedOptionData>>,
	descriptions: JList<Shared<dyn OptionDescription>>,
}

/// The members of `OptionData<?>` that `BasePluginOptionsBuilder` uses through the wildcard type
/// (`option.validate()`, `option.name`, the generic `parseOption(OptionData<T>, ..)`).
trait ErasedOptionData {
	fn erased_name(&self) -> JStr;
	fn erased_validate(&self);
	fn erased_parse_option(&self, value: Option<&JStr>);
}

/// `T: JavaToStringNoCx` is the Rust stand-in for `String.valueOf(T)` in `parseOption`'s setter
/// error message (PORTING.md resolved question 11: `JStr`, primitives and every enum implement it).
impl<T: Clone + JavaToStringNoCx + 'static> ErasedOptionData for OptionData<T> {
	fn erased_name(&self) -> JStr {
		self.name.clone()
	}

	fn erased_validate(&self) {
		self.validate();
	}

	fn erased_parse_option(&self, value: Option<&JStr>) {
		parse_option(self, value);
	}
}

/// The abstract part of `BasePluginOptionsBuilder` that a subclass implements.
pub trait BasePluginOptionsBuilderImpl {
	/// Access to the embedded base-class fields.
	fn base(&self) -> &BasePluginOptionsBuilder;
	fn base_mut(&mut self) -> &mut BasePluginOptionsBuilder;

	/// Java `public abstract void registerOptions()`.
	fn register_options(&mut self);
}

impl BasePluginOptionsBuilder {
	/// Field-initializer part of Java `public BasePluginOptionsBuilder()`
	/// (`options = new ArrayList<>()`). The subclass constructor builds itself with this value and
	/// then calls [`BasePluginOptionsBuilder::init`], which runs the constructor body.
	pub fn new() -> BasePluginOptionsBuilder {
		BasePluginOptionsBuilder { options: JList::new(), descriptions: JList::new() }
	}

	/// Body of Java `public BasePluginOptionsBuilder()`: `registerOptions()` (virtual call to the
	/// subclass), then validate every option. Java runs this inside the base constructor; the
	/// subclass constructor must call it once it is built (Rust can't call a virtual method of a
	/// half-built object).
	pub fn init<S: BasePluginOptionsBuilderImpl + ?Sized>(this: &mut S) {
		this.register_options();
		for option in this.base().options.iter() {
			option.get().erased_validate();
		}
	}

	/// Java `public <T> OptionBuilder<T> option(String name)`.
	pub fn option_string<T: Clone + JavaToStringNoCx + 'static>(&mut self, name: JStr) -> Shared<OptionData<T>> {
		self.add_option(OptionData::new(name))
	}

	/// Java `public <T> OptionBuilder<T> option(String name, Class<T> optionType)`.
	/// `Class<T>` only fixes the type parameter: `PhantomData<T>`.
	pub fn option_string_class<T: Clone + JavaToStringNoCx + 'static>(
		&mut self,
		name: JStr,
		_option_type: PhantomData<T>,
	) -> Shared<OptionData<T>> {
		self.add_option(OptionData::new(name))
	}

	/// Java `public OptionBuilder<Boolean> boolOption(String name)`.
	pub fn bool_option(&mut self, name: JStr) -> Shared<OptionData<bool>> {
		let mut data = OptionData::<bool>::new(name.clone());
		data.r#type(OptionType::BOOLEAN)
			// JAVA: Arrays.asList(Boolean.TRUE, Boolean.FALSE) (fixed-size list; never mutated)
			.values_list(JList::from(vec![true, false]))
			.formatter(Box::new(|b: bool| JStr::from(if b { "yes" } else { "no" })))
			.parser(Box::new(move |val: JStr| parse_bool_option(&name, &val)));
		self.add_option(data)
	}

	/// Java `public OptionBuilder<String> strOption(String name)`.
	pub fn str_option(&mut self, name: JStr) -> Shared<OptionData<JStr>> {
		let mut data = OptionData::<JStr>::new(name);
		data.r#type(OptionType::STRING)
			.formatter(Box::new(|v: JStr| v))
			.parser(Box::new(|v: JStr| v));
		self.add_option(data)
	}

	/// Java `public OptionBuilder<Integer> intOption(String name)`.
	pub fn int_option(&mut self, name: JStr) -> Shared<OptionData<i32>> {
		let mut data = OptionData::<i32>::new(name);
		data.r#type(OptionType::NUMBER)
			// Java `Object::toString` on `Integer`: decimal, same as Rust's `i32` display.
			.formatter(Box::new(|v: i32| JStr::from(v.to_string().as_str())))
			// Java `Integer::parseInt` (throws NumberFormatException).
			.parser(Box::new(|v: JStr| -> i32 { Integer::parse_int(&v) }));
		self.add_option(data)
	}

	/// Java `public <E extends Enum<?>> OptionBuilder<E> enumOption(String name, E[] values,
	/// Function<String, E> valueOf)`.
	///
	/// `enum_name` is the Rust stand-in for the implicit virtual `Enum.name()` called on `E`:
	/// ported enums have an inherent `fn name(self) -> &'static str` (PORTING.md resolved
	/// question 8) that `JavaEnum` does not expose, so callers pass `E::name`.
	pub fn enum_option<E: JavaEnum + JavaToStringNoCx>(
		&mut self,
		name: JStr,
		values: &[E],
		value_of: Box<dyn Fn(JStr) -> E>,
		enum_name: fn(E) -> &'static str,
	) -> Shared<OptionData<E>> {
		let mut data = OptionData::<E>::new(name);
		data.r#type(OptionType::STRING)
			// JAVA: Arrays.asList(values) (fixed-size list; never mutated)
			.values_list(JList::from(values.to_vec()))
			// JAVA: v -> v.name().toLowerCase(Locale.ROOT)
			.formatter(Box::new(move |v: E| -> JStr { JStr::from(enum_name(v)).to_lower_case_root() }))
			// JAVA: v -> valueOf.apply(v.toUpperCase(Locale.ROOT))
			.parser(Box::new(move |v: JStr| -> E { value_of(v.to_upper_case_root()) }));
		self.add_option(data)
	}

	/// Java `@Override public void setOptions(Map<String, String> map)`.
	pub fn set_options(&self, map: &HashMap<JStr, JStr>) {
		for option in self.options.iter() {
			let data = option.get();
			let name = data.erased_name();
			data.erased_parse_option(map.get(&name));
		}
	}

	/// Java `@Override public List<OptionDescription> getOptionsDescriptions()`:
	/// `Collections.unmodifiableList(options)`, a live read-only view → a borrow of the list
	/// (PORTING.md rule 6).
	pub fn get_options_descriptions(&self) -> &JList<Shared<dyn OptionDescription>> {
		&self.descriptions
	}
}

impl JadxPluginOptions for BasePluginOptionsBuilder {
	fn set_options(&mut self, options: &HashMap<JStr, JStr>) {
		BasePluginOptionsBuilder::set_options(self, options);
	}

	fn get_options_descriptions(&self) -> Option<&JList<Shared<dyn OptionDescription>>> {
		Some(BasePluginOptionsBuilder::get_options_descriptions(self))
	}
}

/// Java `private static <T> void parseOption(OptionData<T> option, @Nullable String value)`.
fn parse_option<T: Clone + JavaToStringNoCx + 'static>(option: &OptionData<T>, value: Option<&JStr>) {
	let parsed_value: Option<T>;
	match value {
		None => {
			parsed_value = option.default_value.clone();
		}
		Some(value) => {
			match java_try(|| {
				// NPE if the parser is null (Java: option.getParser().apply(..)).
				let parser = option.get_parser().expect("NPE: option parser is null");
				Ok(parser(value.clone()))
			}) {
				Ok(v) => parsed_value = Some(v),
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let mut msg = JStrBuilder::new();
					msg.append_str("Parse failed for option: ")
						.append(&option.name)
						.append_str(", value: ")
						.append(value);
					exceptions::throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg.build()).with_cause(e));
				}
				Err(e) => exceptions::throw(e),
			}
		}
	}
	match java_try(|| {
		let setter = option.get_setter().expect("NPE: option setter is null");
		// JAVA: Consumer<T>.accept(null) when no value and no default; `Box<dyn Fn(T)>` can't take
		// null, so this throws NPE here (a Java setter accepting null would not).
		setter(parsed_value.clone().expect("NPE: null option value passed to setter"));
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Setter invoke failed for option: ")
				.append(&option.name)
				.append_str(", value: ");
			match &parsed_value {
				None => {
					msg.append_str("null");
				}
				Some(v) => {
					msg.append(&v.java_to_string_no_cx());
				}
			}
			exceptions::throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg.build()).with_cause(e));
		}
		Err(e) => exceptions::throw(e),
	}
}

/// Java `private static boolean parseBoolOption(String name, String val)`.
fn parse_bool_option(name: &JStr, val: &JStr) -> bool {
	let val_lower: JStr = val.trim().to_lower_case_root();
	if val_lower == "yes" || val_lower == "true" {
		return true;
	}
	if val_lower == "no" || val_lower == "false" {
		return false;
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Unknown value '")
		.append(val)
		.append_str("' for option '")
		.append(name)
		.append_str("', expect: 'yes' or 'no'");
	exceptions::throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg.build()));
}

impl BasePluginOptionsBuilder {
	/// Java `private <T> OptionBuilder<T> addOption(OptionBuilder<T> optionData)`.
	/// Java casts the argument to `OptionData<?>`; every caller passes an `OptionData`, so the
	/// parameter is typed `OptionData<T>`. Returns the handle the caller chains on.
	fn add_option<T: Clone + JavaToStringNoCx + 'static>(&mut self, option_data: OptionData<T>) -> Shared<OptionData<T>> {
		let handle = Shared::new(option_data);
		let data: Shared<dyn ErasedOptionData> = handle.clone().upcast(|a| a as _);
		let description: Shared<dyn OptionDescription> = handle.clone().upcast(|a| a as _);
		self.options.add(data);
		self.descriptions.add(description);
		handle
	}
}

/// Java `protected static class OptionData<T> implements OptionDescription, OptionBuilder<T>`.
/// TYPES.tsv: scope `value`, equality `identity` (no `PartialEq`); held as `Shared<OptionData<T>>`.
pub struct OptionData<T> {
	name: JStr,
	desc: Option<JStr>,
	/// Java `Collections.emptyList()` initially; replaced by `values(List<T>)`.
	values: JList<T>,
	r#type: OptionType,
	flags: EnumSet<OptionFlag>,
	parser: Option<Box<dyn Fn(JStr) -> T>>,
	formatter: Option<Box<dyn Fn(T) -> JStr>>,
	setter: Option<Box<dyn Fn(T)>>,
	default_value: Option<T>,
}

impl<T: Clone + 'static> OptionData<T> {
	/// Java `public OptionData(String name)`.
	pub fn new(name: JStr) -> OptionData<T> {
		OptionData {
			name,
			desc: None,
			values: JList::empty_list(),
			r#type: OptionType::STRING,
			flags: EnumSet::none_of(),
			parser: None,
			formatter: None,
			setter: None,
			default_value: None,
		}
	}

	/// Java `public Function<String, T> getParser()`.
	pub fn get_parser(&self) -> Option<&Box<dyn Fn(JStr) -> T>> {
		self.parser.as_ref()
	}

	/// Java `public Function<T, String> getFormatter()`.
	pub fn get_formatter(&self) -> Option<&Box<dyn Fn(T) -> JStr>> {
		self.formatter.as_ref()
	}

	/// Java `public Consumer<T> getSetter()`.
	pub fn get_setter(&self) -> Option<&Box<dyn Fn(T)>> {
		self.setter.as_ref()
	}

	/// Java `public void validate()`.
	pub fn validate(&self) {
		if self.desc.is_none() || self.desc.as_ref().is_some_and(|d| d.is_empty()) {
			throw_validate_error("Description should be set for option: ", &self.name);
		}
		if self.parser.is_none() {
			throw_validate_error("Parser should be set for option: ", &self.name);
		}
		if self.formatter.is_none() {
			throw_validate_error("Formatter should be set for option: ", &self.name);
		}
		if self.setter.is_none() {
			throw_validate_error("Setter should be set for option: ", &self.name);
		}
	}
}

/// `throw new IllegalArgumentException(<literal> + name)` from `OptionData.validate()`, with the
/// message built as a `JStr`.
fn throw_validate_error(prefix: &str, name: &JStr) -> ! {
	let mut msg = JStrBuilder::new();
	msg.append_str(prefix).append(name);
	exceptions::throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg.build()));
}

impl<T: Clone + 'static> OptionDescription for OptionData<T> {
	/// Java `@Override public String name()`.
	fn name(&self) -> Option<&JStr> {
		Some(&self.name)
	}

	/// Java `@Override public String description()` (null before `description(..)` is called).
	fn description(&self) -> Option<&JStr> {
		self.desc.as_ref()
	}

	/// Java `@Override public List<String> values()`:
	/// `values.stream().map(formatter).collect(Collectors.toList())`, a new list per call.
	fn values(&self) -> Option<JList<JStr>> {
		// Stream.map(null) throws NPE before any element is visited.
		let formatter = self.formatter.as_ref().expect("NPE: option formatter is null");
		let mut result = JList::new();
		for v in self.values.iter() {
			result.add(formatter(v.clone()));
		}
		Some(result)
	}

	/// Java `@Override public @Nullable String defaultValue()`: `formatter.apply(defaultValue)`.
	fn default_value(&self) -> Option<JStr> {
		let formatter = self.formatter.as_ref().expect("NPE: option formatter is null");
		match &self.default_value {
			Some(v) => Some(formatter(v.clone())),
			// JAVA: formatter.apply(null) when no default was set: strOption's `v -> v` returns
			// null, the bool/int/enum formatters throw NPE. The formatter takes a non-null `T`
			// (OptionBuilder: a nullable T is `T = Option<X>`), so this returns null for all.
			// Unreachable in scope (DexInputOptions sets a default); DIVERGENCES.md entry needed.
			None => None,
		}
	}

	/// Java `@Override public OptionType getType()`.
	fn get_type(&self) -> OptionType {
		self.r#type
	}

	/// Java `@Override public Set<OptionFlag> getFlags()`.
	fn get_flags(&self) -> &EnumSet<OptionFlag> {
		&self.flags
	}
}

impl<T: Clone + 'static> OptionBuilder<T> for OptionData<T> {
	/// Java `@Override public OptionBuilder<T> description(String desc)`.
	fn description_string(&mut self, desc: JStr) -> &mut Self {
		self.desc = Some(desc);
		self
	}

	/// Java `@Override public OptionBuilder<T> defaultValue(@Nullable T defValue)`.
	fn default_value_t(&mut self, def_value: T) -> &mut Self {
		self.default_value = Some(def_value);
		self
	}

	/// Java `@Override public OptionBuilder<T> parser(Function<String, T> parser)`.
	fn parser(&mut self, parser: Box<dyn Fn(JStr) -> T>) -> &mut Self {
		self.parser = Some(parser);
		self
	}

	/// Java `@Override public OptionBuilder<T> formatter(Function<T, String> formatter)`.
	fn formatter(&mut self, formatter: Box<dyn Fn(T) -> JStr>) -> &mut Self {
		self.formatter = Some(formatter);
		self
	}

	/// Java `@Override public OptionBuilder<T> setter(Consumer<T> setter)`.
	fn setter(&mut self, setter: Box<dyn Fn(T)>) -> &mut Self {
		self.setter = Some(setter);
		self
	}

	/// Java `@Override public OptionBuilder<T> type(OptionType optionType)`.
	fn r#type(&mut self, option_type: OptionType) -> &mut Self {
		self.r#type = option_type;
		self
	}

	/// Java `@Override public OptionBuilder<T> flags(OptionFlag... flags)`:
	/// `EnumSet.copyOf(Arrays.asList(flags))`, which throws IAE for an empty collection.
	fn flags(&mut self, flags: &[OptionFlag]) -> &mut Self {
		if flags.is_empty() {
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Collection is empty");
		}
		let mut set = EnumSet::none_of();
		for f in flags {
			set.add(*f);
		}
		self.flags = set;
		self
	}

	/// Java `@Override public OptionBuilder<T> values(List<T> values)`.
	fn values_list(&mut self, values: JList<T>) -> &mut Self {
		self.values = values;
		self
	}
}
