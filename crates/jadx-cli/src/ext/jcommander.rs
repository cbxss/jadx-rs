//! JCommander (`com.beust.jcommander`, version 2.0 as pinned by jadx-cli) binding, PORTING.md
//! "External libraries": `jadx_cli::ext::jcommander`.
//!
//! A hand-written port of the parts of JCommander 2.0 that jadx-cli uses: `JCommander.Builder`
//! (`addObject`, `acceptUnknownOptions`, `addCommand`, `build`), `JCommander.parse`, the parameter
//! descriptions (`getParameters`, `getMainParameterDescription`, `getCommands`,
//! `getParsedCommand`, `getUnknownOptions`, `getProgramName`, `getObjects`), `@Parameter` /
//! `@DynamicParameter` / `@Parameters(commandDescription)` metadata, the default converters
//! (`int`, `boolean`, `Path`, `String`, enums, comma-split lists), `DefaultUsageFormatter
//! .getCommandDescription` and `ParameterException`. The control flow follows the JCommander 2.0
//! sources (`JCommander.parseValues`, `ParameterDescription.addValue`, `WrappedParameter.addValue`,
//! `JCommander.convertValue`).
//!
//! Reflection: instead of scanning annotated fields at runtime, a class that JCommander reads
//! implements [`JCommanderObject`]: a static table of its annotated fields
//! ([`ParameterField`]: Java field name, declared type, annotation) in `getDeclaredFields` order,
//! plus `jc_get` / `jc_set` (`Field.get` / `Field.set`) over the boxed [`JValue`] view.
//!
//! Not ported (unused by jadx-cli): default providers, validators (`validateWith`,
//! `validateValueWith`, `IParametersValidator`), `required`, `password`, `@ParametersDelegate`,
//! `@SubParameter`, resource bundles / `descriptionKey`, separators other than `" "`,
//! abbreviated / case-insensitive options, the full usage formatter (jadx prints its own help).

use std::cell::RefCell;
use std::rc::Rc;

use jadx_java::java::exceptions::{throw, RUNTIME_EXCEPTION};
use jadx_java::java::lang::Character;
use jadx_java::java::reflect::JValue;
use jadx_java::java::{JStr, JStrBuilder, JavaThrowable, ThrowableClass};
use jadx_java::shared::Shared;

/// `com.beust.jcommander.ParameterException` (unchecked).
pub static PARAMETER_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.beust.jcommander.ParameterException", parent: Some(&RUNTIME_EXCEPTION) };

/// `com.beust.jcommander.MissingCommandException extends ParameterException`.
pub static MISSING_COMMAND_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.beust.jcommander.MissingCommandException", parent: Some(&PARAMETER_EXCEPTION) };

/// `throw new ParameterException(msg)`.
pub fn throw_parameter_exception(msg: impl Into<JStr>) -> ! {
	throw(JavaThrowable::new(&PARAMETER_EXCEPTION, msg))
}

/// An `IStringConverter` class given as `converter = X.class` / `listConverter = X.class`.
/// JCommander instantiates the converter with its `(String optionName)` constructor if it has one
/// (`instantiateConverter`), so the option name as typed is passed along; converters with only a
/// no-arg constructor ignore it. The result is the converted value in the boxed view.
pub type ConverterFn = fn(option_name: &JStr, value: &JStr) -> JValue;

/// `@com.beust.jcommander.Parameter` (the attributes jadx-cli uses, with JCommander's defaults).
#[derive(Clone, Copy)]
pub struct Parameter {
	/// `names()`; empty = the main parameter.
	pub names: &'static [&'static str],
	pub description: &'static str,
	/// `arity()`; `-1` = JCommander's `DEFAULT_ARITY`.
	pub arity: i32,
	pub variable_arity: bool,
	pub hidden: bool,
	pub help: bool,
	pub default_value_description: &'static str,
	/// `converter()`; `None` = `NoConverter.class`.
	pub converter: Option<ConverterFn>,
	/// `listConverter()`; `None` = `NoConverter.class`.
	pub list_converter: Option<ConverterFn>,
}

impl Parameter {
	/// All attributes at their annotation defaults.
	pub const DEFAULT: Parameter = Parameter {
		names: &[],
		description: "",
		arity: -1,
		variable_arity: false,
		hidden: false,
		help: false,
		default_value_description: "",
		converter: None,
		list_converter: None,
	};
}

/// `@com.beust.jcommander.DynamicParameter`.
#[derive(Clone, Copy)]
pub struct DynamicParameter {
	pub names: &'static [&'static str],
	pub description: &'static str,
	pub hidden: bool,
	/// `assignment()`, default `"="`.
	pub assignment: &'static str,
}

impl DynamicParameter {
	pub const DEFAULT: DynamicParameter = DynamicParameter { names: &[], description: "", hidden: false, assignment: "=" };
}

/// `@com.beust.jcommander.Parameters` on a class (only `commandDescription` is used by jadx).
#[derive(Clone, Copy)]
pub struct Parameters {
	pub command_description: &'static str,
}

/// The annotation on a field.
#[derive(Clone, Copy)]
pub enum ParameterAnnotation {
	Parameter(Parameter),
	DynamicParameter(DynamicParameter),
}

/// The declared Java type of an annotated field (`Field.getType()`), as far as JCommander's
/// behavior depends on it.
#[derive(Clone, Copy)]
pub enum FieldType {
	/// `boolean`.
	Boolean,
	/// `Boolean`.
	BooleanBoxed,
	/// `int`.
	Int,
	/// `String`.
	String,
	/// `java.nio.file.Path`.
	Path,
	/// An enum type: its constants' `name()`s in declaration order (`EnumSet.allOf`). Values are
	/// `JValue::Enum(name)`.
	Enum(fn() -> Vec<&'static str>),
	/// `List<..>` (values `JValue::List`).
	List,
	/// `Set<..>` (values `JValue::List`).
	Set,
	/// `Map<String, String>` (values `JValue::Map`).
	Map,
}

impl FieldType {
	/// `fieldType.isPrimitive()`.
	fn is_primitive(self) -> bool {
		matches!(self, FieldType::Boolean | FieldType::Int)
	}

	/// `isBooleanType`: `Boolean.class` or `boolean.class`.
	fn is_boolean(self) -> bool {
		matches!(self, FieldType::Boolean | FieldType::BooleanBoxed)
	}

	/// `Collection.class.isAssignableFrom(type)`.
	fn is_collection(self) -> bool {
		matches!(self, FieldType::List | FieldType::Set)
	}

	/// `Enum.class.isAssignableFrom(type)`.
	pub fn is_enum(self) -> bool {
		matches!(self, FieldType::Enum(_))
	}

	/// `Map.class.isAssignableFrom` / `type.isAssignableFrom(Map.class)` (the only map type used).
	pub fn is_map(self) -> bool {
		matches!(self, FieldType::Map)
	}
}

/// One annotated field of a [`JCommanderObject`] (`java.lang.reflect.Field` + its annotation).
pub struct ParameterField {
	/// `Field.getName()`: the Java field name.
	pub name: &'static str,
	pub field_type: FieldType,
	pub annotation: ParameterAnnotation,
}

/// An object handed to `JCommander` (`addObject` / `addCommand`): the reflective view JCommander
/// uses in place of `getDeclaredFields` + `Field.get/set`.
pub trait JCommanderObject {
	/// The `@Parameter` / `@DynamicParameter` fields, own declared fields first, then the
	/// superclass's (`getDeclaredFields` order). Fields without these annotations are not listed.
	fn parameter_fields(&self) -> &'static [ParameterField];

	/// `Field.get(this)` by Java field name (boxed view).
	fn jc_get(&self, name: &str) -> JValue;

	/// `Field.set(this, v)` by Java field name.
	fn jc_set(&mut self, name: &str, v: JValue);

	/// `getClass().getAnnotation(Parameters.class)`.
	fn parameters_annotation(&self) -> Option<Parameters> {
		None
	}
}

/// `com.beust.jcommander.Parameterized`: a field and its accessors.
#[derive(Clone, Copy)]
pub struct Parameterized {
	field: &'static ParameterField,
}

impl Parameterized {
	/// `getName()`: the field name.
	pub fn get_name(&self) -> &'static str {
		self.field.name
	}

	/// `getType()`.
	pub fn get_type(&self) -> FieldType {
		self.field.field_type
	}

	/// `get(object)`.
	pub fn get(&self, object: &dyn JCommanderObject) -> JValue {
		object.jc_get(self.field.name)
	}

	/// `set(object, value)`.
	pub fn set(&self, object: &mut dyn JCommanderObject, value: JValue) {
		object.jc_set(self.field.name, value)
	}

	/// `getParameter()`: `null` for a `@DynamicParameter`.
	pub fn get_parameter(&self) -> Option<&'static Parameter> {
		match &self.field.annotation {
			ParameterAnnotation::Parameter(p) => Some(p),
			ParameterAnnotation::DynamicParameter(_) => None,
		}
	}

	/// `isDynamicParameter()`.
	pub fn is_dynamic_parameter(&self) -> bool {
		matches!(self.field.annotation, ParameterAnnotation::DynamicParameter(_))
	}
}

/// `com.beust.jcommander.WrappedParameter`: the common view of `@Parameter` / `@DynamicParameter`.
#[derive(Clone, Copy)]
pub struct WrappedParameter {
	annotation: &'static ParameterAnnotation,
}

impl WrappedParameter {
	pub fn names(&self) -> &'static [&'static str] {
		match self.annotation {
			ParameterAnnotation::Parameter(p) => p.names,
			ParameterAnnotation::DynamicParameter(p) => p.names,
		}
	}

	/// `arity()`: `-1` for a dynamic parameter.
	pub fn arity(&self) -> i32 {
		match self.annotation {
			ParameterAnnotation::Parameter(p) => p.arity,
			ParameterAnnotation::DynamicParameter(_) => -1,
		}
	}

	pub fn hidden(&self) -> bool {
		match self.annotation {
			ParameterAnnotation::Parameter(p) => p.hidden,
			ParameterAnnotation::DynamicParameter(p) => p.hidden,
		}
	}

	pub fn variable_arity(&self) -> bool {
		match self.annotation {
			ParameterAnnotation::Parameter(p) => p.variable_arity,
			ParameterAnnotation::DynamicParameter(_) => false,
		}
	}

	/// `isHelp()`: `parameter != null && parameter.help()`.
	pub fn is_help(&self) -> bool {
		match self.annotation {
			ParameterAnnotation::Parameter(p) => p.help,
			ParameterAnnotation::DynamicParameter(_) => false,
		}
	}

	/// `getAssignment()`: `""` for a `@Parameter`.
	pub fn get_assignment(&self) -> &'static str {
		match self.annotation {
			ParameterAnnotation::Parameter(_) => "",
			ParameterAnnotation::DynamicParameter(p) => p.assignment,
		}
	}
}

/// `com.beust.jcommander.ParameterDescription`.
pub struct ParameterDescription {
	object: Shared<dyn JCommanderObject>,
	field: &'static ParameterField,
	description: JStr,
	/// `defaultObject`: the field value when the description was created.
	default_object: JValue,
	assigned: bool,
}

impl ParameterDescription {
	/// `new ParameterDescription(object, annotation, parameterized, bundle, jc)` + `init`.
	fn new(object: Shared<dyn JCommanderObject>, field: &'static ParameterField) -> ParameterDescription {
		let description: JStr = match &field.annotation {
			ParameterAnnotation::Parameter(p) => {
				if let (FieldType::Enum(constants), true) = (field.field_type, p.description.is_empty()) {
					// "Options: " + EnumSet.allOf(type)
					let mut sb = JStrBuilder::new();
					sb.append_str("Options: ");
					append_list(&mut sb, constants().iter().map(|c| JStr::from(*c)));
					sb.build()
				} else {
					JStr::from(p.description)
				}
			}
			ParameterAnnotation::DynamicParameter(p) => JStr::from(p.description),
		};
		// try { defaultObject = parameterized.get(object); } catch (Exception e) {}
		let default_object = object.get_ref().jc_get(field.name);
		ParameterDescription { object, field, description, default_object, assigned: false }
	}

	/// `getDefault()`.
	pub fn get_default(&self) -> &JValue {
		&self.default_object
	}

	/// `getDescription()`.
	pub fn get_description(&self) -> &JStr {
		&self.description
	}

	/// `getObject()`.
	pub fn get_object(&self) -> &Shared<dyn JCommanderObject> {
		&self.object
	}

	/// `getNames()`: names joined with `", "`.
	pub fn get_names(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		for (i, name) in self.get_parameter().names().iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append_str(name);
		}
		sb.build()
	}

	/// `getParameter()`.
	pub fn get_parameter(&self) -> WrappedParameter {
		WrappedParameter { annotation: &self.field.annotation }
	}

	/// `getParameterized()`.
	pub fn get_parameterized(&self) -> Parameterized {
		Parameterized { field: self.field }
	}

	/// `getParameterAnnotation()`: `null` for a `@DynamicParameter`.
	pub fn get_parameter_annotation(&self) -> Option<&'static Parameter> {
		self.get_parameterized().get_parameter()
	}

	/// `isAssigned()`.
	pub fn is_assigned(&self) -> bool {
		self.assigned
	}

	/// `setAssigned(boolean)`.
	pub fn set_assigned(&mut self, b: bool) {
		self.assigned = b;
	}

	/// `isDynamicParameter()`.
	pub fn is_dynamic_parameter(&self) -> bool {
		self.get_parameterized().is_dynamic_parameter()
	}

	/// `isHelp()`.
	pub fn is_help(&self) -> bool {
		self.get_parameter().is_help()
	}

	/// `isMultiOption()`: `List`/`Set` field or dynamic parameter.
	fn is_multi_option(&self) -> bool {
		matches!(self.field.field_type, FieldType::List | FieldType::Set) || self.is_dynamic_parameter()
	}

	/// `fieldIsSetForTheFirstTime(isDefault)`.
	fn field_is_set_for_the_first_time(&self, is_default: bool) -> bool {
		!is_default && !self.assigned
	}
}

/// `JCommander.Options` (shared between a commander and its sub-commanders).
struct Options {
	accept_unknown_options: bool,
	/// `expandAtSign`, default `true`.
	expand_at_sign: bool,
	/// `allowParameterOverwriting`, default `false`.
	allow_parameter_overwriting: bool,
}

/// `JCommander.MainParameter`.
struct MainParameter {
	/// `description` (the field and object live in it).
	description: ParameterDescription,
	/// `multipleValue != null` (the main parameter is a `List`), with the values added so far.
	multiple_value: Option<Vec<JValue>>,
	/// `singleValue`.
	single_value: Option<JValue>,
	first_time_main_parameter: bool,
}

/// `com.beust.jcommander.JCommander`.
pub struct JCommander {
	objects: Vec<Shared<dyn JCommanderObject>>,
	/// `descriptions`: option name -> index into `fields`; `None` until `createDescriptions`.
	descriptions: Option<Vec<(&'static str, usize)>>,
	/// `fields`: one description per annotated field (declaration order; Java uses a `HashMap`,
	/// every caller in jadx is order-independent).
	fields: Vec<ParameterDescription>,
	main_parameter: Option<MainParameter>,
	/// `commands` (`LinkedHashMap<ProgramName, JCommander>`); aliases are not used by jadx, so
	/// `aliasMap` holds exactly the command names.
	commands: Vec<(JStr, JCommander)>,
	program_name: Option<JStr>,
	options: Rc<RefCell<Options>>,
	unknown_args: Vec<JStr>,
	parsed_command: Option<JStr>,
	help_was_specified: bool,
}

/// `com.beust.jcommander.JCommander.Builder`.
pub struct JCommanderBuilder {
	j_commander: JCommander,
}

impl JCommanderBuilder {
	/// `addObject(Object o)`.
	pub fn add_object(&mut self, o: Shared<dyn JCommanderObject>) -> &mut Self {
		self.j_commander.add_object(o);
		self
	}

	/// `acceptUnknownOptions(boolean b)`.
	pub fn accept_unknown_options(&mut self, b: bool) -> &mut Self {
		self.j_commander.set_accept_unknown_options(b);
		self
	}

	/// `addCommand(String name, Object command, String... aliases)` (no aliases).
	pub fn add_command(&mut self, name: &JStr, command: Shared<dyn JCommanderObject>) -> &mut Self {
		self.j_commander.add_command(name, command);
		self
	}

	/// `build()` (no `args(..)` given: nothing is parsed here).
	pub fn build(self) -> JCommander {
		self.j_commander
	}
}

impl JCommander {
	fn new_with_options(options: Rc<RefCell<Options>>) -> JCommander {
		JCommander {
			objects: Vec::new(),
			descriptions: None,
			fields: Vec::new(),
			main_parameter: None,
			commands: Vec::new(),
			program_name: None,
			options,
			unknown_args: Vec::new(),
			parsed_command: None,
			help_was_specified: false,
		}
	}

	/// `new JCommander()`.
	pub fn new() -> JCommander {
		JCommander::new_with_options(Rc::new(RefCell::new(Options {
			accept_unknown_options: false,
			expand_at_sign: true,
			allow_parameter_overwriting: false,
		})))
	}

	/// `JCommander.newBuilder()`.
	pub fn new_builder() -> JCommanderBuilder {
		JCommanderBuilder { j_commander: JCommander::new() }
	}

	/// `addObject(Object object)` (a single object; arrays/iterables are not used by jadx).
	pub fn add_object(&mut self, object: Shared<dyn JCommanderObject>) {
		self.objects.push(object);
	}

	/// `setAcceptUnknownOptions(boolean b)`.
	pub fn set_accept_unknown_options(&mut self, b: bool) {
		self.options.borrow_mut().accept_unknown_options = b;
	}

	/// `getObjects()`.
	pub fn get_objects(&self) -> &[Shared<dyn JCommanderObject>] {
		&self.objects
	}

	/// `addCommand(String name, Object object, String... aliases)` (no aliases).
	pub fn add_command(&mut self, name: &JStr, object: Shared<dyn JCommanderObject>) {
		let mut jc = JCommander::new_with_options(self.options.clone());
		jc.add_object(object);
		jc.create_descriptions();
		jc.program_name = Some(name.clone());
		self.commands.push((name.clone(), jc));
	}

	/// `getCommands()`: name -> sub-commander, in insertion order.
	pub fn get_commands(&self) -> &[(JStr, JCommander)] {
		&self.commands
	}

	/// `getCommands().get(name)`.
	pub fn get_command(&self, name: &JStr) -> Option<&JCommander> {
		self.commands.iter().find(|(n, _)| n == name).map(|(_, jc)| jc)
	}

	/// `getParsedCommand()`.
	pub fn get_parsed_command(&self) -> Option<JStr> {
		self.parsed_command.clone()
	}

	/// `getUnknownOptions()`.
	pub fn get_unknown_options(&self) -> Vec<JStr> {
		self.unknown_args.clone()
	}

	/// `getProgramName()`.
	pub fn get_program_name(&self) -> Option<JStr> {
		self.program_name.clone()
	}

	/// `getParameters()`.
	pub fn get_parameters(&self) -> Vec<&ParameterDescription> {
		self.fields.iter().collect()
	}

	/// `getMainParameterDescription()`.
	pub fn get_main_parameter_description(&mut self) -> Option<JStr> {
		if self.descriptions.is_none() {
			self.create_descriptions();
		}
		self.main_parameter.as_ref().and_then(|m| m.description.get_parameter_annotation()).map(|a| JStr::from(a.description))
	}

	/// `getUsageFormatter()` (the default formatter).
	pub fn get_usage_formatter(&self) -> DefaultUsageFormatter<'_> {
		DefaultUsageFormatter { commander: self }
	}

	/// `findCommandByAlias(String)`: exact (case-sensitive, not abbreviated) name lookup.
	pub fn find_command_by_alias(&self, command_or_alias: &JStr) -> Option<usize> {
		self.commands.iter().position(|(n, _)| n == command_or_alias)
	}

	/// `createDescriptions()`.
	pub fn create_descriptions(&mut self) {
		self.descriptions = Some(Vec::new());
		let objects = self.objects.clone();
		for object in objects {
			self.add_description(object);
		}
	}

	/// `addDescription(Object object)`.
	fn add_description(&mut self, object: Shared<dyn JCommanderObject>) {
		let parameterizeds: &'static [ParameterField] = object.get_ref().parameter_fields();
		for field in parameterizeds {
			match &field.annotation {
				ParameterAnnotation::Parameter(p) => {
					if p.names.is_empty() {
						if self.main_parameter.is_some() {
							let mut msg = JStrBuilder::new();
							msg.append_str("Only one @Parameter with no names attribute is allowed, found:");
							msg.append_str(self.main_parameter.as_ref().unwrap().description.field.name);
							msg.append_str(" and ");
							msg.append_str(field.name);
							throw_parameter_exception(msg.build());
						}
						let description = ParameterDescription::new(object.clone(), field);
						self.main_parameter = Some(MainParameter {
							description,
							multiple_value: None,
							single_value: None,
							first_time_main_parameter: true,
						});
					} else {
						let pd = ParameterDescription::new(object.clone(), field);
						let idx = self.fields.len();
						self.fields.push(pd);
						for name in p.names {
							self.put_description(name, idx);
						}
					}
				}
				ParameterAnnotation::DynamicParameter(dp) => {
					let pd = ParameterDescription::new(object.clone(), field);
					let idx = self.fields.len();
					self.fields.push(pd);
					for name in dp.names {
						self.put_description(name, idx);
					}
				}
			}
		}
	}

	fn put_description(&mut self, name: &'static str, idx: usize) {
		let descriptions = self.descriptions.as_mut().expect("descriptions");
		if descriptions.iter().any(|(n, _)| *n == name) {
			throw_parameter_exception(format!("Found the option {} multiple times", name));
		}
		descriptions.push((name, idx));
	}

	/// `parse(String... args)`: parse and validate.
	pub fn parse(&mut self, args: &[JStr]) {
		// JAVA: catch (ParameterException ex) { ex.setJCommander(this); throw ex; } -- the
		// commander back-reference is not kept.
		self.parse_validate(true, args);
	}

	/// `private void parse(boolean validate, String... args)`.
	fn parse_validate(&mut self, validate: bool, args: &[JStr]) {
		if self.descriptions.is_none() {
			self.create_descriptions();
		}
		// initializeDefaultValues(): no default provider is set by jadx.
		let expanded = self.expand_args(args);
		self.parse_values(expanded, validate);
		if validate {
			self.validate_options();
		}
	}

	/// `validateOptions()`: jadx declares no required parameters, no main-parameter arity and no
	/// parameters validators, so only the help short-cut remains.
	fn validate_options(&self) {
		// No validation if we found a help parameter
		if self.help_was_specified {
			#[allow(clippy::needless_return)]
			return;
		}
	}

	/// `expandArgs(String[] originalArgv)`.
	fn expand_args(&self, original_argv: &[JStr]) -> Vec<JStr> {
		let mut v_result1: Vec<JStr> = Vec::new();
		// Expand dynamic args
		for arg in original_argv {
			v_result1.extend(self.expand_dynamic_arg(arg));
		}
		// Expand separators: `getSeparatorFor` is " " for every jadx class (no
		// `@Parameters(separators)`), so no argument is split.
		v_result1
	}

	/// `expandDynamicArg(String arg)`.
	fn expand_dynamic_arg(&self, arg: &JStr) -> Vec<JStr> {
		for pd in self.description_values() {
			if pd.is_dynamic_parameter() {
				for name in pd.get_parameter().names() {
					let name_s = JStr::from(*name);
					if arg.starts_with(&name_s) && *arg != name_s && arg.contains(&JStr::from(pd.get_parameter().get_assignment()))
					{
						return vec![name_s.clone(), arg.substring_from(name_s.len_utf16() as i32)];
					}
				}
			}
		}
		vec![arg.clone()]
	}

	/// `descriptions.values()` (one entry per option name).
	fn description_values(&self) -> impl Iterator<Item = &ParameterDescription> {
		self.descriptions.iter().flatten().map(|(_, idx)| &self.fields[*idx])
	}

	/// `isOption(String)`.
	fn is_option(&self, passed_arg: &JStr) -> bool {
		self.options.borrow().accept_unknown_options || self.is_named_option(passed_arg)
	}

	/// `isNamedOption(String)`: exact match against option names, command names and aliases
	/// (case-sensitive, no abbreviations, `" "` separator).
	fn is_named_option(&self, passed_arg: &JStr) -> bool {
		if self.descriptions.iter().flatten().any(|(n, _)| *passed_arg == JStr::from(*n)) {
			return true;
		}
		self.commands.iter().any(|(n, _)| n == passed_arg)
	}

	/// `findParameterDescription(String arg)`.
	fn find_parameter_description(&self, arg: &JStr) -> Option<usize> {
		self.descriptions.iter().flatten().find(|(n, _)| *arg == JStr::from(*n)).map(|(_, idx)| *idx)
	}

	/// `readFile(String fileName)`.
	fn read_file(file_name: &JStr) -> Vec<JStr> {
		let mut result: Vec<JStr> = Vec::new();
		// Files.newBufferedReader(Paths.get(fileName), UTF-8): NIO open errors
		// (NoSuchFileException, AccessDeniedException), strict UTF-8 decoding.
		let path = std::path::PathBuf::from(file_name.to_string_lossy());
		match jadx_java::java::file::files::read_string(&path) {
			Ok(text) => {
				let text = text.to_string_lossy();
				// BufferedReader.readLine: \n, \r or \r\n terminators
				for line in text.split('\n').flat_map(|l| l.split('\r')) {
					let line = JStr::from(line);
					// Allow empty lines and # comments in these at files
					if !line.is_empty() && !line.trim().starts_with(&JStr::from("#")) {
						// line.split("\\s")
						for part in split_whitespace_java(&line) {
							result.push(part);
						}
					}
				}
			}
			Err(e) => {
				// "Could not read file " + fileName + ": " + e (IOException.toString())
				let mut msg = JStrBuilder::new();
				msg.append_str("Could not read file ");
				msg.append(file_name);
				msg.append_str(": ");
				msg.append_str(&e.to_string());
				throw_parameter_exception(msg.build());
			}
		}
		result
	}

	/// `trim(String)`: strip spaces and one pair of surrounding double quotes.
	fn trim(string: &JStr) -> JStr {
		let mut result = string.trim();
		let quote = JStr::from("\"");
		if result.starts_with(&quote) && result.ends_with(&quote) && result.len_utf16() > 1 {
			result = result.substring(1, result.len_utf16() as i32 - 1);
		}
		result
	}

	/// `parseValues(String[] args, boolean validate)`.
	fn parse_values(&mut self, mut args: Vec<JStr>, validate: bool) {
		// This boolean becomes true if we encounter a command, which indicates we need
		// to stop parsing (the parsing of the command will be done in a sub JCommander
		// object)
		let mut command_parsed = false;
		let mut i: usize = 0;
		let mut is_dash_dash = false; // once we encounter --, everything goes into the main parameter
		while i < args.len() && !command_parsed {
			let arg = args[i].clone();

			// Expand @
			if arg.starts_with(&JStr::from("@")) && self.options.borrow().expand_at_sign {
				let file_name = arg.substring_from(1);
				let file_args = Self::read_file(&file_name);
				args.splice(i..=i, file_args);
				continue;
			}

			let a = Self::trim(&arg);
			args[i] = a.clone();

			let jc = self.find_command_by_alias(&arg);
			let mut increment: usize = 1;
			if !is_dash_dash && a != JStr::from("--") && self.is_option(&a) && jc.is_none() {
				// Option
				let pd = self.find_parameter_description(&a);
				if let Some(pd) = pd {
					// JAVA: `password()` is never set by jadx.
					if self.fields[pd].get_parameter().variable_arity() {
						// Variable arity?
						increment = self.process_variable_arity(&args, i, pd, validate);
					} else {
						// Regular option
						let field_type = self.fields[pd].get_parameterized().get_type();

						// Boolean, set to true as soon as we see it, unless it specified
						// an arity of 1, in which case we need to read the next value
						if self.fields[pd].get_parameter().arity() == -1 && field_type.is_boolean() {
							self.handle_boolean_option(pd, field_type);
						} else {
							increment = self.process_fixed_arity(&args, i, pd, validate, field_type);
						}
						// If it's a help option, remember for later
						if self.fields[pd].is_help() {
							self.help_was_specified = true;
						}
					}
				} else if self.options.borrow().accept_unknown_options {
					self.unknown_args.push(arg.clone());
					i += 1;
					while i < args.len() && !self.is_option(&args[i]) {
						self.unknown_args.push(args[i].clone());
						i += 1;
					}
					increment = 0;
				} else {
					throw_parameter_exception(JStr::from("Unknown option: ").concat(&arg));
				}
			} else {
				// Main parameter
				if arg == JStr::from("--") && !is_dash_dash {
					is_dash_dash = true;
				} else if self.commands.is_empty() {
					// Regular (non-command) parsing
					self.init_main_parameter_value(&arg);
					let value = a.clone(); // If there's a non-quoted version, prefer that one
					// JAVA: validateWith validators are not used by jadx.
					let main = self.main_parameter.as_ref().expect("main parameter");
					let parameterized = main.description.get_parameterized();
					let annotation = main.description.get_parameter_annotation().expect("@Parameter");
					let mut converted_value = JValue::Str(value.clone());
					// Main parameter doesn't support Converter
					// https://github.com/cbeust/jcommander/issues/380
					if annotation.converter.is_some() {
						converted_value = self.convert_value(parameterized, parameterized.get_type(), None, &value);
					}
					// JAVA: a parameterized field type (`List<String>`) converts with its type
					// argument: every list/set field in jadx holds `String`s.
					if matches!(parameterized.get_type(), FieldType::List | FieldType::Set) {
						converted_value = self.convert_value(parameterized, FieldType::String, None, &value);
					}
					let main = self.main_parameter.as_mut().expect("main parameter");
					main.description.set_assigned(true);
					Self::main_parameter_add_value(main, converted_value);
				} else {
					// Command parsing
					if jc.is_none() && validate {
						throw(JavaThrowable::new(
							&MISSING_COMMAND_EXCEPTION,
							JStr::from("Expected a command, got ").concat(&arg),
						));
					} else if let Some(jc) = jc {
						self.parsed_command = self.commands[jc].1.program_name.clone();
						// Found a valid command, ask it to parse the remainder of the arguments.
						// Setting the boolean commandParsed to true will force the current
						// loop to end.
						let sub_args: Vec<JStr> = args[i + 1..].to_vec();
						self.commands[jc].1.parse_validate(validate, &sub_args);
						command_parsed = true;
					}
				}
			}
			i += increment;
		}
		// JAVA: "Mark the parameter descriptions held in fields as assigned": `descriptions` and
		// `fields` share the same description objects here. The required-field bookkeeping that
		// follows is not needed (no required parameters).
	}

	/// `MainParameter.addValue(Object convertedValue)`.
	fn main_parameter_add_value(main: &mut MainParameter, converted_value: JValue) {
		if let Some(multiple_value) = main.multiple_value.as_mut() {
			multiple_value.push(converted_value);
			let list = JValue::List(multiple_value.clone());
			main.description.object.get().jc_set(main.description.field.name, list);
		} else if let Some(single_value) = &main.single_value {
			let mut msg = JStrBuilder::new();
			msg.append_str("Only one main parameter allowed but found several: \"");
			append_jvalue(&mut msg, single_value);
			msg.append_str("\" and \"");
			append_jvalue(&mut msg, &converted_value);
			msg.append_str("\"");
			throw_parameter_exception(msg.build());
		} else {
			main.single_value = Some(converted_value.clone());
			main.description.object.get().jc_set(main.description.field.name, converted_value);
		}
	}

	/// `initMainParameterValue(String arg)`.
	fn init_main_parameter_value(&mut self, arg: &JStr) {
		let Some(main) = self.main_parameter.as_mut() else {
			let mut msg = JStrBuilder::new();
			msg.append_str("Was passed main parameter '");
			msg.append(arg);
			msg.append_str("' but no main parameter was defined in your arg class");
			throw_parameter_exception(msg.build());
		};
		let name = main.description.field.name;
		// If it's a List<String>, we might need to create that list and then add the value to it.
		if matches!(main.description.field.field_type, FieldType::List) {
			let object = main.description.object.get_ref().jc_get(name);
			let mut result: Vec<JValue> = match object {
				JValue::List(l) => l,
				_ => Vec::new(),
			};
			if main.first_time_main_parameter {
				result.clear();
				main.first_time_main_parameter = false;
			}
			main.description.object.get().jc_set(name, JValue::List(result.clone()));
			main.multiple_value = Some(result);
		}
	}

	/// `handleBooleanOption(ParameterDescription pd, Class<?> fieldType)`.
	fn handle_boolean_option(&mut self, pd: usize, field_type: FieldType) {
		// Flip the value this boolean was initialized with
		let value = {
			let d = &self.fields[pd];
			d.get_parameterized().get(&*d.object.get_ref())
		};
		match value {
			JValue::Bool(value) => {
				self.add_value_simple(pd, &JStr::from(if value { "false" } else { "true" }));
			}
			_ => {
				if !field_type.is_primitive() {
					self.add_value_simple(pd, &JStr::from("true"));
				}
			}
		}
	}

	/// `processVariableArity(String[] args, int index, ParameterDescription pd, boolean validate)`
	/// (the args objects never implement `IVariableArity`).
	fn process_variable_arity(&mut self, args: &[JStr], index: usize, pd: usize, validate: bool) -> usize {
		let arity = self.determine_arity(args, index);
		self.process_fixed_arity_n(args, index, pd, validate, FieldType::List, arity as i32)
	}

	/// `determineArity` with `DefaultVariableArity`: consume everything until a known parameter.
	fn determine_arity(&self, args: &[JStr], index: usize) -> usize {
		let options = &args[index + 1..];
		let mut i = 0;
		while i < options.len() && !self.is_named_option(&options[i]) {
			i += 1;
		}
		i
	}

	/// `processFixedArity(String[] args, int index, ParameterDescription pd, boolean validate,
	/// Class<?> fieldType)`.
	fn process_fixed_arity(&mut self, args: &[JStr], index: usize, pd: usize, validate: bool, field_type: FieldType) -> usize {
		// Regular parameter, use the arity to tell use how many values
		// we need to consume
		let arity = self.fields[pd].get_parameter().arity();
		let n = if arity != -1 { arity } else { 1 };
		self.process_fixed_arity_n(args, index, pd, validate, field_type, n)
	}

	/// `processFixedArity(String[] args, int originalIndex, ParameterDescription pd, boolean
	/// validate, Class<?> fieldType, int arity)`.
	fn process_fixed_arity_n(
		&mut self,
		args: &[JStr],
		original_index: usize,
		pd: usize,
		validate: bool,
		field_type: FieldType,
		arity: i32,
	) -> usize {
		let index = original_index;
		let arg = args[index].clone();
		// Special case for boolean parameters of arity 0
		if arity == 0 && field_type.is_boolean() {
			self.handle_boolean_option(pd, field_type);
		} else if arity == 0 {
			throw_parameter_exception(JStr::from("Expected a value after parameter ").concat(&arg));
		} else if index + 1 < args.len() {
			let offset = if args[index + 1] == JStr::from("--") { 1 } else { 0 };
			if index + (arity as usize) < args.len() {
				for j in 1..=(arity as usize) {
					let value = args[index + j + offset].clone();
					self.add_value(pd, Some(&arg), &value, false, validate, j as i32 - 1);
				}
				// JAVA: validateValueParameter(arg, finalValue): no value validators in jadx.
			} else {
				throw_parameter_exception(format!("Expected {} values after {}", arity, arg));
			}
		} else {
			throw_parameter_exception(JStr::from("Expected a value after parameter ").concat(&arg));
		}
		arity as usize + 1
	}

	/// `ParameterDescription.addValue(String value)`: `addValue(null, value, false, true, -1)`.
	fn add_value_simple(&mut self, pd: usize, value: &JStr) {
		self.add_value(pd, None, value, false, true, -1);
	}

	/// `ParameterDescription.addValue(String name, String value, boolean isDefault, boolean
	/// validate, int currentIndex)`.
	fn add_value(&mut self, pd: usize, name: Option<&JStr>, value: &JStr, is_default: bool, validate: bool, current_index: i32) {
		let _ = validate; // validateParameter / validateValueParameter: no validators in jadx
		let name: JStr = match name {
			Some(n) => n.clone(),
			None => JStr::from(self.fields[pd].get_parameter().names()[0]),
		};
		let allow_overwriting = self.options.borrow().allow_parameter_overwriting;
		{
			let d = &self.fields[pd];
			if current_index == 0 && d.assigned && !d.is_multi_option() && !allow_overwriting {
				let mut msg = JStrBuilder::new();
				msg.append_str("Can only specify option ");
				msg.append(&name);
				msg.append_str(" once.");
				throw_parameter_exception(msg.build());
			}
		}

		let parameterized = self.fields[pd].get_parameterized();
		let r#type = parameterized.get_type();
		let converted_value = self.convert_value(parameterized, r#type, Some(&name), value);
		let is_collection = r#type.is_collection();

		let d = &mut self.fields[pd];
		if is_collection {
			let current = parameterized.get(&*d.object.get_ref());
			let mut l: Vec<JValue> = match current {
				JValue::List(l) if !d.field_is_set_for_the_first_time(is_default) => l,
				// l == null || fieldIsSetForTheFirstTime(isDefault): newCollection(type)
				_ => Vec::new(),
			};
			match converted_value {
				JValue::List(items) => l.extend(items),
				other => l.push(other),
			}
			parameterized.set(&mut *d.object.get(), JValue::List(l));
		} else {
			// No @SubParameter in jadx: regular parameter
			Self::wrapped_parameter_add_value(d, converted_value);
		}
		if !is_default {
			d.assigned = true;
		}
	}

	/// `WrappedParameter.addValue(Parameterized parameterized, Object object, Object value)`.
	fn wrapped_parameter_add_value(d: &ParameterDescription, value: JValue) {
		let parameterized = d.get_parameterized();
		match &d.field.annotation {
			ParameterAnnotation::Parameter(_) => {
				parameterized.set(&mut *d.object.get(), value);
			}
			ParameterAnnotation::DynamicParameter(dp) => {
				let a = JStr::from(dp.assignment);
				// value.toString(): dynamic values are never converted (strings)
				let sv: JStr = match &value {
					JValue::Str(s) => s.clone(),
					other => {
						let mut sb = JStrBuilder::new();
						append_jvalue(&mut sb, other);
						sb.build()
					}
				};
				let a_ind = sv.index_of(&a);
				if a_ind == -1 {
					let mut msg = JStrBuilder::new();
					msg.append_str("Dynamic parameter expected a value of the form a");
					msg.append(&a);
					msg.append_str("b but got:");
					msg.append(&sv);
					throw_parameter_exception(msg.build());
				}
								// callPut(object, parameterized, key, value): Map.put on the field's map
				let key = sv.substring(0, a_ind);
				let val = sv.substring_from(a_ind + 1);
				let mut obj = d.object.get();
				let mut map: Vec<(JStr, JValue)> = match parameterized.get(&*obj) {
					JValue::Map(m) => m,
					_ => Vec::new(),
				};
				if let Some(entry) = map.iter_mut().find(|(k, _)| *k == key) {
					entry.1 = JValue::Str(val);
				} else {
					map.push((key, JValue::Str(val)));
				}
				parameterized.set(&mut *obj, JValue::Map(map));
			}
		}
	}

	/// `convertValue(Parameterized parameterized, Class type, String optionName, String value)`.
	pub fn convert_value(&self, parameterized: Parameterized, r#type: FieldType, option_name: Option<&JStr>, value: &JStr) -> JValue {
		// Do nothing if it's a @DynamicParameter
		let Some(annotation) = parameterized.get_parameter() else {
			return JValue::Str(value.clone());
		};

		let option_name: JStr = match option_name {
			Some(n) => n.clone(),
			None => JStr::from(if !annotation.names.is_empty() { annotation.names[0] } else { "[Main class]" }),
		};

		// type.isAssignableFrom(List.class) || type.isAssignableFrom(Set.class)
		let list_like = matches!(r#type, FieldType::List | FieldType::Set);
		if list_like {
			// If a list converter was specified, pass the value to it for direct conversion
			if let Some(list_converter) = annotation.list_converter {
				return list_converter(&option_name, value);
			}
			// No list converter: use the single value converter and pass each parsed value to it
			// individually (DefaultListConverter + CommaParameterSplitter). The element type of
			// every list/set field in jadx is `String`.
			let parts: Vec<JStr> = if value.is_empty() { Vec::new() } else { value.split(&JStr::from(",")) };
			return JValue::List(parts.iter().map(|p| self.convert_value(parameterized, FieldType::String, None, p)).collect());
		}

		if let Some(converter) = annotation.converter {
			return converter(&option_name, value);
		}
		// findConverterInstance: DefaultConverterFactory
		match r#type {
			FieldType::Int => return integer_converter(&option_name, value),
			FieldType::Boolean | FieldType::BooleanBoxed => return boolean_converter(&option_name, value),
			FieldType::Path => return path_converter(&option_name, value),
			FieldType::String => return JValue::Str(value.clone()),
			_ => {}
		}
		if let FieldType::Enum(constants) = r#type {
			return enum_converter(&option_name, constants, value);
		}
		// StringConverter
		JValue::Str(value.clone())
	}
}

impl Default for JCommander {
	fn default() -> Self {
		JCommander::new()
	}
}

/// `com.beust.jcommander.DefaultUsageFormatter` (only `getCommandDescription` is used by jadx).
pub struct DefaultUsageFormatter<'a> {
	commander: &'a JCommander,
}

impl DefaultUsageFormatter<'_> {
	/// `getCommandDescription(String commandName)`.
	pub fn get_command_description(&self, command_name: &JStr) -> Option<JStr> {
		let Some(jc) = self.commander.find_command_by_alias(command_name) else {
			throw_parameter_exception(JStr::from("Asking description for unknown command: ").concat(command_name));
		};
		let jc = &self.commander.commands[jc].1;
		let arg = &jc.get_objects()[0];
		let p = arg.get_ref().parameters_annotation();
		// No resource bundles in jadx.
		p.map(|p| JStr::from(p.command_description))
	}
}

/// `IntegerConverter.convert`.
pub fn integer_converter(option_name: &JStr, value: &JStr) -> JValue {
	match parse_java_int(value) {
		Some(v) => JValue::Int(v),
		None => throw_parameter_exception(get_error_string(option_name, value, "an integer")),
	}
}

/// `BooleanConverter.convert`.
pub fn boolean_converter(option_name: &JStr, value: &JStr) -> JValue {
	if JStr::from("false").equals_ignore_case(value) || JStr::from("true").equals_ignore_case(value) {
		JValue::Bool(JStr::from("true").equals_ignore_case(value))
	} else {
		throw_parameter_exception(get_error_string(option_name, value, "a boolean"))
	}
}

/// `PathConverter.convert`: `Paths.get(value)`; the only invalid path on Unix is one with a NUL.
pub fn path_converter(option_name: &JStr, value: &JStr) -> JValue {
	if value.as_utf16().contains(&0) {
		// escapeUnprintable(value)
		let mut bldr = JStrBuilder::new();
		for c in value.units().iter() {
			if c < b' ' as u16 {
				bldr.append_str(&format!("\\u{:04X}", c));
			} else {
				bldr.append_char(c);
			}
		}
		throw_parameter_exception(get_error_string(option_name, &bldr.build(), "a path"));
	}
	JValue::Str(value.clone())
}

/// `EnumConverter.convert` (enum `toString()` is `name()` for every enum it is used on in jadx).
pub fn enum_converter(option_name: &JStr, constants: fn() -> Vec<&'static str>, value: &JStr) -> JValue {
	let upper = value.to_upper_case();
	for constant in constants() {
		let c = JStr::from(constant);
		if c == *value || c == upper {
			return JValue::Enum(constant);
		}
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Invalid value for ");
	msg.append(option_name);
	msg.append_str(" parameter. Allowed values:");
	append_list(&mut msg, constants().iter().map(|c| JStr::from(*c)));
	throw_parameter_exception(msg.build())
}

/// `BaseConverter.getErrorString(value, to)`.
fn get_error_string(option_name: &JStr, value: &JStr, to: &str) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("\"");
	sb.append(option_name);
	sb.append_str("\": couldn't convert \"");
	sb.append(value);
	sb.append_str("\" to ");
	sb.append_str(to);
	sb.build()
}

/// `Integer.parseInt(String)` (radix 10): optional sign, `Character.digit(c, 10)` digits (any
/// Unicode `Nd` script), no whitespace, `int` range; `None` where Java throws NumberFormatException.
fn parse_java_int(s: &JStr) -> Option<i32> {
	let u = s.as_utf16();
	let len = u.len();
	if len == 0 {
		return None;
	}
	let first = u[0];
	let negative = first == b'-' as u16;
	let mut i = 0;
	if first == b'-' as u16 || first == b'+' as u16 {
		if len == 1 {
			return None;
		}
		i = 1;
	}
	let limit: i64 = if negative { i32::MIN as i64 } else { -(i32::MAX as i64) };
	let multmin = limit / 10;
	let mut result: i64 = 0;
	while i < len {
		let digit = Character::digit(u[i] as i32, 10);
		i += 1;
		if digit < 0 || result < multmin {
			return None;
		}
		result *= 10;
		if result < limit + digit as i64 {
			return None;
		}
		result -= digit as i64;
	}
	Some((if negative { result } else { -result }) as i32)
}

/// `line.split("\\s")`: split on single whitespace chars, trailing empty strings removed.
fn split_whitespace_java(line: &JStr) -> Vec<JStr> {
	let s = line.to_string_lossy();
	const WS: [char; 6] = [' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r'];
	// JAVA: String.split with no match returns the original string as the only element.
	if !s.contains(WS) {
		return vec![line.clone()];
	}
	let mut parts: Vec<JStr> = s.split(WS).map(JStr::from).collect();
	// JAVA: split(regex, 0) removes all trailing empty strings (possibly leaving an empty array).
	while parts.last().is_some_and(|p| p.is_empty()) {
		parts.pop();
	}
	parts
}

/// `AbstractCollection.toString()`: `[a, b]`.
fn append_list(sb: &mut JStrBuilder, items: impl Iterator<Item = JStr>) {
	sb.append_str("[");
	for (i, item) in items.enumerate() {
		if i > 0 {
			sb.append_str(", ");
		}
		sb.append(&item);
	}
	sb.append_str("]");
}

/// `String.valueOf(Object)` for the boxed view.
fn append_jvalue(sb: &mut JStrBuilder, v: &JValue) {
	match v {
		JValue::Null => {
			sb.append_str("null");
		}
		JValue::Bool(b) => {
			sb.append_str(if *b { "true" } else { "false" });
		}
		JValue::Int(i) => {
			sb.append_str(&i.to_string());
		}
		JValue::Long(l) => {
			sb.append_str(&l.to_string());
		}
		JValue::Str(s) | JValue::Number(s) => {
			sb.append(s);
		}
		JValue::Enum(e) => {
			sb.append_str(e);
		}
		JValue::List(items) => {
			sb.append_str("[");
			for (i, item) in items.iter().enumerate() {
				if i > 0 {
					sb.append_str(", ");
				}
				append_jvalue(sb, item);
			}
			sb.append_str("]");
		}
		JValue::Map(entries) => {
			sb.append_str("{");
			for (i, (k, val)) in entries.iter().enumerate() {
				if i > 0 {
					sb.append_str(", ");
				}
				sb.append(k);
				sb.append_str("=");
				append_jvalue(sb, val);
			}
			sb.append_str("}");
		}
		JValue::Object(_) => {
			sb.append_str("java.lang.Object");
		}
	}
}
