//! Gson 2.14 stand-in (PORTING.md v2.3 "External libraries" / "Gson"): `GsonBuilder`, `Gson`,
//! `FieldNamingPolicy`, `Strictness`, `FormattingStyle`, exclusion strategies, and exact ports of
//! `JsonWriter` (output is byte-identical to Gson: pretty/compact formatting, deferred names
//! dropped with a null value, `<>&='` HTML-safe escaping, U+2028/U+2029, lone surrogates passed
//! through) and of the strict `JsonReader` (`Strictness.STRICT` / `LEGACY_STRICT`).
//!
//! Classes are walked through `java::reflect::Reflect`; field names are translated by the
//! `FieldNamingPolicy` unless `@SerializedName` (`Annotation::SerializedName`) is present.
//!
//! Reading parses the whole document into a `JValue` tree with the ported reader (syntax errors,
//! messages, line/column/path are Gson's), then binds the tree with `Reflect::set_field`; each
//! field converts with [`assign`] / [`FromJValue`] following Gson's type adapters. Divergences
//! (CLI config only): a type-mismatch message has no ` at line .. path ..` suffix, and since Gson
//! streams, a document with both a type mismatch and a later syntax error reports the mismatch in
//! Java and the syntax error here. Lenient reading (`Strictness.LENIENT`, what `fromJson` uses when no
//! strictness is set) is not ported and is a `todo!` (see `check_lenient`); no in-scope caller reaches
//! it (every in-scope Gson sets `Strictness.STRICT` via `GsonUtils.defaultGsonBuilder()`).

use crate::java::exceptions::{
	throw, ThrowableClass, EOF_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION,
	NUMBER_FORMAT_EXCEPTION, RUNTIME_EXCEPTION,
};
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::lang::Character;
use crate::java::list::JList;
use crate::java::reflect::{JField, JValue, Reflect};
use crate::java::util::{EnumSet, HashMap, JavaEnum, LinkedHashMap};
use crate::java::{JResult, JavaThrowable};

// ---------------------------------------------------------------------------------------------
// Exceptions
// ---------------------------------------------------------------------------------------------

/// `com.google.gson.JsonParseException` (unchecked).
pub static JSON_PARSE_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.google.gson.JsonParseException", parent: Some(&RUNTIME_EXCEPTION) };
/// `com.google.gson.JsonSyntaxException`.
pub static JSON_SYNTAX_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.google.gson.JsonSyntaxException", parent: Some(&JSON_PARSE_EXCEPTION) };
/// `com.google.gson.JsonIOException`.
pub static JSON_IO_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.google.gson.JsonIOException", parent: Some(&JSON_PARSE_EXCEPTION) };
/// `com.google.gson.stream.MalformedJsonException` (checked, extends `IOException`).
pub static MALFORMED_JSON_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.google.gson.stream.MalformedJsonException", parent: Some(&IO_EXCEPTION) };

const MALFORMED_JSON_URL: &str = "https://github.com/google/gson/blob/main/Troubleshooting.md#malformed-json";

/// `new JsonSyntaxException(cause)`: message is `cause.toString()`.
fn syntax_exception_from(cause: JavaThrowable) -> JavaThrowable {
	JavaThrowable::new(&JSON_SYNTAX_EXCEPTION, cause.to_string()).with_cause(cause)
}

fn throw_syntax_from(class: &'static ThrowableClass, msg: String) -> ! {
	throw(syntax_exception_from(JavaThrowable::new(class, msg)))
}

// ---------------------------------------------------------------------------------------------
// Configuration enums
// ---------------------------------------------------------------------------------------------

/// `com.google.gson.Strictness`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strictness {
	LENIENT,
	LEGACY_STRICT,
	STRICT,
}

/// `com.google.gson.FormattingStyle`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormattingStyle {
	newline: &'static str,
	indent: &'static str,
	space_after_separators: bool,
}

impl FormattingStyle {
	/// `FormattingStyle.COMPACT`.
	pub const COMPACT: FormattingStyle = FormattingStyle { newline: "", indent: "", space_after_separators: false };
	/// `FormattingStyle.PRETTY`: `"\n"`, two spaces, space after separators.
	pub const PRETTY: FormattingStyle = FormattingStyle { newline: "\n", indent: "  ", space_after_separators: true };

	pub fn get_newline(&self) -> &'static str {
		self.newline
	}

	pub fn get_indent(&self) -> &'static str {
		self.indent
	}

	pub fn uses_space_after_separators(&self) -> bool {
		self.space_after_separators
	}
}

/// `com.google.gson.FieldNamingPolicy`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldNamingPolicy {
	IDENTITY,
	UPPER_CAMEL_CASE,
	UPPER_CAMEL_CASE_WITH_SPACES,
	UPPER_CASE_WITH_UNDERSCORES,
	LOWER_CASE_WITH_UNDERSCORES,
	LOWER_CASE_WITH_DASHES,
	LOWER_CASE_WITH_DOTS,
}

impl FieldNamingPolicy {
	/// `translateName(Field f)`: `f.getName()` is the Java field name.
	pub fn translate_name(self, name: &str) -> JStr {
		let name = JStr::from(name);
		match self {
			FieldNamingPolicy::IDENTITY => name,
			FieldNamingPolicy::UPPER_CAMEL_CASE => upper_case_first_letter(&name),
			FieldNamingPolicy::UPPER_CAMEL_CASE_WITH_SPACES => upper_case_first_letter(&separate_camel_case(&name, ' ' as u16)),
			FieldNamingPolicy::UPPER_CASE_WITH_UNDERSCORES => separate_camel_case(&name, '_' as u16).to_upper_case_root(),
			FieldNamingPolicy::LOWER_CASE_WITH_UNDERSCORES => separate_camel_case(&name, '_' as u16).to_lower_case_root(),
			FieldNamingPolicy::LOWER_CASE_WITH_DASHES => separate_camel_case(&name, '-' as u16).to_lower_case_root(),
			FieldNamingPolicy::LOWER_CASE_WITH_DOTS => separate_camel_case(&name, '.' as u16).to_lower_case_root(),
		}
	}
}

/// `Character.isUpperCase(char)`: general category Lu or the Other_Uppercase property (BMP part).
fn is_upper_case(c: u16) -> bool {
	Character::get_type(c as i32) == 1 || (0x2160..=0x216F).contains(&c) || (0x24B6..=0x24CF).contains(&c)
}

/// `FieldNamingPolicy.separateCamelCase`.
fn separate_camel_case(name: &JStr, separator: u16) -> JStr {
	let mut translation = JStrBuilder::new();
	for &character in name.as_utf16() {
		if is_upper_case(character) && translation.len_utf16() != 0 {
			translation.append_char(separator);
		}
		translation.append_char(character);
	}
	translation.build()
}

/// `FieldNamingPolicy.upperCaseFirstLetter`.
fn upper_case_first_letter(s: &JStr) -> JStr {
	let units = s.as_utf16();
	for (i, &c) in units.iter().enumerate() {
		if Character::is_letter(c as i32) {
			if is_upper_case(c) {
				return s.clone();
			}
			let uppercased = Character::to_upper_case(c);
			let mut b = JStrBuilder::new();
			b.append(&JStr::from_utf16(&units[..i]));
			b.append_char(uppercased);
			b.append(&JStr::from_utf16(&units[i + 1..]));
			return b.build();
		}
	}
	s.clone()
}

/// `ExclusionStrategy.shouldSkipField(FieldAttributes)` (`shouldSkipClass` is always `false` in
/// jadx). Example: `|f| f.has_annotation(&Annotation::Custom("JadxConfigExclude"))`.
pub type ExclusionStrategy = fn(&JField) -> bool;

// ---------------------------------------------------------------------------------------------
// GsonBuilder / Gson
// ---------------------------------------------------------------------------------------------

/// `com.google.gson.GsonBuilder`. Setters mutate and return `&mut Self`, like Java's `return this`.
#[derive(Clone, Debug)]
pub struct GsonBuilder {
	field_naming_policy: FieldNamingPolicy,
	exclusion_strategies: Vec<ExclusionStrategy>,
	formatting_style: FormattingStyle,
	escape_html_chars: bool,
	strictness: Option<Strictness>,
	serialize_nulls: bool,
}

impl Default for GsonBuilder {
	fn default() -> Self {
		GsonBuilder::new()
	}
}

impl GsonBuilder {
	pub fn new() -> GsonBuilder {
		GsonBuilder {
			field_naming_policy: FieldNamingPolicy::IDENTITY,
			exclusion_strategies: Vec::new(),
			formatting_style: FormattingStyle::COMPACT,
			escape_html_chars: true,
			strictness: None,
			serialize_nulls: false,
		}
	}

	pub fn set_pretty_printing(&mut self) -> &mut Self {
		self.set_formatting_style(FormattingStyle::PRETTY)
	}

	pub fn set_formatting_style(&mut self, style: FormattingStyle) -> &mut Self {
		self.formatting_style = style;
		self
	}

	pub fn disable_html_escaping(&mut self) -> &mut Self {
		self.escape_html_chars = false;
		self
	}

	pub fn set_field_naming_policy(&mut self, policy: FieldNamingPolicy) -> &mut Self {
		self.field_naming_policy = policy;
		self
	}

	/// `setExclusionStrategies(ExclusionStrategy...)` with the one strategy jadx passes: used for
	/// both serialization and deserialization.
	pub fn set_exclusion_strategies(&mut self, strategy: ExclusionStrategy) -> &mut Self {
		self.exclusion_strategies.push(strategy);
		self
	}

	pub fn set_strictness(&mut self, strictness: Strictness) -> &mut Self {
		self.strictness = Some(strictness);
		self
	}

	pub fn serialize_nulls(&mut self) -> &mut Self {
		self.serialize_nulls = true;
		self
	}

	/// No effect here (no `Unsafe` allocation: `Reflect` classes are built with `Default`).
	pub fn disable_jdk_unsafe(&mut self) -> &mut Self {
		self
	}

	/// No effect here: no `Reflect` class is a non-static inner class.
	pub fn disable_inner_class_serialization(&mut self) -> &mut Self {
		self
	}

	pub fn create(&self) -> Gson {
		Gson {
			field_naming_policy: self.field_naming_policy,
			exclusion_strategies: self.exclusion_strategies.clone(),
			formatting_style: self.formatting_style.clone(),
			html_safe: self.escape_html_chars,
			strictness: self.strictness,
			serialize_nulls: self.serialize_nulls,
		}
	}
}

/// `com.google.gson.Gson`.
#[derive(Clone, Debug)]
pub struct Gson {
	field_naming_policy: FieldNamingPolicy,
	exclusion_strategies: Vec<ExclusionStrategy>,
	formatting_style: FormattingStyle,
	html_safe: bool,
	strictness: Option<Strictness>,
	serialize_nulls: bool,
}

impl Default for Gson {
	/// `new Gson()`.
	fn default() -> Self {
		GsonBuilder::new().create()
	}
}

impl Gson {
	/// `toJson(Object src)` / `toJson(Object src, Type typeOfSrc)` for a reflectively walked object.
	pub fn to_json(&self, o: &dyn Reflect) -> JStr {
		self.to_json_value(&JValue::Object(o.get_fields()))
	}

	/// `toJson(Object)` for an already boxed value (`JValue::Null` → `"null"`).
	pub fn to_json_value(&self, v: &JValue) -> JStr {
		let mut writer = self.new_json_writer();
		self.to_json_writer(v, &mut writer);
		writer.into_jstr()
	}

	/// `newJsonWriter(Writer)`.
	pub fn new_json_writer(&self) -> JsonWriter {
		let mut w = JsonWriter::new();
		w.set_formatting_style(self.formatting_style.clone());
		w.set_html_safe(self.html_safe);
		w.set_strictness(self.strictness.unwrap_or(Strictness::LEGACY_STRICT));
		w.set_serialize_nulls(self.serialize_nulls);
		w
	}

	/// `toJson(Object, Type, JsonWriter)`.
	pub fn to_json_writer(&self, v: &JValue, writer: &mut JsonWriter) {
		let old_strictness = writer.get_strictness();
		if let Some(s) = self.strictness {
			writer.set_strictness(s);
		} else if writer.get_strictness() == Strictness::LEGACY_STRICT {
			writer.set_strictness(Strictness::LENIENT);
		}
		let old_html_safe = writer.is_html_safe();
		let old_serialize_nulls = writer.get_serialize_nulls();
		writer.set_html_safe(self.html_safe);
		writer.set_serialize_nulls(self.serialize_nulls);
		self.write_value(writer, v);
		writer.set_strictness(old_strictness);
		writer.set_html_safe(old_html_safe);
		writer.set_serialize_nulls(old_serialize_nulls);
	}

	/// `Excluder.excludeField` for the user strategies (static/transient fields are never listed
	/// by `Reflect`).
	fn exclude_field(&self, f: &JField) -> bool {
		self.exclusion_strategies.iter().any(|s| s(f))
	}

	/// `ReflectiveTypeAdapterFactory.getFieldNames`: `@SerializedName` or the naming policy.
	fn field_name(&self, f: &JField) -> JStr {
		match f.serialized_name() {
			Some(n) => JStr::from(n),
			None => self.field_naming_policy.translate_name(f.name),
		}
	}

	/// `getBoundFields`: serialized name → field, in field order; duplicate names throw.
	fn bound_fields<'a>(&self, fields: &'a [JField]) -> Vec<(JStr, &'a JField)> {
		let mut result: Vec<(JStr, &'a JField)> = Vec::with_capacity(fields.len());
		for f in fields {
			if self.exclude_field(f) {
				continue;
			}
			let name = self.field_name(f);
			if let Some((_, prev)) = result.iter().find(|(n, _)| *n == name) {
				crate::jthrow!(
					ILLEGAL_ARGUMENT_EXCEPTION,
					"Class declares multiple JSON fields named '{}'; conflict is caused by fields {} and {}",
					name,
					prev.name,
					f.name
				);
			}
			result.push((name, f));
		}
		result
	}

	fn write_value(&self, w: &mut JsonWriter, v: &JValue) {
		match v {
			JValue::Null => w.null_value(),
			JValue::Bool(b) => w.value_bool(*b),
			JValue::Int(i) => w.value_long(*i as i64),
			JValue::Long(l) => w.value_long(*l),
			JValue::Str(s) => w.value_str(s),
			JValue::Enum(n) => w.value_str(&JStr::from(*n)),
			JValue::Number(lit) => w.value_number_literal(lit),
			JValue::List(items) => {
				w.begin_array();
				for e in items {
					self.write_value(w, e);
				}
				w.end_array();
			}
			JValue::Map(entries) => {
				w.begin_object();
				for (k, e) in entries {
					w.name(k.clone());
					self.write_value(w, e);
				}
				w.end_object();
			}
			JValue::Object(fields) => {
				w.begin_object();
				for (name, f) in self.bound_fields(fields) {
					w.name(name);
					self.write_value(w, &f.value);
				}
				w.end_object();
			}
		}
	}

	/// `newJsonReader(Reader)`.
	pub fn new_json_reader(&self, json: JStr) -> JsonReader {
		let mut r = JsonReader::new(json);
		r.set_strictness(self.strictness.unwrap_or(Strictness::LEGACY_STRICT));
		r
	}

	/// `fromJson(String json, Class<T> classOfT)`. `None` is Java's `null` (empty document or a
	/// top-level JSON `null`).
	pub fn from_json<T: Reflect + Default>(&self, json: &JStr) -> Option<T> {
		let mut reader = self.new_json_reader(json.clone());
		let object = self.from_json_reader::<T>(&mut reader);
		if object.is_some() {
			assert_full_consumption(&mut reader);
		}
		object
	}

	/// `fromJson(JsonReader reader, Class<T> classOfT)`.
	pub fn from_json_reader<T: Reflect + Default>(&self, reader: &mut JsonReader) -> Option<T> {
		let value = self.read_tree(reader)?;
		self.bind_object::<T>(value)
	}

	/// The reader part of `fromJson(JsonReader, ..)`: strictness switch, empty-document check and
	/// exception wrapping. `None` = empty document.
	fn read_tree(&self, reader: &mut JsonReader) -> Option<JValue> {
		let old_strictness = reader.get_strictness();
		if let Some(s) = self.strictness {
			reader.set_strictness(s);
		} else if reader.get_strictness() == Strictness::LEGACY_STRICT {
			reader.set_strictness(Strictness::LENIENT);
		}
		let mut is_empty = true;
		let r = (|| {
			reader.peek()?;
			is_empty = false;
			reader.read_jvalue()
		})();
		reader.set_strictness(old_strictness);
		match r {
			Ok(v) => Some(v),
			Err(e) if e.is_instance_of(&EOF_EXCEPTION) && is_empty => None,
			Err(e) => throw(syntax_exception_from(e)),
		}
	}

	/// `ReflectiveTypeAdapterFactory.Adapter.read` on an already parsed value; `None` for a JSON
	/// `null`. Use for a nested reflective field inside a `set_field` implementation.
	pub fn bind_object<T: Reflect + Default>(&self, value: JValue) -> Option<T> {
		let entries = match value {
			JValue::Null => return None,
			JValue::Map(entries) => entries,
			other => throw_syntax_from(
				&ILLEGAL_STATE_EXCEPTION,
				format!("Expected BEGIN_OBJECT but was {}", token_name(&other)),
			),
		};
		let mut instance = T::default();
		let fields = instance.get_fields();
		// Deserialization names: `@SerializedName` value or the translated name.
		let bound: Vec<(JStr, &'static str)> =
			self.bound_fields(&fields).into_iter().map(|(n, f)| (n, f.name)).collect();
		// Nested reflective fields bind with this same `Gson` (Java: the field's adapter comes from
		// `gson.getAdapter(fieldType)`), so `set_field` → `assign` → the `Reflect` blanket
		// `FromJValue` reads the active instance.
		let _active = ActiveGson::enter(self.clone());
		for (name, v) in entries {
			match bound.iter().find(|(n, _)| *n == name) {
				Some((_, java_name)) => instance.set_field(java_name, v),
				None => {} // in.skipValue()
			}
		}
		Some(instance)
	}
}

thread_local! {
	/// The `Gson` instances currently binding objects on this thread (innermost last).
	static ACTIVE_GSON: std::cell::RefCell<Vec<Gson>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Scope guard: pushes the binding `Gson`, pops it on drop (also when a Java exception unwinds).
struct ActiveGson;

impl ActiveGson {
	fn enter(gson: Gson) -> ActiveGson {
		ACTIVE_GSON.with(|s| s.borrow_mut().push(gson));
		ActiveGson
	}

	/// The innermost binding `Gson`, or `new Gson()` when called outside any `bind_object`.
	fn current() -> Gson {
		ACTIVE_GSON.with(|s| s.borrow().last().cloned()).unwrap_or_default()
	}
}

impl Drop for ActiveGson {
	fn drop(&mut self) {
		ACTIVE_GSON.with(|s| {
			s.borrow_mut().pop();
		});
	}
}

/// `Gson.assertFullConsumption`.
fn assert_full_consumption(reader: &mut JsonReader) {
	match reader.peek() {
		Ok(JsonToken::END_DOCUMENT) => {}
		Ok(_) => throw(JavaThrowable::new(&JSON_SYNTAX_EXCEPTION, "JSON document was not fully consumed.")),
		Err(e) if e.is_instance_of(&MALFORMED_JSON_EXCEPTION) => throw(syntax_exception_from(e)),
		Err(e) => throw(JavaThrowable::new(&JSON_IO_EXCEPTION, e.to_string()).with_cause(e)),
	}
}

// ---------------------------------------------------------------------------------------------
// Reading values into fields (Gson's TypeAdapters)
// ---------------------------------------------------------------------------------------------

/// `JsonToken` name of the token a parsed value started with (for "Expected X but was Y").
fn token_name(v: &JValue) -> &'static str {
	match v {
		JValue::Null => "NULL",
		JValue::Bool(_) => "BOOLEAN",
		JValue::Int(_) | JValue::Long(_) | JValue::Number(_) => "NUMBER",
		JValue::Str(_) | JValue::Enum(_) => "STRING",
		JValue::List(_) => "BEGIN_ARRAY",
		JValue::Map(_) | JValue::Object(_) => "BEGIN_OBJECT",
	}
}

fn unexpected(expected: &str, v: &JValue) -> ! {
	throw_syntax_from(&ILLEGAL_STATE_EXCEPTION, format!("Expected {} but was {}", expected, token_name(v)))
}

/// A field type Gson can read. `from_jvalue_nullable` is the type adapter's `read` (`None` =
/// Java `null`); `assign` is the field store of `ReflectiveTypeAdapterFactory`.
pub trait FromJValue: Sized {
	fn from_jvalue_nullable(v: JValue) -> Option<Self>;

	/// Read into a non-null Rust slot: a JSON `null` (which Java would store) panics as an NPE.
	fn from_jvalue(v: JValue) -> Self {
		Self::from_jvalue_nullable(v).expect("NPE: JSON null read into a non-null field")
	}

	/// `if (fieldValue != null || !isPrimitive) field.set(target, fieldValue)`. Primitive types
	/// override this to ignore `null`.
	fn assign(slot: &mut Self, v: JValue) {
		*slot = Self::from_jvalue(v);
	}
}

/// Store a JSON value into a field: `"threadsCount" => assign(&mut self.threads_count, v)`.
pub fn assign<T: FromJValue>(slot: &mut T, v: JValue) {
	T::assign(slot, v)
}

impl FromJValue for JValue {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		match v {
			JValue::Null => None,
			v => Some(v),
		}
	}
}

impl<T: FromJValue> FromJValue for Option<T> {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		Some(T::from_jvalue_nullable(v))
	}

	fn assign(slot: &mut Self, v: JValue) {
		*slot = T::from_jvalue_nullable(v);
	}
}

/// A nested reflective field (`ReflectiveTypeAdapterFactory.Adapter.read` obtained through
/// `gson.getAdapter(fieldType)`): binds with the `Gson` currently binding the enclosing object, so
/// its naming policy, `@SerializedName` handling and exclusion strategies apply. E.g.
/// `gson::assign(&mut self.split_apks, v)` for `Option<Vec<Option<SplitApk>>>`.
impl<T: Reflect + Default> FromJValue for T {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		ActiveGson::current().bind_object::<T>(v)
	}
}

/// `JsonReader.nextString()` on a scalar.
fn next_string(v: JValue, expected: &str) -> JStr {
	match v {
		JValue::Str(s) | JValue::Number(s) => s,
		JValue::Enum(n) => JStr::from(n),
		JValue::Int(i) => JStr::from(i.to_string()),
		JValue::Long(l) => JStr::from(l.to_string()),
		other => unexpected(expected, &other),
	}
}

/// `TypeAdapters.STRING.read`.
impl FromJValue for JStr {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		match v {
			JValue::Null => None,
			JValue::Bool(b) => Some(JStr::from(if b { "true" } else { "false" })),
			v => Some(next_string(v, "a string")),
		}
	}
}

/// `EnumTypeAdapter.read` up to the lookup (used by `java_enum_jvalue!`).
pub fn read_enum_name(v: JValue) -> Option<JStr> {
	match v {
		JValue::Null => None,
		v => Some(next_string(v, "a string")),
	}
}

/// `Integer.parseInt` / `Long.parseLong` (radix 10) without throwing.
fn parse_java_integer(s: &JStr, min: i64, max: i64) -> Option<i64> {
	let u = s.as_utf16();
	let (neg, digits) = match u.first() {
		Some(&c) if c == '-' as u16 => (true, &u[1..]),
		Some(&c) if c == '+' as u16 => (false, &u[1..]),
		_ => (false, u),
	};
	if digits.is_empty() {
		return None;
	}
	let mut acc: i128 = 0;
	for &c in digits {
		let d = Character::digit(c as i32, 10);
		if d < 0 {
			return None;
		}
		acc = acc * 10 + d as i128;
		if acc > (max as i128) + 1 {
			return None;
		}
	}
	let v = if neg { -acc } else { acc };
	if v < min as i128 || v > max as i128 {
		return None;
	}
	Some(v as i64)
}

/// `Double.parseDouble` (decimal forms; whitespace trimmed, `NaN`/`Infinity`, `f`/`d` suffix).
fn parse_java_double(s: &JStr) -> Result<f64, JavaThrowable> {
	let err = || JavaThrowable::new(&NUMBER_FORMAT_EXCEPTION, format!("For input string: \"{}\"", s));
	let t = s.trim().to_string_lossy();
	let (sign, body) = match t.as_bytes().first() {
		Some(b'-') => (-1.0, &t[1..]),
		Some(b'+') => (1.0, &t[1..]),
		_ => (1.0, &t[..]),
	};
	match body {
		"NaN" => return Ok(f64::NAN),
		"Infinity" => return Ok(sign * f64::INFINITY),
		_ => {}
	}
	let body = body.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(body);
	let ok_chars = body.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
	if !ok_chars || !body.bytes().any(|b| b.is_ascii_digit()) {
		return Err(err());
	}
	body.parse::<f64>().map(|d| sign * d).map_err(|_| err())
}

/// `JsonReader.nextInt` / `nextLong` on a number or string token.
fn next_integral(v: JValue, what: &str, min: i64, max: i64) -> i64 {
	let s = match v {
		JValue::Int(i) => return i as i64,
		JValue::Long(l) if l >= min && l <= max => return l,
		JValue::Long(l) => JStr::from(l.to_string()),
		JValue::Str(s) | JValue::Number(s) => s,
		other => unexpected(what, &other),
	};
	if let Some(r) = parse_java_integer(&s, min, max) {
		return r;
	}
	let as_double = match parse_java_double(&s) {
		Ok(d) => d,
		Err(e) => throw(syntax_exception_from(e)),
	};
	let result = if max == i32::MAX as i64 { as_double as i32 as i64 } else { as_double as i64 };
	if result as f64 != as_double {
		throw_syntax_from(&NUMBER_FORMAT_EXCEPTION, format!("Expected {} but was {}", what, s));
	}
	result
}

/// `TypeAdapters.INTEGER.read`; `int` fields ignore a JSON `null`.
impl FromJValue for i32 {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		match v {
			JValue::Null => None,
			v => Some(next_integral(v, "an int", i32::MIN as i64, i32::MAX as i64) as i32),
		}
	}

	fn assign(slot: &mut Self, v: JValue) {
		if let Some(x) = Self::from_jvalue_nullable(v) {
			*slot = x;
		}
	}
}

/// `TypeAdapters.LONG.read`; `long` fields ignore a JSON `null`.
impl FromJValue for i64 {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		match v {
			JValue::Null => None,
			v => Some(next_integral(v, "a long", i64::MIN, i64::MAX)),
		}
	}

	fn assign(slot: &mut Self, v: JValue) {
		if let Some(x) = Self::from_jvalue_nullable(v) {
			*slot = x;
		}
	}
}

/// `TypeAdapters.BOOLEAN.read` (a string reads as `Boolean.parseBoolean`); `boolean` fields
/// ignore a JSON `null`.
impl FromJValue for bool {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		match v {
			JValue::Null => None,
			JValue::Bool(b) => Some(b),
			JValue::Str(s) => Some(s.equals_ignore_case(&JStr::from("true"))),
			other => unexpected("a boolean", &other),
		}
	}

	fn assign(slot: &mut Self, v: JValue) {
		if let Some(x) = Self::from_jvalue_nullable(v) {
			*slot = x;
		}
	}
}

/// `CollectionTypeAdapterFactory.Adapter.read`.
fn read_list<T: FromJValue>(v: JValue) -> Option<Vec<T>> {
	match v {
		JValue::Null => None,
		JValue::List(items) => Some(items.into_iter().map(T::from_jvalue).collect()),
		other => unexpected("BEGIN_ARRAY", &other),
	}
}

impl<T: FromJValue> FromJValue for Vec<T> {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		read_list(v)
	}
}

impl<T: FromJValue> FromJValue for JList<T> {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		read_list(v).map(JList::from)
	}
}

impl<E: JavaEnum + FromJValue> FromJValue for EnumSet<E> {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		let items: Vec<E> = read_list(v)?;
		let mut set = EnumSet::none_of();
		for e in items {
			set.add(e);
		}
		Some(set)
	}
}

/// `MapTypeAdapterFactory.Adapter.read`: object form, or the array-of-pairs form; a repeated key
/// throws `duplicate key`.
fn read_map<T: FromJValue>(v: JValue, mut put: impl FnMut(JStr, T) -> bool) -> Option<()> {
	let entries: Vec<(JStr, JValue)> = match v {
		JValue::Null => return None,
		JValue::Map(entries) => entries,
		JValue::List(pairs) => pairs
			.into_iter()
			.map(|p| match p {
				JValue::List(kv) if kv.len() == 2 => {
					let mut it = kv.into_iter();
					let k = it.next().unwrap();
					let v = it.next().unwrap();
					(JStr::from_jvalue(k), v)
				}
				JValue::List(_) => throw_syntax_from(&ILLEGAL_STATE_EXCEPTION, "Expected END_ARRAY".to_string()),
				other => unexpected("BEGIN_ARRAY", &other),
			})
			.collect(),
		other => unexpected("BEGIN_OBJECT", &other),
	};
	for (k, v) in entries {
		let value = T::from_jvalue(v);
		if put(k.clone(), value) {
			throw(JavaThrowable::new(&JSON_SYNTAX_EXCEPTION, format!("duplicate key: {}", k)));
		}
	}
	Some(())
}

impl<T: FromJValue> FromJValue for HashMap<JStr, T> {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		let mut m = HashMap::new();
		read_map(v, |k, x: T| m.insert(k, x).is_some())?;
		Some(m)
	}
}

impl<T: FromJValue> FromJValue for LinkedHashMap<JStr, T> {
	fn from_jvalue_nullable(v: JValue) -> Option<Self> {
		let mut m = LinkedHashMap::default();
		read_map(v, |k, x: T| m.insert(k, x).is_some())?;
		Some(m)
	}
}

// ---------------------------------------------------------------------------------------------
// JsonWriter (port of com.google.gson.stream.JsonWriter)
// ---------------------------------------------------------------------------------------------

/// `com.google.gson.stream.JsonScope`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum JsonScope {
	EMPTY_ARRAY,
	NONEMPTY_ARRAY,
	EMPTY_OBJECT,
	DANGLING_NAME,
	NONEMPTY_OBJECT,
	EMPTY_DOCUMENT,
	NONEMPTY_DOCUMENT,
	CLOSED,
}

/// `JsonWriter.REPLACEMENT_CHARS` / `HTML_SAFE_REPLACEMENT_CHARS` for `c < 128`.
fn replacement(c: u16, html_safe: bool) -> Option<String> {
	match c {
		0x22 => Some("\\\"".to_string()),
		0x5C => Some("\\\\".to_string()),
		0x09 => Some("\\t".to_string()),
		0x08 => Some("\\b".to_string()),
		0x0A => Some("\\n".to_string()),
		0x0D => Some("\\r".to_string()),
		0x0C => Some("\\f".to_string()),
		0..=0x1F => Some(format!("\\u{:04x}", c)),
		0x3C | 0x3E | 0x26 | 0x3D | 0x27 if html_safe => Some(format!("\\u{:04x}", c)),
		_ => None,
	}
}

/// `com.google.gson.stream.JsonWriter` writing into a UTF-16 buffer (Java `StringWriter`).
pub struct JsonWriter {
	out: Vec<u16>,
	stack: Vec<JsonScope>,
	formatting_style: FormattingStyle,
	formatted_colon: &'static str,
	formatted_comma: &'static str,
	uses_empty_newline_and_indent: bool,
	strictness: Strictness,
	html_safe: bool,
	deferred_name: Option<JStr>,
	serialize_nulls: bool,
}

impl Default for JsonWriter {
	fn default() -> Self {
		JsonWriter::new()
	}
}

impl JsonWriter {
	pub fn new() -> JsonWriter {
		let mut w = JsonWriter {
			out: Vec::new(),
			stack: vec![JsonScope::EMPTY_DOCUMENT],
			formatting_style: FormattingStyle::COMPACT,
			formatted_colon: ":",
			formatted_comma: ",",
			uses_empty_newline_and_indent: true,
			strictness: Strictness::LEGACY_STRICT,
			html_safe: false,
			deferred_name: None,
			serialize_nulls: true,
		};
		w.set_formatting_style(FormattingStyle::COMPACT);
		w
	}

	/// The written text (`StringWriter.toString()`).
	pub fn into_jstr(self) -> JStr {
		JStr::from_utf16(&self.out)
	}

	pub fn set_indent(&mut self, indent: &'static str) {
		if indent.is_empty() {
			self.set_formatting_style(FormattingStyle::COMPACT);
		} else {
			self.set_formatting_style(FormattingStyle { newline: "\n", indent, space_after_separators: true });
		}
	}

	pub fn set_formatting_style(&mut self, formatting_style: FormattingStyle) {
		self.formatted_comma = ",";
		if formatting_style.uses_space_after_separators() {
			self.formatted_colon = ": ";
			// Only add space if no newline is written
			if formatting_style.get_newline().is_empty() {
				self.formatted_comma = ", ";
			}
		} else {
			self.formatted_colon = ":";
		}
		self.uses_empty_newline_and_indent =
			formatting_style.get_newline().is_empty() && formatting_style.get_indent().is_empty();
		self.formatting_style = formatting_style;
	}

	pub fn get_formatting_style(&self) -> &FormattingStyle {
		&self.formatting_style
	}

	pub fn set_strictness(&mut self, strictness: Strictness) {
		self.strictness = strictness;
	}

	pub fn get_strictness(&self) -> Strictness {
		self.strictness
	}

	pub fn set_html_safe(&mut self, html_safe: bool) {
		self.html_safe = html_safe;
	}

	pub fn is_html_safe(&self) -> bool {
		self.html_safe
	}

	pub fn set_serialize_nulls(&mut self, serialize_nulls: bool) {
		self.serialize_nulls = serialize_nulls;
	}

	pub fn get_serialize_nulls(&self) -> bool {
		self.serialize_nulls
	}

	fn write_str(&mut self, s: &str) {
		self.out.extend(s.encode_utf16());
	}

	pub fn begin_array(&mut self) {
		self.write_deferred_name();
		self.open(JsonScope::EMPTY_ARRAY, '[');
	}

	pub fn end_array(&mut self) {
		self.close(JsonScope::EMPTY_ARRAY, JsonScope::NONEMPTY_ARRAY, ']');
	}

	pub fn begin_object(&mut self) {
		self.write_deferred_name();
		self.open(JsonScope::EMPTY_OBJECT, '{');
	}

	pub fn end_object(&mut self) {
		self.close(JsonScope::EMPTY_OBJECT, JsonScope::NONEMPTY_OBJECT, '}');
	}

	fn open(&mut self, empty: JsonScope, open_bracket: char) {
		self.before_value();
		self.stack.push(empty);
		self.out.push(open_bracket as u16);
	}

	fn close(&mut self, empty: JsonScope, nonempty: JsonScope, close_bracket: char) {
		let context = self.peek();
		if context != nonempty && context != empty {
			crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "Nesting problem.");
		}
		if let Some(d) = &self.deferred_name {
			crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "Dangling name: {}", d);
		}
		self.stack.pop();
		if context == nonempty {
			self.newline();
		}
		self.out.push(close_bracket as u16);
	}

	fn peek(&self) -> JsonScope {
		match self.stack.last() {
			Some(s) => *s,
			None => crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "JsonWriter is closed."),
		}
	}

	fn replace_top(&mut self, top_of_stack: JsonScope) {
		*self.stack.last_mut().expect("JsonWriter is closed.") = top_of_stack;
	}

	pub fn name(&mut self, name: JStr) {
		if self.deferred_name.is_some() {
			crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "Already wrote a name, expecting a value.");
		}
		let context = self.peek();
		if context != JsonScope::EMPTY_OBJECT && context != JsonScope::NONEMPTY_OBJECT {
			crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "Please begin an object before writing a name.");
		}
		self.deferred_name = Some(name);
	}

	fn write_deferred_name(&mut self) {
		if let Some(name) = self.deferred_name.take() {
			self.before_name();
			self.string(&name);
		}
	}

	pub fn value_str(&mut self, value: &JStr) {
		self.write_deferred_name();
		self.before_value();
		self.string(value);
	}

	/// `value(String)` with a possibly-null argument.
	pub fn value_str_nullable(&mut self, value: Option<&JStr>) {
		match value {
			Some(v) => self.value_str(v),
			None => self.null_value(),
		}
	}

	pub fn null_value(&mut self) {
		if self.deferred_name.is_some() {
			if self.serialize_nulls {
				self.write_deferred_name();
			} else {
				self.deferred_name = None;
				return; // skip the name and the value
			}
		}
		self.before_value();
		self.write_str("null");
	}

	pub fn value_bool(&mut self, value: bool) {
		self.write_deferred_name();
		self.before_value();
		self.write_str(if value { "true" } else { "false" });
	}

	pub fn value_long(&mut self, value: i64) {
		self.write_deferred_name();
		self.before_value();
		self.write_str(&value.to_string());
	}

	/// `value(Number)` for a number whose `toString()` is `literal` (e.g. `LazilyParsedNumber`).
	pub fn value_number_literal(&mut self, literal: &JStr) {
		self.write_deferred_name();
		if *literal == "-Infinity" || *literal == "Infinity" || *literal == "NaN" {
			if self.strictness != Strictness::LENIENT {
				crate::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Numeric values must be finite, but was {}", literal);
			}
		}
		self.before_value();
		self.out.extend_from_slice(literal.as_utf16());
	}

	fn string(&mut self, value: &JStr) {
		self.out.push('"' as u16);
		let units = value.as_utf16();
		let mut last = 0;
		for (i, &c) in units.iter().enumerate() {
			let replacement = if c < 128 {
				match replacement(c, self.html_safe) {
					Some(r) => r,
					None => continue,
				}
			} else if c == 0x2028 {
				"\\u2028".to_string()
			} else if c == 0x2029 {
				"\\u2029".to_string()
			} else {
				continue;
			};
			if last < i {
				self.out.extend_from_slice(&units[last..i]);
			}
			self.write_str(&replacement);
			last = i + 1;
		}
		if last < units.len() {
			self.out.extend_from_slice(&units[last..]);
		}
		self.out.push('"' as u16);
	}

	fn newline(&mut self) {
		if self.uses_empty_newline_and_indent {
			return;
		}
		let newline = self.formatting_style.get_newline();
		let indent = self.formatting_style.get_indent();
		self.write_str(newline);
		for _ in 1..self.stack.len() {
			self.write_str(indent);
		}
	}

	fn before_name(&mut self) {
		let context = self.peek();
		if context == JsonScope::NONEMPTY_OBJECT {
			// first in object
			let comma = self.formatted_comma;
			self.write_str(comma);
		} else if context != JsonScope::EMPTY_OBJECT {
			// not in an object!
			crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "Nesting problem.");
		}
		self.newline();
		self.replace_top(JsonScope::DANGLING_NAME);
	}

	fn before_value(&mut self) {
		match self.peek() {
			JsonScope::NONEMPTY_DOCUMENT | JsonScope::EMPTY_DOCUMENT => {
				if self.peek() == JsonScope::NONEMPTY_DOCUMENT && self.strictness != Strictness::LENIENT {
					crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "JSON must have only one top-level value.");
				}
				self.replace_top(JsonScope::NONEMPTY_DOCUMENT);
			}
			JsonScope::EMPTY_ARRAY => {
				// first in array
				self.replace_top(JsonScope::NONEMPTY_ARRAY);
				self.newline();
			}
			JsonScope::NONEMPTY_ARRAY => {
				// another in array
				let comma = self.formatted_comma;
				self.write_str(comma);
				self.newline();
			}
			JsonScope::DANGLING_NAME => {
				// value for name
				let colon = self.formatted_colon;
				self.write_str(colon);
				self.replace_top(JsonScope::NONEMPTY_OBJECT);
			}
			_ => crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "Nesting problem."),
		}
	}
}

// ---------------------------------------------------------------------------------------------
// JsonReader (port of com.google.gson.stream.JsonReader, strict modes)
// ---------------------------------------------------------------------------------------------

/// `com.google.gson.stream.JsonToken`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JsonToken {
	BEGIN_ARRAY,
	END_ARRAY,
	BEGIN_OBJECT,
	END_OBJECT,
	NAME,
	STRING,
	NUMBER,
	BOOLEAN,
	NULL,
	END_DOCUMENT,
}

impl JsonToken {
	pub fn name(self) -> &'static str {
		match self {
			JsonToken::BEGIN_ARRAY => "BEGIN_ARRAY",
			JsonToken::END_ARRAY => "END_ARRAY",
			JsonToken::BEGIN_OBJECT => "BEGIN_OBJECT",
			JsonToken::END_OBJECT => "END_OBJECT",
			JsonToken::NAME => "NAME",
			JsonToken::STRING => "STRING",
			JsonToken::NUMBER => "NUMBER",
			JsonToken::BOOLEAN => "BOOLEAN",
			JsonToken::NULL => "NULL",
			JsonToken::END_DOCUMENT => "END_DOCUMENT",
		}
	}
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Peeked {
	None,
	BeginObject,
	EndObject,
	BeginArray,
	EndArray,
	True,
	False,
	Null,
	DoubleQuoted,
	DoubleQuotedName,
	Long,
	Number,
	Eof,
}

const NUMBER_CHAR_NONE: u8 = 0;
const NUMBER_CHAR_SIGN: u8 = 1;
const NUMBER_CHAR_DIGIT: u8 = 2;
const NUMBER_CHAR_DECIMAL: u8 = 3;
const NUMBER_CHAR_FRACTION_DIGIT: u8 = 4;
const NUMBER_CHAR_EXP_E: u8 = 5;
const NUMBER_CHAR_EXP_SIGN: u8 = 6;
const NUMBER_CHAR_EXP_DIGIT: u8 = 7;
const MIN_INCOMPLETE_INTEGER: i64 = i64::MIN / 10;

/// `com.google.gson.stream.JsonReader` over a whole in-memory document.
pub struct JsonReader {
	buffer: Vec<u16>,
	pos: usize,
	line_number: usize,
	line_start: usize,
	peeked: Peeked,
	peeked_long: i64,
	peeked_number_length: usize,
	stack: Vec<JsonScope>,
	path_names: Vec<Option<JStr>>,
	path_indices: Vec<i32>,
	strictness: Strictness,
	nesting_limit: usize,
	// for the NUMBER literal of a PEEKED_LONG (Long.toString(peekedLong) == the literal)
	peeked_long_literal: Option<JStr>,
}

type R<T> = JResult<T>;

impl JsonReader {
	pub fn new(json: JStr) -> JsonReader {
		JsonReader {
			buffer: json.as_utf16().to_vec(),
			pos: 0,
			line_number: 0,
			line_start: 0,
			peeked: Peeked::None,
			peeked_long: 0,
			peeked_number_length: 0,
			stack: vec![JsonScope::EMPTY_DOCUMENT],
			path_names: vec![None],
			path_indices: vec![0],
			strictness: Strictness::LEGACY_STRICT,
			nesting_limit: 255,
			peeked_long_literal: None,
		}
	}

	pub fn set_strictness(&mut self, strictness: Strictness) {
		self.strictness = strictness;
	}

	pub fn get_strictness(&self) -> Strictness {
		self.strictness
	}

	pub fn set_nesting_limit(&mut self, limit: usize) {
		self.nesting_limit = limit;
	}

	/// `close()`.
	pub fn close(&mut self) {
		self.peeked = Peeked::None;
		self.stack.clear();
		self.stack.push(JsonScope::CLOSED);
		self.path_names = vec![None];
		self.path_indices = vec![0];
	}

	fn top(&self) -> JsonScope {
		*self.stack.last().unwrap()
	}

	fn set_top(&mut self, s: JsonScope) {
		*self.stack.last_mut().unwrap() = s;
	}

	fn push(&mut self, new_top: JsonScope) -> R<()> {
		if self.stack.len() - 1 >= self.nesting_limit {
			return Err(JavaThrowable::new(
				&MALFORMED_JSON_EXCEPTION,
				format!("Nesting limit {} reached{}", self.nesting_limit, self.location_string()),
			));
		}
		self.stack.push(new_top);
		self.path_names.push(None);
		self.path_indices.push(0);
		Ok(())
	}

	fn pop(&mut self) {
		self.stack.pop();
		self.path_names.pop();
		self.path_indices.pop();
	}

	fn increment_path_index(&mut self) {
		if let Some(i) = self.path_indices.last_mut() {
			*i += 1;
		}
	}

	pub fn begin_array(&mut self) -> R<()> {
		let p = self.peek_raw()?;
		if p == Peeked::BeginArray {
			self.push(JsonScope::EMPTY_ARRAY)?;
			self.peeked = Peeked::None;
			Ok(())
		} else {
			Err(self.unexpected_token_error("BEGIN_ARRAY")?)
		}
	}

	pub fn end_array(&mut self) -> R<()> {
		let p = self.peek_raw()?;
		if p == Peeked::EndArray {
			self.pop();
			self.increment_path_index();
			self.peeked = Peeked::None;
			Ok(())
		} else {
			Err(self.unexpected_token_error("END_ARRAY")?)
		}
	}

	pub fn begin_object(&mut self) -> R<()> {
		let p = self.peek_raw()?;
		if p == Peeked::BeginObject {
			self.push(JsonScope::EMPTY_OBJECT)?;
			self.peeked = Peeked::None;
			Ok(())
		} else {
			Err(self.unexpected_token_error("BEGIN_OBJECT")?)
		}
	}

	pub fn end_object(&mut self) -> R<()> {
		let p = self.peek_raw()?;
		if p == Peeked::EndObject {
			self.pop();
			self.increment_path_index();
			self.peeked = Peeked::None;
			Ok(())
		} else {
			Err(self.unexpected_token_error("END_OBJECT")?)
		}
	}

	pub fn has_next(&mut self) -> R<bool> {
		let p = self.peek_raw()?;
		Ok(p != Peeked::EndObject && p != Peeked::EndArray && p != Peeked::Eof)
	}

	fn peek_raw(&mut self) -> R<Peeked> {
		let p = self.peeked;
		if p == Peeked::None { self.do_peek() } else { Ok(p) }
	}

	pub fn peek(&mut self) -> R<JsonToken> {
		Ok(match self.peek_raw()? {
			Peeked::BeginObject => JsonToken::BEGIN_OBJECT,
			Peeked::EndObject => JsonToken::END_OBJECT,
			Peeked::BeginArray => JsonToken::BEGIN_ARRAY,
			Peeked::EndArray => JsonToken::END_ARRAY,
			Peeked::DoubleQuotedName => JsonToken::NAME,
			Peeked::True | Peeked::False => JsonToken::BOOLEAN,
			Peeked::Null => JsonToken::NULL,
			Peeked::DoubleQuoted => JsonToken::STRING,
			Peeked::Long | Peeked::Number => JsonToken::NUMBER,
			Peeked::Eof => JsonToken::END_DOCUMENT,
			Peeked::None => unreachable!("AssertionError"),
		})
	}

	fn do_peek(&mut self) -> R<Peeked> {
		let peek_stack = self.top();
		match peek_stack {
			JsonScope::EMPTY_ARRAY => self.set_top(JsonScope::NONEMPTY_ARRAY),
			JsonScope::NONEMPTY_ARRAY => {
				// Look for a comma before the next element.
				let c = self.next_non_whitespace(true)?.unwrap();
				match c {
					0x5D => return self.set_peeked(Peeked::EndArray),
					0x3B => self.check_lenient()?,
					0x2C => {}
					_ => return Err(self.syntax_error("Unterminated array")),
				}
			}
			JsonScope::EMPTY_OBJECT | JsonScope::NONEMPTY_OBJECT => {
				self.set_top(JsonScope::DANGLING_NAME);
				// Look for a comma before the next element.
				if peek_stack == JsonScope::NONEMPTY_OBJECT {
					let c = self.next_non_whitespace(true)?.unwrap();
					match c {
						0x7D => return self.set_peeked(Peeked::EndObject),
						0x3B => self.check_lenient()?,
						0x2C => {}
						_ => return Err(self.syntax_error("Unterminated object")),
					}
				}
				let c = self.next_non_whitespace(true)?.unwrap();
				return match c {
					0x22 => self.set_peeked(Peeked::DoubleQuotedName),
					0x27 => {
						self.check_lenient()?;
						unreachable!()
					}
					0x7D => {
						if peek_stack != JsonScope::NONEMPTY_OBJECT {
							self.set_peeked(Peeked::EndObject)
						} else {
							Err(self.syntax_error("Expected name"))
						}
					}
					_ => {
						self.check_lenient()?;
						unreachable!()
					}
				};
			}
			JsonScope::DANGLING_NAME => {
				self.set_top(JsonScope::NONEMPTY_OBJECT);
				// Look for a colon before the value.
				let c = self.next_non_whitespace(true)?.unwrap();
				match c {
					0x3A => {}
					0x3D => self.check_lenient()?,
					_ => return Err(self.syntax_error("Expected ':'")),
				}
			}
			JsonScope::EMPTY_DOCUMENT => self.set_top(JsonScope::NONEMPTY_DOCUMENT),
			JsonScope::NONEMPTY_DOCUMENT => {
				match self.next_non_whitespace(false)? {
					None => return self.set_peeked(Peeked::Eof),
					Some(_) => {
						self.check_lenient()?;
						self.pos -= 1;
					}
				}
			}
			JsonScope::CLOSED => crate::jthrow!(ILLEGAL_STATE_EXCEPTION, "JsonReader is closed"),
		}

		let c = self.next_non_whitespace(true)?.unwrap();
		match c {
			0x5D if peek_stack == JsonScope::EMPTY_ARRAY => return self.set_peeked(Peeked::EndArray),
			// fall-through to handle ",]"
			0x5D | 0x3B | 0x2C => {
				// In lenient mode, a 0-length literal in an array means 'null'.
				if peek_stack == JsonScope::EMPTY_ARRAY || peek_stack == JsonScope::NONEMPTY_ARRAY {
					self.check_lenient()?;
					unreachable!()
				} else {
					return Err(self.syntax_error("Unexpected value"));
				}
			}
			0x27 => {
				self.check_lenient()?;
				unreachable!()
			}
			0x22 => return self.set_peeked(Peeked::DoubleQuoted),
			0x5B => return self.set_peeked(Peeked::BeginArray),
			0x7B => return self.set_peeked(Peeked::BeginObject),
			_ => self.pos -= 1, // Don't consume the first character in a literal value.
		}

		let result = self.peek_keyword()?;
		if result != Peeked::None {
			return Ok(result);
		}
		let result = self.peek_number()?;
		if result != Peeked::None {
			return Ok(result);
		}
		if !self.is_literal(self.buffer[self.pos])? {
			return Err(self.syntax_error("Expected value"));
		}
		self.check_lenient()?;
		unreachable!()
	}

	fn set_peeked(&mut self, p: Peeked) -> R<Peeked> {
		self.peeked = p;
		Ok(p)
	}

	fn peek_keyword(&mut self) -> R<Peeked> {
		// Figure out which keyword we're matching against by its first character.
		let c = self.buffer[self.pos];
		let (keyword, keyword_upper, peeking) = match c {
			0x74 | 0x54 => ("true", "TRUE", Peeked::True),
			0x66 | 0x46 => ("false", "FALSE", Peeked::False),
			0x6E | 0x4E => ("null", "NULL", Peeked::Null),
			_ => return Ok(Peeked::None),
		};
		let allows_upper_cased = self.strictness != Strictness::STRICT;
		// Uppercased keywords are not allowed in STRICT mode
		let (k, ku) = (keyword.as_bytes(), keyword_upper.as_bytes());
		let length = k.len();
		for i in 0..length {
			if self.pos + i >= self.buffer.len() {
				return Ok(Peeked::None);
			}
			let c = self.buffer[self.pos + i];
			let matched = c == k[i] as u16 || (allows_upper_cased && c == ku[i] as u16);
			if !matched {
				return Ok(Peeked::None);
			}
		}
		if self.pos + length < self.buffer.len() {
			// Don't match trues, falsey or nullsoft!
			if self.is_literal(self.buffer[self.pos + length])? {
				return Ok(Peeked::None);
			}
		}
		// We've found the keyword followed either by EOF or by a non-literal character.
		self.pos += length;
		self.set_peeked(peeking)
	}

	fn peek_number(&mut self) -> R<Peeked> {
		let p = self.pos;
		let l = self.buffer.len();
		let mut value: i64 = 0; // Negative to accommodate Long.MIN_VALUE more easily.
		let mut negative = false;
		let mut fits_in_long = true;
		let mut last = NUMBER_CHAR_NONE;
		let mut i = 0;
		loop {
			if p + i == l {
				break;
			}
			let c = self.buffer[p + i];
			match c {
				0x2D => {
					if last == NUMBER_CHAR_NONE {
						negative = true;
						last = NUMBER_CHAR_SIGN;
					} else if last == NUMBER_CHAR_EXP_E {
						last = NUMBER_CHAR_EXP_SIGN;
					} else {
						return Ok(Peeked::None);
					}
				}
				0x2B => {
					if last == NUMBER_CHAR_EXP_E {
						last = NUMBER_CHAR_EXP_SIGN;
					} else {
						return Ok(Peeked::None);
					}
				}
				0x65 | 0x45 => {
					if last == NUMBER_CHAR_DIGIT || last == NUMBER_CHAR_FRACTION_DIGIT {
						last = NUMBER_CHAR_EXP_E;
					} else {
						return Ok(Peeked::None);
					}
				}
				0x2E => {
					if last == NUMBER_CHAR_DIGIT {
						last = NUMBER_CHAR_DECIMAL;
					} else {
						return Ok(Peeked::None);
					}
				}
				_ => {
					if !(0x30..=0x39).contains(&c) {
						if !self.is_literal(c)? {
							break;
						}
						return Ok(Peeked::None);
					}
					let d = (c - 0x30) as i64;
					if last == NUMBER_CHAR_SIGN || last == NUMBER_CHAR_NONE {
						value = -d;
						last = NUMBER_CHAR_DIGIT;
					} else if last == NUMBER_CHAR_DIGIT {
						if value == 0 {
							return Ok(Peeked::None); // Leading '0' prefix is not allowed (since it could be octal).
						}
						let new_value = value.wrapping_mul(10).wrapping_sub(d);
						fits_in_long &= value > MIN_INCOMPLETE_INTEGER
							|| (value == MIN_INCOMPLETE_INTEGER && new_value < value);
						value = new_value;
					} else if last == NUMBER_CHAR_DECIMAL {
						last = NUMBER_CHAR_FRACTION_DIGIT;
					} else if last == NUMBER_CHAR_EXP_E || last == NUMBER_CHAR_EXP_SIGN {
						last = NUMBER_CHAR_EXP_DIGIT;
					}
				}
			}
			i += 1;
		}

		// We've read a complete number. Decide if it's a PEEKED_LONG or a PEEKED_NUMBER.
		// Don't store -0 as long; user might want to read it as double -0.0
		if last == NUMBER_CHAR_DIGIT
			&& fits_in_long
			&& (value != i64::MIN || negative)
			&& (value != 0 || !negative)
		{
			self.peeked_long = if negative { value } else { value.wrapping_neg() };
			self.peeked_long_literal = Some(JStr::from_utf16(&self.buffer[p..p + i]));
			self.pos += i;
			self.set_peeked(Peeked::Long)
		} else if last == NUMBER_CHAR_DIGIT || last == NUMBER_CHAR_FRACTION_DIGIT || last == NUMBER_CHAR_EXP_DIGIT {
			self.peeked_number_length = i;
			self.set_peeked(Peeked::Number)
		} else {
			Ok(Peeked::None)
		}
	}

	fn is_literal(&self, c: u16) -> R<bool> {
		match c {
			0x2F | 0x5C | 0x3B | 0x23 | 0x3D => {
				self.check_lenient()?; // fall-through
				Ok(false)
			}
			0x7B | 0x7D | 0x5B | 0x5D | 0x3A | 0x2C | 0x20 | 0x09 | 0x0C | 0x0D | 0x0A => Ok(false),
			_ => Ok(true),
		}
	}

	/// `nextName()`.
	pub fn next_name(&mut self) -> R<JStr> {
		let p = self.peek_raw()?;
		let result = if p == Peeked::DoubleQuotedName {
			self.next_quoted_value(0x22)?
		} else {
			return Err(self.unexpected_token_error("a name")?);
		};
		self.peeked = Peeked::None;
		*self.path_names.last_mut().unwrap() = Some(result.clone());
		Ok(result)
	}

	/// `nextString()`: strings, and numbers as their literal text.
	pub fn next_string(&mut self) -> R<JStr> {
		let p = self.peek_raw()?;
		let result = match p {
			Peeked::DoubleQuoted => self.next_quoted_value(0x22)?,
			Peeked::Long => self.peeked_long_literal.take().unwrap_or_else(|| JStr::from(self.peeked_long.to_string())),
			Peeked::Number => {
				let s = JStr::from_utf16(&self.buffer[self.pos..self.pos + self.peeked_number_length]);
				self.pos += self.peeked_number_length;
				s
			}
			_ => return Err(self.unexpected_token_error("a string")?),
		};
		self.peeked = Peeked::None;
		self.increment_path_index();
		Ok(result)
	}

	pub fn next_boolean(&mut self) -> R<bool> {
		let p = self.peek_raw()?;
		let result = match p {
			Peeked::True => true,
			Peeked::False => false,
			_ => return Err(self.unexpected_token_error("a boolean")?),
		};
		self.peeked = Peeked::None;
		self.increment_path_index();
		Ok(result)
	}

	pub fn next_null(&mut self) -> R<()> {
		let p = self.peek_raw()?;
		if p == Peeked::Null {
			self.peeked = Peeked::None;
			self.increment_path_index();
			Ok(())
		} else {
			Err(self.unexpected_token_error("null")?)
		}
	}

	/// `JsonReader.nextQuotedValue(char quote)`.
	fn next_quoted_value(&mut self, quote: u16) -> R<JStr> {
		let mut builder: Vec<u16> = Vec::new();
		let mut p = self.pos;
		let l = self.buffer.len();
		let mut start = p;
		while p < l {
			let c = self.buffer[p];
			p += 1;
			// In strict mode, throw an exception when meeting unescaped control characters
			if self.strictness == Strictness::STRICT && c < 0x20 {
				return Err(self.syntax_error(
					"Unescaped control characters (\\u0000-\\u001F) are not allowed in strict mode",
				));
			} else if c == quote {
				self.pos = p;
				builder.extend_from_slice(&self.buffer[start..p - 1]);
				return Ok(JStr::from_utf16(&builder));
			} else if c == 0x5C {
				self.pos = p;
				let escape_char = self.read_escape_character()?;
				builder.extend_from_slice(&self.buffer[start..p - 1]);
				builder.push(escape_char);
				p = self.pos;
				start = p;
			} else if c == 0x0A {
				self.line_number += 1;
				self.line_start = p;
			}
		}
		self.pos = p;
		Err(self.syntax_error("Unterminated string"))
	}

	fn read_escape_character(&mut self) -> R<u16> {
		if self.pos == self.buffer.len() {
			return Err(self.syntax_error("Unterminated escape sequence"));
		}
		let escaped = self.buffer[self.pos];
		self.pos += 1;
		match escaped {
			0x75 => {
				if self.pos + 4 > self.buffer.len() {
					return Err(self.syntax_error("Unterminated escape sequence"));
				}
				// Equivalent to Integer.parseInt(stringPool.get(buffer, pos, 4), 16);
				let mut result: u16 = 0;
				for i in self.pos..self.pos + 4 {
					let c = self.buffer[i];
					result <<= 4;
					let d = match c {
						0x30..=0x39 => c - 0x30,
						0x61..=0x66 => c - 0x61 + 10,
						0x41..=0x46 => c - 0x41 + 10,
						_ => {
							let s = JStr::from_utf16(&self.buffer[self.pos..self.pos + 4]);
							return Err(self.syntax_error(&format!("Malformed Unicode escape \\u{}", s)));
						}
					};
					result += d;
				}
				self.pos += 4;
				Ok(result)
			}
			0x74 => Ok(0x09),
			0x62 => Ok(0x08),
			0x6E => Ok(0x0A),
			0x72 => Ok(0x0D),
			0x66 => Ok(0x0C),
			0x0A => {
				if self.strictness == Strictness::STRICT {
					return Err(self.syntax_error("Cannot escape a newline character in strict mode"));
				}
				self.line_number += 1;
				self.line_start = self.pos;
				Ok(escaped)
			}
			0x27 => {
				if self.strictness == Strictness::STRICT {
					return Err(self.syntax_error("Invalid escaped character \"'\" in strict mode"));
				}
				Ok(escaped)
			}
			0x22 | 0x5C | 0x2F => Ok(escaped),
			_ => Err(self.syntax_error("Invalid escape sequence")),
		}
	}

	/// `nextNonWhitespace(throwOnEof)`; `None` = EOF.
	fn next_non_whitespace(&mut self, throw_on_eof: bool) -> R<Option<u16>> {
		let mut p = self.pos;
		let l = self.buffer.len();
		while p < l {
			let c = self.buffer[p];
			p += 1;
			if c == 0x0A {
				self.line_number += 1;
				self.line_start = p;
				continue;
			} else if c == 0x20 || c == 0x0D || c == 0x09 {
				continue;
			}
			self.pos = p;
			if c == 0x2F {
				if p == l {
					return Ok(Some(c));
				}
				self.check_lenient()?;
				unreachable!()
			} else if c == 0x23 {
				self.check_lenient()?;
				unreachable!()
			}
			return Ok(Some(c));
		}
		self.pos = p;
		if throw_on_eof {
			Err(JavaThrowable::new(&EOF_EXCEPTION, format!("End of input{}", self.location_string())))
		} else {
			Ok(None)
		}
	}

	fn check_lenient(&self) -> R<()> {
		if self.strictness != Strictness::LENIENT {
			return Err(self.syntax_error("Use JsonReader.setStrictness(Strictness.LENIENT) to accept malformed JSON"));
		}
		// Lenient reading is not ported. It is still reachable through this module's public API
		// (`GsonBuilder::new()` without `set_strictness` -> `read_tree` switches the LEGACY_STRICT
		// reader to LENIENT; `JsonReader::set_strictness(LENIENT)`), so this is a missing feature, not
		// an invariant. No in-scope caller reaches it: every in-scope Gson is built from
		// `GsonUtils.defaultGsonBuilder()` (`setStrictness(Strictness.STRICT)`): `JadxConfigAdapter`
		// (CLI config), `XApkLoader` / `ApkmUtils` (manifests), and the write-only `JsonCodeGen` /
		// `JsonMappingGen`; `CallGraphExportJson` also sets STRICT and only writes.
		todo!("JsonReader.java checkLenient: Gson lenient reading (Strictness.LENIENT) not ported; no in-scope caller")
	}

	fn location_string(&self) -> String {
		let line = self.line_number + 1;
		let column = self.pos - self.line_start + 1;
		format!(" at line {} column {} path {}", line, column, self.get_path())
	}

	/// `getPath()`.
	pub fn get_path(&self) -> String {
		let mut result = String::from("$");
		for (i, scope) in self.stack.iter().enumerate() {
			match scope {
				JsonScope::EMPTY_ARRAY | JsonScope::NONEMPTY_ARRAY => {
					result.push('[');
					result.push_str(&self.path_indices[i].to_string());
					result.push(']');
				}
				JsonScope::EMPTY_OBJECT | JsonScope::DANGLING_NAME | JsonScope::NONEMPTY_OBJECT => {
					result.push('.');
					if let Some(n) = &self.path_names[i] {
						result.push_str(&n.to_string());
					}
				}
				_ => {}
			}
		}
		result
	}

	fn syntax_error(&self, message: &str) -> JavaThrowable {
		JavaThrowable::new(
			&MALFORMED_JSON_EXCEPTION,
			format!("{}{}\nSee {}", message, self.location_string(), MALFORMED_JSON_URL),
		)
	}

	fn unexpected_token_error(&mut self, expected: &str) -> R<JavaThrowable> {
		let token = self.peek()?;
		Ok(JavaThrowable::new(
			&ILLEGAL_STATE_EXCEPTION,
			format!(
				"Expected {} but was {}{}\nSee https://github.com/google/gson/blob/main/Troubleshooting.md#unexpected-json-structure",
				expected,
				token.name(),
				self.location_string()
			),
		))
	}

	/// Reads the next value as a tree (`JsonParser` / `JsonElement` adapter shape): strings →
	/// `Str`, numbers → `Number(literal)`, objects → `Map` in document order (duplicates kept).
	pub fn read_jvalue(&mut self) -> R<JValue> {
		Ok(match self.peek()? {
			JsonToken::BEGIN_ARRAY => {
				self.begin_array()?;
				let mut items = Vec::new();
				while self.has_next()? {
					items.push(self.read_jvalue()?);
				}
				self.end_array()?;
				JValue::List(items)
			}
			JsonToken::BEGIN_OBJECT => {
				self.begin_object()?;
				let mut entries = Vec::new();
				while self.has_next()? {
					let name = self.next_name()?;
					entries.push((name, self.read_jvalue()?));
				}
				self.end_object()?;
				JValue::Map(entries)
			}
			JsonToken::STRING => JValue::Str(self.next_string()?),
			JsonToken::NUMBER => JValue::Number(self.next_string()?),
			JsonToken::BOOLEAN => JValue::Bool(self.next_boolean()?),
			JsonToken::NULL => {
				self.next_null()?;
				JValue::Null
			}
			t => {
				return Err(JavaThrowable::new(
					&ILLEGAL_ARGUMENT_EXCEPTION,
					format!("Unexpected token: {}{}", t.name(), self.location_string()),
				))
			}
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::exceptions::java_try;
	use crate::java::reflect::{Annotation, ToJValue};

	// Expected strings come from Gson 2.14.0 on JDK 25 (target/tmp/gson6/java/GsonCases.java, G2.java).

	#[derive(Default)]
	struct Line {
		code: Option<JStr>,
		offset: Option<JStr>,
		source_line: Option<i32>,
	}
	impl Reflect for Line {
		fn get_fields(&self) -> Vec<JField> {
			vec![
				JField { name: "code", annotations: &[], value: self.code.to_jvalue() },
				JField { name: "offset", annotations: &[], value: self.offset.to_jvalue() },
				JField { name: "sourceLine", annotations: &[], value: self.source_line.to_jvalue() },
			]
		}
	}
	#[derive(Default)]
	struct Node {
		name: Option<JStr>,
		alias: Option<JStr>,
		declaration: Option<JStr>,
		access_flags: i32,
	}
	fn node_fields(n: &Node) -> Vec<JField> {
		vec![
			JField { name: "name", annotations: &[], value: n.name.to_jvalue() },
			JField { name: "alias", annotations: &[], value: n.alias.to_jvalue() },
			JField { name: "declaration", annotations: &[], value: n.declaration.to_jvalue() },
			JField { name: "accessFlags", annotations: &[], value: n.access_flags.to_jvalue() },
		]
	}
	#[derive(Default)]
	struct Mth {
		node: Node,
		signature: Option<JStr>,
		return_type: Option<JStr>,
		arguments: Option<Vec<JStr>>,
		lines: Option<Vec<Line>>,
		offset: Option<JStr>,
	}
	impl Reflect for Mth {
		fn get_fields(&self) -> Vec<JField> {
			let mut v = vec![
				JField { name: "signature", annotations: &[], value: self.signature.to_jvalue() },
				JField { name: "returnType", annotations: &[], value: self.return_type.to_jvalue() },
				JField { name: "arguments", annotations: &[], value: self.arguments.to_jvalue() },
				JField { name: "lines", annotations: &[], value: self.lines.to_jvalue() },
				JField { name: "offset", annotations: &[], value: self.offset.to_jvalue() },
			];
			v.extend(node_fields(&self.node));
			v
		}
	}
	#[derive(Default)]
	struct Cls {
		node: Node,
		pkg: Option<JStr>,
		type_: Option<JStr>,
		super_class: Option<JStr>,
		interfaces: Option<Vec<JStr>>,
		dex: Option<JStr>,
		methods: Option<Vec<Mth>>,
		inner_classes: Option<Vec<Cls>>,
		imports: Option<Vec<JStr>>,
	}
	impl Reflect for Cls {
		fn get_fields(&self) -> Vec<JField> {
			let mut v = vec![
				JField { name: "pkg", annotations: &[Annotation::SerializedName("package")], value: self.pkg.to_jvalue() },
				JField { name: "type", annotations: &[], value: self.type_.to_jvalue() },
				JField { name: "superClass", annotations: &[Annotation::SerializedName("extends")], value: self.super_class.to_jvalue() },
				JField { name: "interfaces", annotations: &[Annotation::SerializedName("implements")], value: self.interfaces.to_jvalue() },
				JField { name: "dex", annotations: &[], value: self.dex.to_jvalue() },
				JField { name: "methods", annotations: &[], value: self.methods.to_jvalue() },
				JField { name: "innerClasses", annotations: &[], value: self.inner_classes.to_jvalue() },
				JField { name: "imports", annotations: &[], value: self.imports.to_jvalue() },
			];
			v.extend(node_fields(&self.node));
			v
		}
	}

	fn s(x: &str) -> JStr {
		JStr::from(x)
	}

	fn sample_cls() -> Cls {
		let code: Vec<u16> = "\tif (a < b && c > d) { s = \"x='y'\\\\\"; }\u{2028}\u{2029}\u{1}\u{1f}\u{8}\u{c}\r\n"
			.encode_utf16()
			.chain([0xD800u16])
			.chain("!\u{e9}\u{20ac}".encode_utf16())
			.collect();
		let l1 = Line { code: Some(JStr::from_utf16(&code)), offset: Some(s("0x1")), source_line: Some(12) };
		let m = Mth {
			node: Node { name: Some(s("f")), declaration: Some(s("void f() {")), ..Default::default() },
			signature: Some(s("f()V")),
			return_type: Some(s("void")),
			arguments: Some(vec![]),
			lines: Some(vec![l1, Line::default()]),
			offset: Some(s("0x0")),
		};
		Cls {
			node: Node { name: Some(s("a.b.C")), access_flags: 1, ..Default::default() },
			pkg: Some(s("a.b")),
			type_: Some(s("class")),
			interfaces: Some(vec![]),
			dex: Some(s("classes.dex")),
			methods: Some(vec![m]),
			inner_classes: Some(vec![Cls::default()]),
			imports: Some(vec![s("java.util.List")]),
			..Default::default()
		}
	}

	fn default_gson_builder() -> GsonBuilder {
		let mut b = GsonBuilder::new();
		b.disable_jdk_unsafe().disable_inner_class_serialization().set_strictness(Strictness::STRICT).set_pretty_printing();
		b
	}

	/// The expected escape-free text: `\uXXXX` in the expectation means that UTF-16 unit.
	fn unesc(x: &str) -> JStr {
		let b: Vec<char> = x.chars().collect();
		let mut out = Vec::new();
		let mut i = 0;
		while i < b.len() {
			if b[i] == '\\' && b.get(i + 1) == Some(&'u') {
				let h: String = b[i + 2..i + 6].iter().collect();
				out.push(u16::from_str_radix(&h, 16).unwrap());
				i += 6;
			} else if b[i] == '\\' && b.get(i + 1) == Some(&'\\') {
				out.push('\\' as u16);
				i += 2;
			} else {
				let mut buf = [0u16; 2];
				out.extend_from_slice(b[i].encode_utf16(&mut buf));
				i += 1;
			}
		}
		JStr::from_utf16(&out)
	}

	#[test]
	fn cls_dashes_no_html() {
		let gson = default_gson_builder()
			.set_field_naming_policy(FieldNamingPolicy::LOWER_CASE_WITH_DASHES)
			.disable_html_escaping()
			.create();
		let expected = r#"{\u000a  "package": "a.b",\u000a  "type": "class",\u000a  "implements": [],\u000a  "dex": "classes.dex",\u000a  "methods": [\u000a    {\u000a      "signature": "f()V",\u000a      "return-type": "void",\u000a      "arguments": [],\u000a      "lines": [\u000a        {\u000a          "code": "\\tif (a < b && c > d) { s = \\"x='y'\\\\\\\\\\"; }\\u2028\\u2029\\u0001\\u001f\\b\\f\\r\\n\ud800!\u00e9\u20ac",\u000a          "offset": "0x1",\u000a          "source-line": 12\u000a        },\u000a        {}\u000a      ],\u000a      "offset": "0x0",\u000a      "name": "f",\u000a      "declaration": "void f() {",\u000a      "access-flags": 0\u000a    }\u000a  ],\u000a  "inner-classes": [\u000a    {\u000a      "access-flags": 0\u000a    }\u000a  ],\u000a  "imports": [\u000a    "java.util.List"\u000a  ],\u000a  "name": "a.b.C",\u000a  "access-flags": 1\u000a}"#;
		assert_eq!(gson.to_json(&sample_cls()), unesc(expected));
	}

	#[test]
	fn cls_identity_html() {
		let gson = default_gson_builder().create();
		let expected = r#"{\u000a  "package": "a.b",\u000a  "type": "class",\u000a  "implements": [],\u000a  "dex": "classes.dex",\u000a  "methods": [\u000a    {\u000a      "signature": "f()V",\u000a      "returnType": "void",\u000a      "arguments": [],\u000a      "lines": [\u000a        {\u000a          "code": "\\tif (a \\u003c b \\u0026\\u0026 c \\u003e d) { s \\u003d \\"x\\u003d\\u0027y\\u0027\\\\\\\\\\"; }\\u2028\\u2029\\u0001\\u001f\\b\\f\\r\\n\ud800!\u00e9\u20ac",\u000a          "offset": "0x1",\u000a          "sourceLine": 12\u000a        },\u000a        {}\u000a      ],\u000a      "offset": "0x0",\u000a      "name": "f",\u000a      "declaration": "void f() {",\u000a      "accessFlags": 0\u000a    }\u000a  ],\u000a  "innerClasses": [\u000a    {\u000a      "accessFlags": 0\u000a    }\u000a  ],\u000a  "imports": [\u000a    "java.util.List"\u000a  ],\u000a  "name": "a.b.C",\u000a  "accessFlags": 1\u000a}"#;
		assert_eq!(gson.to_json(&sample_cls()), unesc(expected));
	}

	#[test]
	fn cls_compact() {
		let gson = GsonBuilder::new().create();
		let expected = r#"{"package":"a.b","type":"class","implements":[],"dex":"classes.dex","methods":[{"signature":"f()V","returnType":"void","arguments":[],"lines":[{"code":"\\tif (a \\u003c b \\u0026\\u0026 c \\u003e d) { s \\u003d \\"x\\u003d\\u0027y\\u0027\\\\\\\\\\"; }\\u2028\\u2029\\u0001\\u001f\\b\\f\\r\\n\ud800!\u00e9\u20ac","offset":"0x1","sourceLine":12},{}],"offset":"0x0","name":"f","declaration":"void f() {","accessFlags":0}],"innerClasses":[{"accessFlags":0}],"imports":["java.util.List"],"name":"a.b.C","accessFlags":1}"#;
		assert_eq!(gson.to_json(&sample_cls()), unesc(expected));
	}

	#[test]
	fn naming_policies() {
		let names = ["accessFlags", "URL", "aB", "_x", "innerClasses", "a1B2", "$x", "_9a", "x", "\u{e9}", "\u{df}a"];
		let cases = [
			(FieldNamingPolicy::IDENTITY, "accessFlags|URL|aB|_x|innerClasses|a1B2|$x|_9a|x|\u{e9}|\u{df}a|"),
			(FieldNamingPolicy::UPPER_CAMEL_CASE, "AccessFlags|URL|AB|_X|InnerClasses|A1B2|$X|_9A|X|\u{c9}|\u{df}a|"),
			(FieldNamingPolicy::UPPER_CAMEL_CASE_WITH_SPACES, "Access Flags|U R L|A B|_X|Inner Classes|A1 B2|$X|_9A|X|\u{c9}|\u{df}a|"),
			(FieldNamingPolicy::UPPER_CASE_WITH_UNDERSCORES, "ACCESS_FLAGS|U_R_L|A_B|_X|INNER_CLASSES|A1_B2|$X|_9A|X|\u{c9}|SSA|"),
			(FieldNamingPolicy::LOWER_CASE_WITH_UNDERSCORES, "access_flags|u_r_l|a_b|_x|inner_classes|a1_b2|$x|_9a|x|\u{e9}|\u{df}a|"),
			(FieldNamingPolicy::LOWER_CASE_WITH_DASHES, "access-flags|u-r-l|a-b|_x|inner-classes|a1-b2|$x|_9a|x|\u{e9}|\u{df}a|"),
			(FieldNamingPolicy::LOWER_CASE_WITH_DOTS, "access.flags|u.r.l|a.b|_x|inner.classes|a1.b2|$x|_9a|x|\u{e9}|\u{df}a|"),
		];
		for (p, expected) in cases {
			let mut got = String::new();
			for n in names {
				got.push_str(&p.translate_name(n).to_string());
				got.push('|');
			}
			assert_eq!(got, expected, "{:?}", p);
		}
	}

	// ---- config-like class (JadxConfigAdapter shape) ----

	#[derive(Clone, Copy, PartialEq, Eq, Debug)]
	#[allow(non_camel_case_types)]
	enum Mode {
		AUTO,
		SIMPLE,
		FALLBACK,
	}
	impl JavaEnum for Mode {
		const VALUES: &'static [Self] = &[Mode::AUTO, Mode::SIMPLE, Mode::FALLBACK];
		fn ordinal(self) -> usize {
			self as usize
		}
	}
	impl Mode {
		fn name(self) -> &'static str {
			match self {
				Mode::AUTO => "AUTO",
				Mode::SIMPLE => "SIMPLE",
				Mode::FALLBACK => "FALLBACK",
			}
		}
	}
	crate::java_enum_jvalue!(Mode, "SIMPLE" => "simple-x");

	struct Conf {
		files: Vec<JStr>,
		skip_resources: bool,
		threads_count: i32,
		output_format: JStr,
		use_src: Option<bool>,
		mode: Mode,
		null_mode: Option<Mode>,
		flags: EnumSet<Mode>,
		plugin_options: LinkedHashMap<JStr, Option<JStr>>,
		big: i64,
		with_null: Vec<Option<JStr>>,
		empty: LinkedHashMap<JStr, JValue>,
	}
	impl Default for Conf {
		fn default() -> Self {
			let mut flags = EnumSet::none_of();
			flags.add(Mode::AUTO);
			flags.add(Mode::FALLBACK);
			Conf {
				files: vec![s("a")],
				skip_resources: false,
				threads_count: 4,
				output_format: s("java"),
				use_src: None,
				mode: Mode::SIMPLE,
				null_mode: None,
				flags,
				plugin_options: LinkedHashMap::default(),
				big: 1 << 40,
				with_null: vec![Some(s("x")), None],
				empty: LinkedHashMap::default(),
			}
		}
	}
	const EXCL: &[Annotation] = &[Annotation::Custom("Excl")];
	impl Reflect for Conf {
		fn get_fields(&self) -> Vec<JField> {
			vec![
				JField { name: "files", annotations: EXCL, value: self.files.to_jvalue() },
				JField { name: "skipResources", annotations: &[], value: self.skip_resources.to_jvalue() },
				JField { name: "threadsCount", annotations: &[], value: self.threads_count.to_jvalue() },
				JField { name: "outputFormat", annotations: &[], value: self.output_format.to_jvalue() },
				JField { name: "useSrc", annotations: &[], value: self.use_src.to_jvalue() },
				JField { name: "mode", annotations: &[], value: self.mode.to_jvalue() },
				JField { name: "nullMode", annotations: &[], value: self.null_mode.to_jvalue() },
				JField { name: "flags", annotations: &[], value: self.flags.to_jvalue() },
				JField { name: "pluginOptions", annotations: &[], value: self.plugin_options.to_jvalue() },
				JField { name: "big", annotations: &[], value: self.big.to_jvalue() },
				JField { name: "withNull", annotations: &[], value: self.with_null.to_jvalue() },
				JField { name: "empty", annotations: &[], value: self.empty.to_jvalue() },
			]
		}
		fn set_field(&mut self, name: &str, v: JValue) {
			match name {
				"files" => assign(&mut self.files, v),
				"skipResources" => assign(&mut self.skip_resources, v),
				"threadsCount" => assign(&mut self.threads_count, v),
				"outputFormat" => assign(&mut self.output_format, v),
				"useSrc" => assign(&mut self.use_src, v),
				"mode" => assign(&mut self.mode, v),
				"nullMode" => assign(&mut self.null_mode, v),
				"flags" => assign(&mut self.flags, v),
				"pluginOptions" => assign(&mut self.plugin_options, v),
				"big" => assign(&mut self.big, v),
				"withNull" => assign(&mut self.with_null, v),
				"empty" => assign(&mut self.empty, v),
				_ => unreachable!(),
			}
		}
	}

	fn conf_gson() -> Gson {
		default_gson_builder().set_exclusion_strategies(|f| f.has_annotation(&Annotation::Custom("Excl"))).create()
	}

	#[test]
	fn conf_to_json() {
		let mut conf = Conf::default();
		conf.plugin_options.insert(s("k=1"), Some(s("v<2>")));
		conf.plugin_options.insert(s("n"), None);
		let expected = r#"{\u000a  "skipResources": false,\u000a  "threadsCount": 4,\u000a  "outputFormat": "java",\u000a  "mode": "simple-x",\u000a  "flags": [\u000a    "AUTO",\u000a    "FALLBACK"\u000a  ],\u000a  "pluginOptions": {\u000a    "k\\u003d1": "v\\u003c2\\u003e"\u000a  },\u000a  "big": 1099511627776,\u000a  "withNull": [\u000a    "x",\u000a    null\u000a  ],\u000a  "empty": {}\u000a}"#;
		assert_eq!(conf_gson().to_json(&conf), unesc(expected));
	}

	#[test]
	fn conf_from_json() {
		let gson = conf_gson();
		let json = s(r#"{"threadsCount":"7","skipResources":null,"outputFormat":12.50,"useSrc":"TRUE","mode":"simple-x","nullMode":"BOGUS","flags":["FALLBACK"],"pluginOptions":{"a":"b","c":null},"unknown":[1,{"z":2}],"files":["q"],"big":5}"#);
		let r: Conf = gson.from_json(&json).unwrap();
		let expected = r#"{\u000a  "skipResources": false,\u000a  "threadsCount": 7,\u000a  "outputFormat": "12.50",\u000a  "useSrc": true,\u000a  "mode": "simple-x",\u000a  "flags": [\u000a    "FALLBACK"\u000a  ],\u000a  "pluginOptions": {\u000a    "a": "b"\u000a  },\u000a  "big": 5,\u000a  "withNull": [\u000a    "x",\u000a    null\u000a  ],\u000a  "empty": {}\u000a}"#;
		assert_eq!(gson.to_json(&r), unesc(expected));
		assert_eq!(r.files, vec![s("a")]);
		assert_eq!(r.null_mode, None);
		assert!(gson.from_json::<Conf>(&s("  ")).is_none());
		assert!(gson.from_json::<Conf>(&s("null")).is_none());
		assert!(gson.from_json::<Conf>(&s("null x")).is_none());
		assert_eq!(gson.to_json_value(&JValue::Null), s("null"));
	}

	fn err_of(json: &str) -> String {
		let gson = conf_gson();
		let json = s(json);
		match java_try(|| {
			gson.from_json::<Conf>(&json);
			Ok(())
		}) {
			Ok(()) => "OK".to_string(),
			Err(e) => {
				assert!(e.is_instance_of(&JSON_SYNTAX_EXCEPTION));
				e.to_string()
			}
		}
	}

	#[test]
	fn reader_errors() {
		let lenient = "Use JsonReader.setStrictness(Strictness.LENIENT) to accept malformed JSON";
		let see = "\nSee https://github.com/google/gson/blob/main/Troubleshooting.md#malformed-json";
		let mj = "com.google.gson.JsonSyntaxException: com.google.gson.stream.MalformedJsonException: ";
		let cases: Vec<(&str, String)> = vec![
			("{} x", format!("{mj}{lenient} at line 1 column 5 path ${see}")),
			("{'a':1}", format!("{mj}{lenient} at line 1 column 3 path $.{see}")),
			("{\"useSrc\":TRUE}", format!("{mj}{lenient} at line 1 column 11 path $.useSrc{see}")),
			("{\"outputFormat\":\"a\u{1}\"}", format!("{mj}Unescaped control characters (\\u0000-\\u001F) are not allowed in strict mode at line 1 column 18 path $.outputFormat{see}")),
			("{\"s\":\"a\\'\"}", format!("{mj}Invalid escaped character \"'\" in strict mode at line 1 column 10 path $.s{see}")),
			("{\"s\":\"a\\x\"}", format!("{mj}Invalid escape sequence at line 1 column 10 path $.s{see}")),
			("{\"s\":\"\\u12g4\"}", format!("{mj}Malformed Unicode escape \\u12g4 at line 1 column 9 path $.s{see}")),
			("{\"l\":[1,]}", format!("{mj}{lenient} at line 1 column 10 path $.l[1]{see}")),
			("{\"b\":true,}", format!("{mj}Expected name at line 1 column 12 path $.b{see}")),
			("{\"s\":\"abc", format!("{mj}Unterminated string at line 1 column 10 path $.s{see}")),
			("{\"s\":", "com.google.gson.JsonSyntaxException: java.io.EOFException: End of input at line 1 column 6 path $.s".to_string()),
			("{\"s\" 1}", format!("{mj}Expected ':' at line 1 column 7 path $.s{see}")),
			("{\"s\":1 \"b\":true}", format!("{mj}Unterminated object at line 1 column 9 path $.s{see}")),
			("{\"l\":[1 2]}", format!("{mj}Unterminated array at line 1 column 10 path $.l[1]{see}")),
			("{\"lg\":01}", format!("{mj}{lenient} at line 1 column 7 path $.lg{see}")),
			("{/*x*/}", format!("{mj}{lenient} at line 1 column 3 path $.{see}")),
			("{\"s\":}", format!("{mj}Expected value at line 1 column 6 path $.s{see}")),
			("{\"s\":,}", format!("{mj}Unexpected value at line 1 column 7 path $.s{see}")),
			("{s:1}", format!("{mj}{lenient} at line 1 column 3 path $.{see}")),
			("{\n\"s\":\n x}", format!("{mj}{lenient} at line 3 column 2 path $.s{see}")),
		];
		for (json, expected) in cases {
			assert_eq!(err_of(json), expected, "input {:?}", json);
		}
		let deep = format!("{{\"empty\":{}", "[".repeat(300));
		assert!(err_of(&deep).ends_with(&format!("Nesting limit 255 reached at line 1 column 265 path $.empty{}", "[0]".repeat(254))));
	}

	#[test]
	fn binding_errors_and_coercions() {
		assert_eq!(err_of("{\"threadsCount\":1.5}"), "com.google.gson.JsonSyntaxException: java.lang.NumberFormatException: Expected an int but was 1.5");
		assert_eq!(err_of("\"x\""), "com.google.gson.JsonSyntaxException: java.lang.IllegalStateException: Expected BEGIN_OBJECT but was STRING");
		assert_eq!(err_of("{\"pluginOptions\":{\"a\":\"1\",\"a\":\"2\"}}"), "com.google.gson.JsonSyntaxException: duplicate key: a");
		assert_eq!(err_of("{\"files\":\"x\"}"), "OK"); // excluded field: skipped
		assert_eq!(err_of("{\"flags\":\"x\"}"), "com.google.gson.JsonSyntaxException: java.lang.IllegalStateException: Expected BEGIN_ARRAY but was STRING");
		assert_eq!(err_of("{\"skipResources\":1}"), "com.google.gson.JsonSyntaxException: java.lang.IllegalStateException: Expected a boolean but was NUMBER");
		assert_eq!(err_of("{\"big\":12345678901234567890}"), "com.google.gson.JsonSyntaxException: java.lang.NumberFormatException: Expected a long but was 12345678901234567890");
		assert_eq!(err_of("{\"outputFormat\":{}}"), "com.google.gson.JsonSyntaxException: java.lang.IllegalStateException: Expected a string but was BEGIN_OBJECT");
		assert_eq!(err_of("{\"threadsCount\":\"abc\"}"), "com.google.gson.JsonSyntaxException: java.lang.NumberFormatException: For input string: \"abc\"");
		let gson = conf_gson();
		let r: Conf = gson.from_json(&s(r#"{"big":"12345678901234","threadsCount":" 5","pluginOptions":[["a","1"],["b","2"]],"outputFormat":true}"#)).unwrap();
		assert_eq!(r.big, 12345678901234);
		assert_eq!(r.threads_count, 5);
		assert_eq!(r.output_format, s("true"));
		assert_eq!(r.plugin_options.len(), 2);
		let r: Conf = gson.from_json(&s(r#"{"big":1e3,"threadsCount":"1e2","withNull":["\ud800x"],"mode":"FALLBACK"}"#)).unwrap();
		assert_eq!(r.big, 1000);
		assert_eq!(r.threads_count, 100);
		assert_eq!(r.with_null, vec![Some(JStr::from_utf16(&[0xD800, 'x' as u16]))]);
		assert_eq!(r.mode, Mode::FALLBACK);
	}

	#[derive(Clone, Copy, PartialEq, Eq, Debug)]
	enum E2 {
		A,
		B,
	}
	impl JavaEnum for E2 {
		const VALUES: &'static [Self] = &[E2::A, E2::B];
		fn ordinal(self) -> usize {
			self as usize
		}
	}
	impl E2 {
		fn name(self) -> &'static str {
			if self == E2::A { "A" } else { "B" }
		}
	}
	crate::java_enum_jvalue!(E2, to_string: |e: E2| JStr::from(format!("lower-{}", e.name().to_lowercase())));

	#[test]
	fn enum_to_string_fallback() {
		// Gson 2.14 (G2.java enum_tostring / enum_unknown): name first, then toString(); else null.
		assert_eq!(E2::from_jvalue_nullable(JValue::Str(s("lower-b"))), Some(E2::B));
		assert_eq!(E2::from_jvalue_nullable(JValue::Str(s("A"))), Some(E2::A));
		assert_eq!(E2::from_jvalue_nullable(JValue::Str(s("zz"))), None);
		assert_eq!(E2::B.to_jvalue(), JValue::Enum("B"));
	}

	#[test]
	fn nested_pretty_containers() {
		// Gson: toJson(new Object[]{ new int[0], new HashMap<>(), singletonMap("k", asList(1, null)) })
		let v = JValue::List(vec![
			JValue::List(vec![]),
			JValue::Map(vec![]),
			JValue::Map(vec![(s("k"), JValue::List(vec![JValue::Int(1), JValue::Null]))]),
		]);
		let gson = GsonBuilder::new().set_pretty_printing().create();
		assert_eq!(gson.to_json_value(&v), s("[\n  [],\n  {},\n  {\n    \"k\": [\n      1,\n      null\n    ]\n  }\n]"));
	}
}
