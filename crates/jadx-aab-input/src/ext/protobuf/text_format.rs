// Ported from protobuf-java 3.25.3 com/google/protobuf/TextFormat.java (Printer.printToString, as AbstractMessage.toString) + TextFormatEscaper.java
//
// `TextFormat.printer()` (the `DEFAULT` printer: `escapeNonAscii = true`) over the schema-driven
// `Msg` of `message.rs` (PORTING.md resolved question 19n). `AbstractMessage.toString()` and
// `UnknownFieldSet.toString()` are `TextFormat.printer().printToString(..)`.
//
// - `printMessage`: `getAllFields()` (a `TreeMap` keyed by field number, so known fields in
//   field-number order; repeated fields with elements, singular fields with `hasField`) via
//   `Msg::present_fields`, then `printUnknownFields(getUnknownFields())`.
// - `printSingleField`: `name: value` + eol, message `name {` eol, indent, fields, outdent, `}` eol.
// - `printFieldValue`: signed ints decimal, `uint32` / `fixed32` / `uint64` / `fixed64` unsigned,
//   `Float/Double.toString`, enum value name (an unknown open-enum number reads back as
//   `findValueByNumberCreatingIfUnknown`'s `UNKNOWN_ENUM_VALUE_<EnumName>_<n>`), string `"` +
//   `escapeText(s)` + `"` (the decoded `String` re-encoded as UTF-8: a proto2 string with invalid
//   UTF-8 shows `\357\277\275`), bytes `"` + `escapeBytes` + `"`.
// - unknown fields per number: varints (unsigned), fixed32 `0x%08x`, fixed64 `0x%016x`,
//   length-delimited (`UnknownFieldSet.parseFrom` succeeds → `N: {` nested set `}`, else
//   `N: "<escapeBytes>"`), then groups `N {` … `}`.
// - `TextGenerator`: two spaces per indent level, written at the first `print` of a line.
//
// Not modelled: `google.protobuf.Any` expansion (`printAny`: no transcribed schema uses `Any`),
// extensions, map fields and known group fields (none occur), single-line mode
// (`shortDebugString`), `TypeRegistry`.
//
// Verified against protobuf-java-3.25.3.jar (generated aapt2-proto 9.2.1 / bundletool 1.18.3
// classes): `testdata/TextFormatGen.java` prints `toString()` for every case of
// `testdata/text_format_cases.txt` into `testdata/text_format_expected.txt`.

use jadx_java::java::fmt::{double_to_string, float_to_string};
use jadx_java::java::io::{get_bytes, Charset};
use jadx_java::java::JStr;

use super::message::{bytes_to_jstr, FieldDef, FieldType, Msg, UnknownFieldSet, Value};

/// `TextFormat.printer().printToString(message)` = `AbstractMessage.toString()` (the typed
/// wrappers' `to_jstring`).
pub fn print_to_string(message: &Msg) -> JStr {
	printer().print_to_string(message)
}

/// `TextFormat.Printer`.
#[derive(Clone, Copy, Debug)]
pub struct Printer {
	/// Whether to escape non-ASCII characters (`escapingNonAscii`); `true` for `printer()`.
	escape_non_ascii: bool,
}

/// `TextFormat.printer()`: `Printer.DEFAULT` (`escapeNonAscii = true`).
pub fn printer() -> Printer {
	Printer { escape_non_ascii: true }
}

impl Printer {
	/// `escapingNonAscii(boolean)`: a new printer with that setting.
	pub fn escaping_non_ascii(&self, escape_non_ascii: bool) -> Printer {
		Printer { escape_non_ascii }
	}

	/// `printToString(MessageOrBuilder)`.
	pub fn print_to_string(&self, message: &Msg) -> JStr {
		let mut generator = TextGenerator::new();
		self.print(message, &mut generator);
		JStr::from(generator.output)
	}

	/// `printToString(UnknownFieldSet)`.
	pub fn print_unknown_fields_to_string(&self, fields: &UnknownFieldSet) -> JStr {
		let mut generator = TextGenerator::new();
		print_unknown_fields(fields, &mut generator);
		JStr::from(generator.output)
	}

	/// `print(MessageOrBuilder, TextGenerator)` (`printAny` never applies: no `Any` schema).
	fn print(&self, message: &Msg, generator: &mut TextGenerator) {
		self.print_message(message, generator);
	}

	/// `printMessage`.
	fn print_message(&self, message: &Msg, generator: &mut TextGenerator) {
		for (field, values) in message.present_fields() {
			self.print_field(field, &values, generator);
		}
		print_unknown_fields(message.get_unknown_fields(), generator);
	}

	/// `printField`: one `printSingleField` per element of a repeated field.
	fn print_field(&self, field: &FieldDef, values: &[&Value], generator: &mut TextGenerator) {
		for value in values {
			self.print_single_field(field, value, generator);
		}
	}

	/// `printSingleField`.
	fn print_single_field(&self, field: &FieldDef, value: &Value, generator: &mut TextGenerator) {
		generator.print(field.name);
		let is_message = matches!(field.ty, FieldType::Message(_));
		if is_message {
			generator.print(" {");
			generator.eol();
			generator.indent();
		} else {
			generator.print(": ");
		}
		self.print_field_value(field, value, generator);
		if is_message {
			generator.outdent();
			generator.print("}");
		}
		generator.eol();
	}

	/// `printFieldValue`.
	fn print_field_value(&self, field: &FieldDef, value: &Value, generator: &mut TextGenerator) {
		match field.ty {
			FieldType::Int32 | FieldType::SInt32 | FieldType::SFixed32 => {
				generator.print(&value.as_i32().to_string());
			}
			FieldType::Int64 | FieldType::SInt64 | FieldType::SFixed64 => {
				generator.print(&value.as_i64().to_string());
			}
			FieldType::Bool => generator.print(if value.as_bool() { "true" } else { "false" }),
			FieldType::Float => generator.print(&float_to_string(value.as_f32())),
			FieldType::Double => generator.print(&double_to_string(value.as_f64())),
			FieldType::UInt32 | FieldType::Fixed32 => generator.print(&unsigned_int_to_string(value.as_i32())),
			FieldType::UInt64 | FieldType::Fixed64 => generator.print(&unsigned_long_to_string(value.as_i64())),
			FieldType::String => {
				// the field value is the decoded `String`
				let s = bytes_to_jstr(value.as_bytes());
				generator.print("\"");
				if self.escape_non_ascii {
					generator.print(&escape_text(&s));
				} else {
					generator.print(&escape_double_quotes_and_backslashes(&s.to_string_lossy()).replace('\n', "\\n"));
				}
				generator.print("\"");
			}
			FieldType::Bytes => {
				generator.print("\"");
				generator.print(&escape_bytes(value.as_bytes()));
				generator.print("\"");
			}
			FieldType::Enum(enum_def) => {
				let number = value.as_i32();
				match enum_def.find_value_by_number(number) {
					Some(name) => generator.print(name),
					// `EnumValueDescriptor(EnumDescriptor, Integer)` of `findValueByNumberCreatingIfUnknown`
					None => generator.print(&format!("UNKNOWN_ENUM_VALUE_{}_{}", enum_def.name, number)),
				}
			}
			FieldType::Message(_) => self.print(value.as_msg(), generator),
		}
	}
}

/// `printUnknownFields(UnknownFieldSet, TextGenerator)`.
fn print_unknown_fields(unknown_fields: &UnknownFieldSet, generator: &mut TextGenerator) {
	for (number, field) in unknown_fields.fields() {
		for &value in field.get_varint_list() {
			print_unknown_field_start(number, generator);
			generator.print(&unsigned_long_to_string(value));
			generator.eol();
		}
		for &value in field.get_fixed32_list() {
			print_unknown_field_start(number, generator);
			generator.print(&format!("0x{:08x}", value as u32));
			generator.eol();
		}
		for &value in field.get_fixed64_list() {
			print_unknown_field_start(number, generator);
			generator.print(&format!("0x{:016x}", value as u64));
			generator.eol();
		}
		for value in field.get_length_delimited_list() {
			print_unknown_field_start(number, generator);
			match UnknownFieldSet::parse_from_bytes(value) {
				Ok(message) => {
					generator.print("{");
					generator.eol();
					generator.indent();
					print_unknown_fields(&message, generator);
					generator.outdent();
					generator.print("}");
				}
				// `catch (InvalidProtocolBufferException e)`
				Err(_) => {
					generator.print("\"");
					generator.print(&escape_bytes(value));
					generator.print("\"");
				}
			}
			generator.eol();
		}
		for value in field.get_group_list() {
			generator.print(&number.to_string());
			generator.print(" {");
			generator.eol();
			generator.indent();
			print_unknown_fields(value, generator);
			generator.outdent();
			generator.print("}");
			generator.eol();
		}
	}
}

/// `printUnknownField`'s `String.valueOf(number)` + `": "`.
fn print_unknown_field_start(number: i32, generator: &mut TextGenerator) {
	generator.print(&number.to_string());
	generator.print(": ");
}

/// `TextFormat.unsignedToString(int)`.
fn unsigned_int_to_string(value: i32) -> String {
	(value as u32).to_string()
}

/// `TextFormat.unsignedToString(long)`.
fn unsigned_long_to_string(value: i64) -> String {
	(value as u64).to_string()
}

/// `TextFormat.escapeBytes(ByteString)` = `TextFormatEscaper.escapeBytes`: C-style escapes for
/// `\a \b \f \n \r \t \v \\ \' \"`, printable ASCII (0x20–0x7e) as is, every other byte as a
/// three-digit octal escape.
pub fn escape_bytes(input: &[u8]) -> String {
	let mut builder = String::with_capacity(input.len());
	for &b in input {
		match b {
			0x07 => builder.push_str("\\a"),
			0x08 => builder.push_str("\\b"),
			0x0c => builder.push_str("\\f"),
			b'\n' => builder.push_str("\\n"),
			b'\r' => builder.push_str("\\r"),
			b'\t' => builder.push_str("\\t"),
			0x0b => builder.push_str("\\v"),
			b'\\' => builder.push_str("\\\\"),
			b'\'' => builder.push_str("\\'"),
			b'"' => builder.push_str("\\\""),
			0x20..=0x7e => builder.push(b as char),
			_ => {
				builder.push('\\');
				builder.push((b'0' + ((b >> 6) & 3)) as char);
				builder.push((b'0' + ((b >> 3) & 7)) as char);
				builder.push((b'0' + (b & 7)) as char);
			}
		}
	}
	builder
}

/// `TextFormatEscaper.escapeText(String)` = `escapeBytes(ByteString.copyFromUtf8(input))`
/// (`String.getBytes(UTF_8)`: a lone surrogate becomes `?`).
pub fn escape_text(input: &JStr) -> String {
	let bytes: Vec<u8> = get_bytes(input, Charset::UTF_8).into_iter().map(|b| b as u8).collect();
	escape_bytes(&bytes)
}

/// `TextFormatEscaper.escapeDoubleQuotesAndBackslashes(String)`.
fn escape_double_quotes_and_backslashes(input: &str) -> String {
	input.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `TextFormat.TextGenerator` (multi-line mode).
struct TextGenerator {
	output: String,
	indent: String,
	at_start_of_line: bool,
}

impl TextGenerator {
	fn new() -> TextGenerator {
		TextGenerator { output: String::new(), indent: String::new(), at_start_of_line: false }
	}

	/// `indent()`: two more spaces for the following lines.
	fn indent(&mut self) {
		self.indent.push_str("  ");
	}

	/// `outdent()`; always matched by an `indent()` here.
	fn outdent(&mut self) {
		let length = self.indent.len();
		assert!(length != 0, "Outdent() without matching Indent().");
		self.indent.truncate(length - 2);
	}

	/// `print(CharSequence)`: the indent goes before the first text of a line.
	fn print(&mut self, text: &str) {
		if self.at_start_of_line {
			self.at_start_of_line = false;
			self.output.push_str(&self.indent);
		}
		self.output.push_str(text);
	}

	/// `eol()`.
	fn eol(&mut self) {
		self.output.push('\n');
		self.at_start_of_line = true;
	}
}

#[cfg(test)]
mod tests {
	use super::super::message::{EnumDef, FieldDef, FieldType, Msg, MsgDef, Syntax, UnknownFieldSet};
	use super::*;

	const fn field(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
		FieldDef { name, number, ty, repeated: false, oneof: None }
	}

	const fn repeated(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
		FieldDef { name, number, ty, repeated: true, oneof: None }
	}

	const fn oneof(name: &'static str, number: i32, ty: FieldType, index: usize) -> FieldDef {
		FieldDef { name, number, ty, repeated: false, oneof: Some(index) }
	}

	const fn proto3(name: &'static str, fields: &'static [FieldDef]) -> MsgDef {
		MsgDef { name, syntax: Syntax::Proto3, fields, oneofs: &[] }
	}

	const fn proto2(name: &'static str, fields: &'static [FieldDef]) -> MsgDef {
		MsgDef { name, syntax: Syntax::Proto2, fields, oneofs: &[] }
	}

	// aapt2-proto Resources.proto `Primitive` (complete)
	static NULL_TYPE: MsgDef = proto3("aapt.pb.Primitive.NullType", &[]);
	static EMPTY_TYPE: MsgDef = proto3("aapt.pb.Primitive.EmptyType", &[]);
	static PRIMITIVE: MsgDef = MsgDef {
		name: "aapt.pb.Primitive",
		syntax: Syntax::Proto3,
		fields: &[
			oneof("null_value", 1, FieldType::Message(&NULL_TYPE), 0),
			oneof("empty_value", 2, FieldType::Message(&EMPTY_TYPE), 0),
			oneof("float_value", 3, FieldType::Float, 0),
			oneof("dimension_value", 13, FieldType::UInt32, 0),
			oneof("fraction_value", 14, FieldType::UInt32, 0),
			oneof("int_decimal_value", 6, FieldType::Int32, 0),
			oneof("int_hexadecimal_value", 7, FieldType::UInt32, 0),
			oneof("boolean_value", 8, FieldType::Bool, 0),
			oneof("color_argb8_value", 9, FieldType::UInt32, 0),
			oneof("color_rgb8_value", 10, FieldType::UInt32, 0),
			oneof("color_argb4_value", 11, FieldType::UInt32, 0),
			oneof("color_rgb4_value", 12, FieldType::UInt32, 0),
			oneof("dimension_value_deprecated", 4, FieldType::Float, 0),
			oneof("fraction_value_deprecated", 5, FieldType::Float, 0),
		],
		oneofs: &["oneof_value"],
	};

	// bundletool config.proto `BundleConfig`: only the fields the cases use (the others stay
	// absent from the case inputs, so known/unknown agrees with the generated classes)
	static BUNDLE_TYPE: EnumDef =
		EnumDef { name: "BundleType", closed: false, values: &[("REGULAR", 0), ("APEX", 1), ("ASSET_ONLY", 2)] };
	static BUNDLETOOL: MsgDef = proto3("android.bundle.Bundletool", &[field("version", 2, FieldType::String)]);
	static SPARSE_ENCODING: EnumDef = EnumDef {
		name: "SparseEncoding",
		closed: false,
		values: &[("UNSPECIFIED", 0), ("VARIANT_FOR_SDK_32", 2), ("DISABLED", 3)],
	};
	static RESOURCE_TYPE_AND_NAME: MsgDef = proto3(
		"android.bundle.ResourceOptimizations.ResourceTypeAndName",
		&[field("type", 1, FieldType::String), field("name", 2, FieldType::String)],
	);
	static COLLAPSED_RESOURCE_NAMES: MsgDef = proto3(
		"android.bundle.ResourceOptimizations.CollapsedResourceNames",
		&[
			field("collapse_resource_names", 1, FieldType::Bool),
			repeated("no_collapse_resources", 2, FieldType::Message(&RESOURCE_TYPE_AND_NAME)),
			repeated("no_collapse_resource_types", 4, FieldType::String),
			field("deduplicate_resource_entries", 3, FieldType::Bool),
		],
	);
	static RESOURCE_OPTIMIZATIONS: MsgDef = proto3(
		"android.bundle.ResourceOptimizations",
		&[
			field("sparse_encoding", 1, FieldType::Enum(&SPARSE_ENCODING)),
			field("collapsed_resource_names", 2, FieldType::Message(&COLLAPSED_RESOURCE_NAMES)),
		],
	);
	static OPTIMIZATIONS: MsgDef = proto3(
		"android.bundle.Optimizations",
		&[field("resource_optimizations", 5, FieldType::Message(&RESOURCE_OPTIMIZATIONS))],
	);
	static ASSET_MODULE_COMPRESSION: EnumDef = EnumDef {
		name: "AssetModuleCompression",
		closed: false,
		values: &[("UNSPECIFIED", 0), ("UNCOMPRESSED", 1), ("COMPRESSED", 2)],
	};
	static APK_COMPRESSION_ALGORITHM: EnumDef = EnumDef {
		name: "ApkCompressionAlgorithm",
		closed: false,
		values: &[("DEFAULT_APK_COMPRESSION_ALGORITHM", 0), ("P7ZIP", 1)],
	};
	static COMPRESSION: MsgDef = proto3(
		"android.bundle.Compression",
		&[
			repeated("uncompressed_glob", 1, FieldType::String),
			field("install_time_asset_module_default_compression", 2, FieldType::Enum(&ASSET_MODULE_COMPRESSION)),
			field("apk_compression_algorithm", 3, FieldType::Enum(&APK_COMPRESSION_ALGORITHM)),
		],
	);
	static MASTER_RESOURCES: MsgDef = proto3(
		"android.bundle.MasterResources",
		&[repeated("resource_ids", 1, FieldType::Int32), repeated("resource_names", 2, FieldType::String)],
	);
	static LOCALES: MsgDef = proto3("android.bundle.Locales", &[field("inject_locale_config", 1, FieldType::Bool)]);
	static BUNDLE_CONFIG: MsgDef = proto3(
		"android.bundle.BundleConfig",
		&[
			field("bundletool", 1, FieldType::Message(&BUNDLETOOL)),
			field("optimizations", 2, FieldType::Message(&OPTIMIZATIONS)),
			field("compression", 3, FieldType::Message(&COMPRESSION)),
			field("master_resources", 4, FieldType::Message(&MASTER_RESOURCES)),
			field("type", 8, FieldType::Enum(&BUNDLE_TYPE)),
			field("locales", 9, FieldType::Message(&LOCALES)),
		],
	);

	// bundletool config.proto `UncompressDexFiles` (complete)
	static UNCOMPRESSED_DEX_TARGET_SDK: EnumDef = EnumDef {
		name: "UncompressedDexTargetSdk",
		closed: false,
		values: &[("UNSPECIFIED", 0), ("SDK_31", 1), ("SDK_33", 3)],
	};
	static UNCOMPRESS_DEX_FILES: MsgDef = proto3(
		"android.bundle.UncompressDexFiles",
		&[
			field("enabled", 1, FieldType::Bool),
			field("uncompressed_dex_target_sdk", 2, FieldType::Enum(&UNCOMPRESSED_DEX_TARGET_SDK)),
		],
	);

	// bundletool app_dependencies.proto (proto2, complete) + wrappers.proto `Int32Value`
	static INT32_VALUE: MsgDef = proto3("google.protobuf.Int32Value", &[field("value", 1, FieldType::Int32)]);
	static LIBRARY_DEPENDENCIES: MsgDef = proto2(
		"android.bundle.LibraryDependencies",
		&[field("library_index", 1, FieldType::Int32), repeated("library_dep_index", 2, FieldType::Int32)],
	);
	static MODULE_DEPENDENCIES: MsgDef = proto2(
		"android.bundle.ModuleDependencies",
		&[field("module_name", 1, FieldType::String), repeated("dependency_index", 2, FieldType::Int32)],
	);
	static DIGESTS: MsgDef = proto2("android.bundle.Library.Digests", &[field("sha256", 1, FieldType::Bytes)]);
	static MAVEN_LIBRARY: MsgDef = proto2(
		"android.bundle.MavenLibrary",
		&[
			field("group_id", 1, FieldType::String),
			field("artifact_id", 2, FieldType::String),
			field("packaging", 3, FieldType::String),
			field("classifier", 4, FieldType::String),
			field("version", 5, FieldType::String),
		],
	);
	static UNITY_LIBRARY: MsgDef = proto2(
		"android.bundle.UnityLibrary",
		&[field("package_name", 1, FieldType::String), field("version", 2, FieldType::String)],
	);
	static LIBRARY: MsgDef = MsgDef {
		name: "android.bundle.Library",
		syntax: Syntax::Proto2,
		fields: &[
			oneof("maven_library", 1, FieldType::Message(&MAVEN_LIBRARY), 0),
			oneof("unity_library", 4, FieldType::Message(&UNITY_LIBRARY), 0),
			field("digests", 2, FieldType::Message(&DIGESTS)),
			field("repo_index", 3, FieldType::Message(&INT32_VALUE)),
		],
		oneofs: &["library_oneof"],
	};
	static MAVEN_REPO: MsgDef = proto2("android.bundle.MavenRepo", &[field("url", 1, FieldType::String)]);
	static IVY_REPO: MsgDef = proto2("android.bundle.IvyRepo", &[field("url", 1, FieldType::String)]);
	static UNITY_REPO: MsgDef = proto2("android.bundle.UnityRepo", &[field("url", 1, FieldType::String)]);
	static REPOSITORY: MsgDef = MsgDef {
		name: "android.bundle.Repository",
		syntax: Syntax::Proto2,
		fields: &[
			oneof("maven_repo", 1, FieldType::Message(&MAVEN_REPO), 0),
			oneof("ivy_repo", 2, FieldType::Message(&IVY_REPO), 0),
			oneof("unity_repo", 3, FieldType::Message(&UNITY_REPO), 0),
		],
		oneofs: &["repo_oneof"],
	};
	static APP_DEPENDENCIES: MsgDef = proto2(
		"android.bundle.AppDependencies",
		&[
			repeated("library", 1, FieldType::Message(&LIBRARY)),
			repeated("library_dependencies", 2, FieldType::Message(&LIBRARY_DEPENDENCIES)),
			repeated("module_dependencies", 3, FieldType::Message(&MODULE_DEPENDENCIES)),
			repeated("repositories", 4, FieldType::Message(&REPOSITORY)),
		],
	);

	fn def_for(type_name: &str) -> &'static MsgDef {
		match type_name {
			"Primitive" => &PRIMITIVE,
			"BundleConfig" => &BUNDLE_CONFIG,
			"AppDependencies" => &APP_DEPENDENCIES,
			"UncompressDexFiles" => &UNCOMPRESS_DEX_FILES,
			_ => panic!("unknown case type {}", type_name),
		}
	}

	/// `XX` hex bytes separated by spaces, `XX*N` = byte repeated N times (as `TextFormatGen.hex`).
	fn hex(h: &str) -> Vec<u8> {
		let mut out = Vec::new();
		for t in h.split(' ').filter(|t| !t.is_empty()) {
			let mut p = t.split('*');
			let b = u8::from_str_radix(p.next().unwrap(), 16).unwrap();
			let n: usize = p.next().map(|n| n.parse().unwrap()).unwrap_or(1);
			out.extend(std::iter::repeat(b).take(n));
		}
		out
	}

	/// `TextFormatGen`'s line escaping of the printed text.
	fn escape_line(s: &str) -> String {
		s.replace('\\', "\\\\").replace('\n', "\\n")
	}

	/// Cases (`<type>|<bytes>`) and the `toString()` of the generated 3.25.3 classes
	/// (`testdata/TextFormatGen.java`), one expected line per case.
	#[test]
	fn print_to_string_matches_protobuf_java() {
		const CASES: &str = include_str!("testdata/text_format_cases.txt");
		const EXPECTED: &str = include_str!("testdata/text_format_expected.txt");
		let cases: Vec<&str> = CASES.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
		let expected: Vec<&str> = EXPECTED.strip_suffix('\n').unwrap_or(EXPECTED).split('\n').collect();
		assert_eq!(cases.len(), expected.len(), "case / expected line count");
		let mut failures = Vec::new();
		for (case, want) in cases.iter().zip(expected.iter()) {
			let (type_name, bytes) = case.split_once('|').unwrap_or((case, ""));
			let msg = match Msg::parse_from_bytes(def_for(type_name.trim()), &hex(bytes)) {
				Ok(m) => m,
				Err(e) => panic!("{}: parse failed: {:?}", case, e),
			};
			let got = escape_line(&printer().print_to_string(&msg).to_string_lossy());
			if got != *want {
				failures.push(format!("{}\n  want: {}\n  got:  {}", case, want, got));
			}
		}
		assert!(failures.is_empty(), "{} mismatches:\n{}", failures.len(), failures.join("\n"));
	}

	#[test]
	fn escape_bytes_all_byte_values() {
		let all: Vec<u8> = (0..=255u8).collect();
		let s = escape_bytes(&all);
		assert!(s.starts_with("\\000\\001\\002\\003\\004\\005\\006\\a\\b\\t\\n\\v\\f\\r\\016"));
		assert!(s.contains(" !\\\"#$%&\\'()"));
		assert!(s.contains("[\\\\]^_`"));
		assert!(s.contains("}~\\177\\200"));
		assert!(s.ends_with("\\376\\377"));
	}

	#[test]
	fn escape_text_encodes_utf8() {
		assert_eq!(escape_text(&JStr::from("\u{e9}\u{1F600}")), "\\303\\251\\360\\237\\230\\200");
		// lone surrogate → `?` (String.getBytes(UTF_8))
		assert_eq!(escape_text(&JStr::from_utf16(&[0x41, 0xD800, 0x42])), "A?B");
	}

	/// `TextFormat.printer().escapingNonAscii(false)` (checked with jshell on 3.25.3).
	#[test]
	fn non_ascii_unescaped_printer() {
		let msg = Msg::parse_from_bytes(&BUNDLE_CONFIG, &hex("0a 0b 12 09 c3 a9 22 0a 5c 27 01 41 42")).unwrap();
		assert_eq!(
			printer().escaping_non_ascii(false).print_to_string(&msg).to_string_lossy(),
			"bundletool {\n  version: \"\u{e9}\\\"\\n\\\\'\u{1}AB\"\n}\n"
		);
	}

	/// `UnknownFieldSet.toString()`.
	#[test]
	fn unknown_field_set_to_string() {
		let set = UnknownFieldSet::parse_from_bytes(&hex("08 01 15 02 00 00 00 1a 02 68 69")).unwrap();
		assert_eq!(
			printer().print_unknown_fields_to_string(&set).to_string_lossy(),
			"1: 1\n2: 0x00000002\n3: {\n  13: 105\n}\n"
		);
		assert_eq!(printer().print_unknown_fields_to_string(&UnknownFieldSet::new()).to_string_lossy(), "");
	}
}
