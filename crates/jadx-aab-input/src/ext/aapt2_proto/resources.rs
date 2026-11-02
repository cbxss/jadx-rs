// Ported from aapt2-proto 9.2.1-15009934 Resources.proto (com/android/aapt/Resources.java)
//
// `com.android.aapt.Resources` (`aapt.pb`, proto3; PORTING.md resolved question 19n): every message
// and enum of `Resources.proto` (verbatim copy in `proto/Resources.proto`) transcribed into the
// static `MsgDef` / `EnumDef` tables of the schema-driven `protobuf` subset, plus one typed wrapper
// per message with the generated getters. Names concatenate the Java nested class names
// (`Resources.Style.Entry` -> `StyleEntry`, `Resources.Plural.Arity` -> `PluralArity`,
// `Resources.Item.ValueCase` -> `ItemValueCase`); `Resources.String` is `String_`. Fields are in
// declaration order (`Primitive.dimension_value = 13` precedes `int_decimal_value = 6`), as in the
// compiled descriptor (`testdata/resources_descriptor.txt`, printed from the 9.2.1 classes);
// TextFormat sorts by number.
//
// Getters follow the generated code: scalar `get_x()`, string `get_x()` + `get_x_bytes()`, enum
// `get_x_value()` + `get_x()` (a number with no constant -> `UNRECOGNIZED`), message `get_x()` (the
// default instance when unset) + `has_x()`, oneof members also `has_x()`, repeated
// `get_x_list()` / `get_x_count()` / `get_x(index)` (enum: also `get_x_value_list()` /
// `get_x_value(index)`), oneof `get_<oneof>_case()`. Enums follow the generated
// `ProtocolMessageEnum` (declared constants + `UNRECOGNIZED`), oneof cases the generated
// `<Oneof>Case` enums (members in declaration order + `<ONEOF>_NOT_SET`).
//
// The tables, wrappers and the test dumpers are generated mechanically from the descriptor dump;
// edit them together.

use std::fmt;

use jadx_java::java::exceptions::{ILLEGAL_ARGUMENT_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION};
use jadx_java::java::io::InputStream;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JResult, JStr};
use jadx_java::jthrow;

use super::configuration::{Configuration, CONFIGURATION};
use crate::ext::protobuf::message::{EnumDef, FieldDef, FieldType, Msg, MsgDef, Syntax};
use crate::ext::protobuf::text_format;

/// Java canonical name prefix of the nested classes (`Enum.valueOf` error text).
const CANONICAL_PREFIX: &str = "com.android.aapt.Resources.";

macro_rules! proto_enum {
	(
		$(#[$meta:meta])*
		$name:ident, $def:ident, $simple:literal, $java:literal,
		[$(($variant:ident, $cname:literal, $vconst:ident, $num:literal)),* $(,)?]
	) => {
		/// Descriptor of the enum (`getDescriptor()`); open (proto3).
		pub static $def: EnumDef = EnumDef {
			name: $simple,
			closed: false,
			values: &[$(($cname, $num)),*],
		};

		$(#[$meta])*
		#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
		pub enum $name {
			$($variant,)*
			/// `UNRECOGNIZED`: a number with no declared constant.
			Unrecognized,
		}

		impl $name {
			$(
				#[doc = concat!("`", $cname, "_VALUE`.")]
				pub const $vconst: i32 = $num;
			)*

			/// `values()`: the declared constants, then `UNRECOGNIZED`.
			pub fn values() -> &'static [$name] {
				<$name as JavaEnum>::VALUES
			}

			/// `name()`.
			pub fn name(self) -> &'static str {
				match self {
					$($name::$variant => $cname,)*
					$name::Unrecognized => "UNRECOGNIZED",
				}
			}

			/// `ordinal()`.
			pub fn ordinal(self) -> i32 {
				<$name as JavaEnum>::ordinal(self) as i32
			}

			/// `getNumber()`: unwinds `IllegalArgumentException` for `UNRECOGNIZED`.
			pub fn get_number(self) -> i32 {
				match self {
					$($name::$variant => $num,)*
					$name::Unrecognized => {
						jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Can't get the number of an unknown enum value.")
					}
				}
			}

			/// `forNumber(int)` (also the deprecated `valueOf(int)`): `None` = `null`.
			pub fn for_number(value: i32) -> Option<$name> {
				match value {
					$($num => Some($name::$variant),)*
					_ => None,
				}
			}

			/// `valueOf(String)` (`Enum.valueOf`): unwinds `IllegalArgumentException("No enum
			/// constant <canonical name>.<name>")` for an unknown name.
			pub fn value_of(name: &str) -> $name {
				match <$name as JavaEnum>::VALUES.iter().find(|e| e.name() == name) {
					Some(e) => *e,
					None => jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant {}{}.{}", CANONICAL_PREFIX, $java, name),
				}
			}

			/// `getDescriptor()`.
			pub fn get_descriptor() -> &'static EnumDef {
				&$def
			}
		}

		impl JavaEnum for $name {
			const VALUES: &'static [$name] = &[$($name::$variant,)* $name::Unrecognized];
			fn ordinal(self) -> usize {
				<$name as JavaEnum>::VALUES.iter().position(|e| *e == self).unwrap()
			}
		}

		/// `Enum.toString()` = `name()`.
		impl fmt::Display for $name {
			fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
				f.write_str(self.name())
			}
		}
	};
}

macro_rules! oneof_case {
	(
		$(#[$meta:meta])*
		$name:ident, $java:literal,
		[$(($variant:ident, $cname:literal, $num:literal)),* $(,)?],
		($not_set:ident, $not_set_name:literal)
	) => {
		$(#[$meta])*
		#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
		pub enum $name {
			$($variant,)*
			$not_set,
		}

		impl $name {
			/// `values()`: the members in declaration order, then the `*_NOT_SET` constant.
			pub fn values() -> &'static [$name] {
				<$name as JavaEnum>::VALUES
			}

			/// `name()`.
			pub fn name(self) -> &'static str {
				match self {
					$($name::$variant => $cname,)*
					$name::$not_set => $not_set_name,
				}
			}

			/// `ordinal()`.
			pub fn ordinal(self) -> i32 {
				<$name as JavaEnum>::ordinal(self) as i32
			}

			/// `getNumber()`: the member's field number, `0` for `*_NOT_SET`.
			pub fn get_number(self) -> i32 {
				match self {
					$($name::$variant => $num,)*
					$name::$not_set => 0,
				}
			}

			/// `forNumber(int)` (also the deprecated `valueOf(int)`): `None` = `null`.
			pub fn for_number(value: i32) -> Option<$name> {
				match value {
					$($num => Some($name::$variant),)*
					0 => Some($name::$not_set),
					_ => None,
				}
			}

			/// `valueOf(String)` (`Enum.valueOf`).
			pub fn value_of(name: &str) -> $name {
				match <$name as JavaEnum>::VALUES.iter().find(|e| e.name() == name) {
					Some(e) => *e,
					None => jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant {}{}.{}", CANONICAL_PREFIX, $java, name),
				}
			}
		}

		impl JavaEnum for $name {
			const VALUES: &'static [$name] = &[$($name::$variant,)* $name::$not_set];
			fn ordinal(self) -> usize {
				<$name as JavaEnum>::VALUES.iter().position(|e| *e == self).unwrap()
			}
		}

		/// `Enum.toString()` = `name()`.
		impl fmt::Display for $name {
			fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
				f.write_str(self.name())
			}
		}
	};
}

/// The members every generated message class shares.
macro_rules! message_common {
	($name:ident, $def:ident) => {
		impl $name {
			/// Wraps a parsed message of this type (a `getX()` of a containing message).
			pub fn from_msg(msg: Msg) -> $name {
				assert!(
					std::ptr::eq(msg.def(), &$def),
					"protobuf: {} is not {}",
					msg.def().name,
					$def.name
				);
				$name { msg }
			}

			/// The underlying schema-driven message.
			pub fn msg(&self) -> &Msg {
				&self.msg
			}

			/// `getDescriptor()`.
			pub fn get_descriptor() -> &'static MsgDef {
				&$def
			}

			/// `getDefaultInstance()`.
			pub fn get_default_instance() -> $name {
				$name { msg: Msg::default_instance(&$def) }
			}

			/// `parseFrom(byte[])`.
			pub fn parse_from_bytes(data: &[u8]) -> JResult<$name> {
				Ok($name { msg: Msg::parse_from_bytes(&$def, data)? })
			}

			/// `parseFrom(InputStream)`.
			pub fn parse_from_input_stream(input: &mut dyn InputStream) -> JResult<$name> {
				Ok($name { msg: Msg::parse_from_input_stream(&$def, input)? })
			}

			/// `toString()` = `TextFormat.printer().printToString(this)`.
			pub fn to_jstring(&self) -> JStr {
				text_format::print_to_string(&self.msg)
			}

			/// `getSerializedSize()`.
			pub fn get_serialized_size(&self) -> i32 {
				self.msg.get_serialized_size()
			}
		}

		impl From<Msg> for $name {
			fn from(msg: Msg) -> $name {
				$name::from_msg(msg)
			}
		}
	};
}

/// `List<Integer>.get(index)` bounds check of a repeated enum field (`Collections.emptyList()`
/// while empty, else `ArrayList`; verified on 3.25.3).
fn check_enum_list_index(size: i32, index: i32) {
	if index < 0 || index >= size {
		if size == 0 {
			jthrow!(INDEX_OUT_OF_BOUNDS_EXCEPTION, "Index: {}", index);
		}
		jthrow!(INDEX_OUT_OF_BOUNDS_EXCEPTION, "Index {} out of bounds for length {}", index, size);
	}
}

const fn field(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: None }
}

const fn repeated(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: true, oneof: None }
}

const fn member(name: &'static str, number: i32, ty: FieldType, oneof: usize) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: Some(oneof) }
}

// ---------------------------------------------------------------------------------------------
// Enums

proto_enum!(
	/// `Resources.Visibility.Level`.
	VisibilityLevel, VISIBILITY_LEVEL_ENUM, "Level", "Visibility.Level", [
	(Unknown, "UNKNOWN", UNKNOWN_VALUE, 0),
	(Private, "PRIVATE", PRIVATE_VALUE, 1),
	(Public, "PUBLIC", PUBLIC_VALUE, 2),
]);

proto_enum!(
	/// `Resources.OverlayableItem.Policy`.
	OverlayableItemPolicy, OVERLAYABLE_ITEM_POLICY_ENUM, "Policy", "OverlayableItem.Policy", [
	(None, "NONE", NONE_VALUE, 0),
	(Public, "PUBLIC", PUBLIC_VALUE, 1),
	(System, "SYSTEM", SYSTEM_VALUE, 2),
	(Vendor, "VENDOR", VENDOR_VALUE, 3),
	(Product, "PRODUCT", PRODUCT_VALUE, 4),
	(Signature, "SIGNATURE", SIGNATURE_VALUE, 5),
	(Odm, "ODM", ODM_VALUE, 6),
	(Oem, "OEM", OEM_VALUE, 7),
	(Actor, "ACTOR", ACTOR_VALUE, 8),
	(ConfigSignature, "CONFIG_SIGNATURE", CONFIG_SIGNATURE_VALUE, 9),
]);

proto_enum!(
	/// `Resources.Reference.Type`.
	ReferenceType, REFERENCE_TYPE_ENUM, "Type", "Reference.Type", [
	(Reference, "REFERENCE", REFERENCE_VALUE, 0),
	(Attribute, "ATTRIBUTE", ATTRIBUTE_VALUE, 1),
]);

proto_enum!(
	/// `Resources.FileReference.Type`.
	FileReferenceType, FILE_REFERENCE_TYPE_ENUM, "Type", "FileReference.Type", [
	(Unknown, "UNKNOWN", UNKNOWN_VALUE, 0),
	(Png, "PNG", PNG_VALUE, 1),
	(BinaryXml, "BINARY_XML", BINARY_XML_VALUE, 2),
	(ProtoXml, "PROTO_XML", PROTO_XML_VALUE, 3),
]);

proto_enum!(
	/// `Resources.Attribute.FormatFlags`.
	AttributeFormatFlags, ATTRIBUTE_FORMAT_FLAGS_ENUM, "FormatFlags", "Attribute.FormatFlags", [
	(None, "NONE", NONE_VALUE, 0),
	(Any, "ANY", ANY_VALUE, 65535),
	(Reference, "REFERENCE", REFERENCE_VALUE, 1),
	(String, "STRING", STRING_VALUE, 2),
	(Integer, "INTEGER", INTEGER_VALUE, 4),
	(Boolean, "BOOLEAN", BOOLEAN_VALUE, 8),
	(Color, "COLOR", COLOR_VALUE, 16),
	(Float, "FLOAT", FLOAT_VALUE, 32),
	(Dimension, "DIMENSION", DIMENSION_VALUE, 64),
	(Fraction, "FRACTION", FRACTION_VALUE, 128),
	(Enum, "ENUM", ENUM_VALUE, 65536),
	(Flags, "FLAGS", FLAGS_VALUE, 131072),
]);

proto_enum!(
	/// `Resources.Plural.Arity`.
	PluralArity, PLURAL_ARITY_ENUM, "Arity", "Plural.Arity", [
	(Zero, "ZERO", ZERO_VALUE, 0),
	(One, "ONE", ONE_VALUE, 1),
	(Two, "TWO", TWO_VALUE, 2),
	(Few, "FEW", FEW_VALUE, 3),
	(Many, "MANY", MANY_VALUE, 4),
	(Other, "OTHER", OTHER_VALUE, 5),
]);

// ---------------------------------------------------------------------------------------------
// Oneof cases

oneof_case!(
	/// `Resources.Value.ValueCase`.
	ValueValueCase, "Value.ValueCase", [
	(Item, "ITEM", 4),
	(CompoundValue, "COMPOUND_VALUE", 5),
], (ValueNotSet, "VALUE_NOT_SET"));

oneof_case!(
	/// `Resources.Item.ValueCase`.
	ItemValueCase, "Item.ValueCase", [
	(Ref, "REF", 1),
	(Str, "STR", 2),
	(RawStr, "RAW_STR", 3),
	(StyledStr, "STYLED_STR", 4),
	(File, "FILE", 5),
	(Id, "ID", 6),
	(Prim, "PRIM", 7),
], (ValueNotSet, "VALUE_NOT_SET"));

oneof_case!(
	/// `Resources.CompoundValue.ValueCase`.
	CompoundValueValueCase, "CompoundValue.ValueCase", [
	(Attr, "ATTR", 1),
	(Style, "STYLE", 2),
	(Styleable, "STYLEABLE", 3),
	(Array, "ARRAY", 4),
	(Plural, "PLURAL", 5),
	(Macro, "MACRO", 6),
], (ValueNotSet, "VALUE_NOT_SET"));

oneof_case!(
	/// `Resources.Primitive.OneofValueCase`.
	PrimitiveOneofValueCase, "Primitive.OneofValueCase", [
	(NullValue, "NULL_VALUE", 1),
	(EmptyValue, "EMPTY_VALUE", 2),
	(FloatValue, "FLOAT_VALUE", 3),
	(DimensionValue, "DIMENSION_VALUE", 13),
	(FractionValue, "FRACTION_VALUE", 14),
	(IntDecimalValue, "INT_DECIMAL_VALUE", 6),
	(IntHexadecimalValue, "INT_HEXADECIMAL_VALUE", 7),
	(BooleanValue, "BOOLEAN_VALUE", 8),
	(ColorArgb8Value, "COLOR_ARGB8_VALUE", 9),
	(ColorRgb8Value, "COLOR_RGB8_VALUE", 10),
	(ColorArgb4Value, "COLOR_ARGB4_VALUE", 11),
	(ColorRgb4Value, "COLOR_RGB4_VALUE", 12),
	(DimensionValueDeprecated, "DIMENSION_VALUE_DEPRECATED", 4),
	(FractionValueDeprecated, "FRACTION_VALUE_DEPRECATED", 5),
], (OneofValueNotSet, "ONEOFVALUE_NOT_SET"));

oneof_case!(
	/// `Resources.XmlNode.NodeCase`.
	XmlNodeNodeCase, "XmlNode.NodeCase", [
	(Element, "ELEMENT", 1),
	(Text, "TEXT", 2),
], (NodeNotSet, "NODE_NOT_SET"));

// ---------------------------------------------------------------------------------------------
// Descriptors (fields in declaration order)

/// Descriptor of `aapt.pb.StringPool`.
pub static STRING_POOL: MsgDef = MsgDef {
	name: "aapt.pb.StringPool",
	syntax: Syntax::Proto3,
	fields: &[
		field("data", 1, FieldType::Bytes),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.SourcePosition`.
pub static SOURCE_POSITION: MsgDef = MsgDef {
	name: "aapt.pb.SourcePosition",
	syntax: Syntax::Proto3,
	fields: &[
		field("line_number", 1, FieldType::UInt32),
		field("column_number", 2, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Source`.
pub static SOURCE: MsgDef = MsgDef {
	name: "aapt.pb.Source",
	syntax: Syntax::Proto3,
	fields: &[
		field("path_idx", 1, FieldType::UInt32),
		field("position", 2, FieldType::Message(&SOURCE_POSITION)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.ToolFingerprint`.
pub static TOOL_FINGERPRINT: MsgDef = MsgDef {
	name: "aapt.pb.ToolFingerprint",
	syntax: Syntax::Proto3,
	fields: &[
		field("tool", 1, FieldType::String),
		field("version", 2, FieldType::String),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.DynamicRefTable`.
pub static DYNAMIC_REF_TABLE: MsgDef = MsgDef {
	name: "aapt.pb.DynamicRefTable",
	syntax: Syntax::Proto3,
	fields: &[
		field("package_id", 1, FieldType::Message(&PACKAGE_ID)),
		field("package_name", 2, FieldType::String),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.ResourceTable`.
pub static RESOURCE_TABLE: MsgDef = MsgDef {
	name: "aapt.pb.ResourceTable",
	syntax: Syntax::Proto3,
	fields: &[
		field("source_pool", 1, FieldType::Message(&STRING_POOL)),
		repeated("package", 2, FieldType::Message(&PACKAGE)),
		repeated("overlayable", 3, FieldType::Message(&OVERLAYABLE)),
		repeated("tool_fingerprint", 4, FieldType::Message(&TOOL_FINGERPRINT)),
		repeated("dynamic_ref_table", 5, FieldType::Message(&DYNAMIC_REF_TABLE)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.PackageId`.
pub static PACKAGE_ID: MsgDef = MsgDef {
	name: "aapt.pb.PackageId",
	syntax: Syntax::Proto3,
	fields: &[
		field("id", 1, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Package`.
pub static PACKAGE: MsgDef = MsgDef {
	name: "aapt.pb.Package",
	syntax: Syntax::Proto3,
	fields: &[
		field("package_id", 1, FieldType::Message(&PACKAGE_ID)),
		field("package_name", 2, FieldType::String),
		repeated("type", 3, FieldType::Message(&TYPE)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.TypeId`.
pub static TYPE_ID: MsgDef = MsgDef {
	name: "aapt.pb.TypeId",
	syntax: Syntax::Proto3,
	fields: &[
		field("id", 1, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Type`.
pub static TYPE: MsgDef = MsgDef {
	name: "aapt.pb.Type",
	syntax: Syntax::Proto3,
	fields: &[
		field("type_id", 1, FieldType::Message(&TYPE_ID)),
		field("name", 2, FieldType::String),
		repeated("entry", 3, FieldType::Message(&ENTRY)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Visibility`.
pub static VISIBILITY: MsgDef = MsgDef {
	name: "aapt.pb.Visibility",
	syntax: Syntax::Proto3,
	fields: &[
		field("level", 1, FieldType::Enum(&VISIBILITY_LEVEL_ENUM)),
		field("source", 2, FieldType::Message(&SOURCE)),
		field("comment", 3, FieldType::String),
		field("staged_api", 4, FieldType::Bool),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.AllowNew`.
pub static ALLOW_NEW: MsgDef = MsgDef {
	name: "aapt.pb.AllowNew",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Overlayable`.
pub static OVERLAYABLE: MsgDef = MsgDef {
	name: "aapt.pb.Overlayable",
	syntax: Syntax::Proto3,
	fields: &[
		field("name", 1, FieldType::String),
		field("source", 2, FieldType::Message(&SOURCE)),
		field("actor", 3, FieldType::String),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.OverlayableItem`.
pub static OVERLAYABLE_ITEM: MsgDef = MsgDef {
	name: "aapt.pb.OverlayableItem",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
		repeated("policy", 3, FieldType::Enum(&OVERLAYABLE_ITEM_POLICY_ENUM)),
		field("overlayable_idx", 4, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.StagedId`.
pub static STAGED_ID: MsgDef = MsgDef {
	name: "aapt.pb.StagedId",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("staged_id", 2, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.EntryId`.
pub static ENTRY_ID: MsgDef = MsgDef {
	name: "aapt.pb.EntryId",
	syntax: Syntax::Proto3,
	fields: &[
		field("id", 1, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Entry`.
pub static ENTRY: MsgDef = MsgDef {
	name: "aapt.pb.Entry",
	syntax: Syntax::Proto3,
	fields: &[
		field("entry_id", 1, FieldType::Message(&ENTRY_ID)),
		field("name", 2, FieldType::String),
		field("visibility", 3, FieldType::Message(&VISIBILITY)),
		field("allow_new", 4, FieldType::Message(&ALLOW_NEW)),
		field("overlayable_item", 5, FieldType::Message(&OVERLAYABLE_ITEM)),
		repeated("config_value", 6, FieldType::Message(&CONFIG_VALUE)),
		field("staged_id", 7, FieldType::Message(&STAGED_ID)),
		repeated("flag_disabled_config_value", 8, FieldType::Message(&CONFIG_VALUE)),
		repeated("readwrite_flag_config_value", 9, FieldType::Message(&CONFIG_VALUE)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.ConfigValue`.
pub static CONFIG_VALUE: MsgDef = MsgDef {
	name: "aapt.pb.ConfigValue",
	syntax: Syntax::Proto3,
	fields: &[
		field("config", 1, FieldType::Message(&CONFIGURATION)),
		field("value", 2, FieldType::Message(&VALUE)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Value`.
pub static VALUE: MsgDef = MsgDef {
	name: "aapt.pb.Value",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
		field("weak", 3, FieldType::Bool),
		member("item", 4, FieldType::Message(&ITEM), 0),
		member("compound_value", 5, FieldType::Message(&COMPOUND_VALUE), 0),
	],
	oneofs: &["value"],
};

/// Descriptor of `aapt.pb.Item`.
pub static ITEM: MsgDef = MsgDef {
	name: "aapt.pb.Item",
	syntax: Syntax::Proto3,
	fields: &[
		member("ref", 1, FieldType::Message(&REFERENCE), 0),
		member("str", 2, FieldType::Message(&STRING), 0),
		member("raw_str", 3, FieldType::Message(&RAW_STRING), 0),
		member("styled_str", 4, FieldType::Message(&STYLED_STRING), 0),
		member("file", 5, FieldType::Message(&FILE_REFERENCE), 0),
		member("id", 6, FieldType::Message(&ID), 0),
		member("prim", 7, FieldType::Message(&PRIMITIVE), 0),
		field("flag_status", 8, FieldType::UInt32),
		field("flag_negated", 9, FieldType::Bool),
		field("flag_name", 10, FieldType::String),
	],
	oneofs: &["value"],
};

/// Descriptor of `aapt.pb.CompoundValue`.
pub static COMPOUND_VALUE: MsgDef = MsgDef {
	name: "aapt.pb.CompoundValue",
	syntax: Syntax::Proto3,
	fields: &[
		member("attr", 1, FieldType::Message(&ATTRIBUTE), 0),
		member("style", 2, FieldType::Message(&STYLE), 0),
		member("styleable", 3, FieldType::Message(&STYLEABLE), 0),
		member("array", 4, FieldType::Message(&ARRAY), 0),
		member("plural", 5, FieldType::Message(&PLURAL), 0),
		member("macro", 6, FieldType::Message(&MACRO_BODY), 0),
		field("flag_status", 7, FieldType::UInt32),
		field("flag_negated", 8, FieldType::Bool),
		field("flag_name", 9, FieldType::String),
	],
	oneofs: &["value"],
};

/// Descriptor of `aapt.pb.Boolean`.
pub static BOOLEAN: MsgDef = MsgDef {
	name: "aapt.pb.Boolean",
	syntax: Syntax::Proto3,
	fields: &[
		field("value", 1, FieldType::Bool),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Reference`.
pub static REFERENCE: MsgDef = MsgDef {
	name: "aapt.pb.Reference",
	syntax: Syntax::Proto3,
	fields: &[
		field("type", 1, FieldType::Enum(&REFERENCE_TYPE_ENUM)),
		field("id", 2, FieldType::UInt32),
		field("name", 3, FieldType::String),
		field("private", 4, FieldType::Bool),
		field("is_dynamic", 5, FieldType::Message(&BOOLEAN)),
		field("type_flags", 6, FieldType::UInt32),
		field("allow_raw", 7, FieldType::Bool),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Id`.
pub static ID: MsgDef = MsgDef {
	name: "aapt.pb.Id",
	syntax: Syntax::Proto3,
	fields: &[],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.String`.
pub static STRING: MsgDef = MsgDef {
	name: "aapt.pb.String",
	syntax: Syntax::Proto3,
	fields: &[
		field("value", 1, FieldType::String),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.RawString`.
pub static RAW_STRING: MsgDef = MsgDef {
	name: "aapt.pb.RawString",
	syntax: Syntax::Proto3,
	fields: &[
		field("value", 1, FieldType::String),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.StyledString`.
pub static STYLED_STRING: MsgDef = MsgDef {
	name: "aapt.pb.StyledString",
	syntax: Syntax::Proto3,
	fields: &[
		field("value", 1, FieldType::String),
		repeated("span", 2, FieldType::Message(&STYLED_STRING_SPAN)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.StyledString.Span`.
pub static STYLED_STRING_SPAN: MsgDef = MsgDef {
	name: "aapt.pb.StyledString.Span",
	syntax: Syntax::Proto3,
	fields: &[
		field("tag", 1, FieldType::String),
		field("first_char", 2, FieldType::UInt32),
		field("last_char", 3, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.FileReference`.
pub static FILE_REFERENCE: MsgDef = MsgDef {
	name: "aapt.pb.FileReference",
	syntax: Syntax::Proto3,
	fields: &[
		field("path", 1, FieldType::String),
		field("type", 2, FieldType::Enum(&FILE_REFERENCE_TYPE_ENUM)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Primitive`.
pub static PRIMITIVE: MsgDef = MsgDef {
	name: "aapt.pb.Primitive",
	syntax: Syntax::Proto3,
	fields: &[
		member("null_value", 1, FieldType::Message(&PRIMITIVE_NULL_TYPE), 0),
		member("empty_value", 2, FieldType::Message(&PRIMITIVE_EMPTY_TYPE), 0),
		member("float_value", 3, FieldType::Float, 0),
		member("dimension_value", 13, FieldType::UInt32, 0),
		member("fraction_value", 14, FieldType::UInt32, 0),
		member("int_decimal_value", 6, FieldType::Int32, 0),
		member("int_hexadecimal_value", 7, FieldType::UInt32, 0),
		member("boolean_value", 8, FieldType::Bool, 0),
		member("color_argb8_value", 9, FieldType::UInt32, 0),
		member("color_rgb8_value", 10, FieldType::UInt32, 0),
		member("color_argb4_value", 11, FieldType::UInt32, 0),
		member("color_rgb4_value", 12, FieldType::UInt32, 0),
		member("dimension_value_deprecated", 4, FieldType::Float, 0),
		member("fraction_value_deprecated", 5, FieldType::Float, 0),
	],
	oneofs: &["oneof_value"],
};

/// Descriptor of `aapt.pb.Primitive.NullType`.
pub static PRIMITIVE_NULL_TYPE: MsgDef = MsgDef {
	name: "aapt.pb.Primitive.NullType",
	syntax: Syntax::Proto3,
	fields: &[],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Primitive.EmptyType`.
pub static PRIMITIVE_EMPTY_TYPE: MsgDef = MsgDef {
	name: "aapt.pb.Primitive.EmptyType",
	syntax: Syntax::Proto3,
	fields: &[],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Attribute`.
pub static ATTRIBUTE: MsgDef = MsgDef {
	name: "aapt.pb.Attribute",
	syntax: Syntax::Proto3,
	fields: &[
		field("format_flags", 1, FieldType::UInt32),
		field("min_int", 2, FieldType::Int32),
		field("max_int", 3, FieldType::Int32),
		repeated("symbol", 4, FieldType::Message(&ATTRIBUTE_SYMBOL)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Attribute.Symbol`.
pub static ATTRIBUTE_SYMBOL: MsgDef = MsgDef {
	name: "aapt.pb.Attribute.Symbol",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
		field("name", 3, FieldType::Message(&REFERENCE)),
		field("value", 4, FieldType::UInt32),
		field("type", 5, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Style`.
pub static STYLE: MsgDef = MsgDef {
	name: "aapt.pb.Style",
	syntax: Syntax::Proto3,
	fields: &[
		field("parent", 1, FieldType::Message(&REFERENCE)),
		field("parent_source", 2, FieldType::Message(&SOURCE)),
		repeated("entry", 3, FieldType::Message(&STYLE_ENTRY)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Style.Entry`.
pub static STYLE_ENTRY: MsgDef = MsgDef {
	name: "aapt.pb.Style.Entry",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
		field("key", 3, FieldType::Message(&REFERENCE)),
		field("item", 4, FieldType::Message(&ITEM)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Styleable`.
pub static STYLEABLE: MsgDef = MsgDef {
	name: "aapt.pb.Styleable",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("entry", 1, FieldType::Message(&STYLEABLE_ENTRY)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Styleable.Entry`.
pub static STYLEABLE_ENTRY: MsgDef = MsgDef {
	name: "aapt.pb.Styleable.Entry",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
		field("attr", 3, FieldType::Message(&REFERENCE)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Array`.
pub static ARRAY: MsgDef = MsgDef {
	name: "aapt.pb.Array",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("element", 1, FieldType::Message(&ARRAY_ELEMENT)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Array.Element`.
pub static ARRAY_ELEMENT: MsgDef = MsgDef {
	name: "aapt.pb.Array.Element",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
		field("item", 3, FieldType::Message(&ITEM)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Plural`.
pub static PLURAL: MsgDef = MsgDef {
	name: "aapt.pb.Plural",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("entry", 1, FieldType::Message(&PLURAL_ENTRY)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.Plural.Entry`.
pub static PLURAL_ENTRY: MsgDef = MsgDef {
	name: "aapt.pb.Plural.Entry",
	syntax: Syntax::Proto3,
	fields: &[
		field("source", 1, FieldType::Message(&SOURCE)),
		field("comment", 2, FieldType::String),
		field("arity", 3, FieldType::Enum(&PLURAL_ARITY_ENUM)),
		field("item", 4, FieldType::Message(&ITEM)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.XmlNode`.
pub static XML_NODE: MsgDef = MsgDef {
	name: "aapt.pb.XmlNode",
	syntax: Syntax::Proto3,
	fields: &[
		member("element", 1, FieldType::Message(&XML_ELEMENT), 0),
		member("text", 2, FieldType::String, 0),
		field("source", 3, FieldType::Message(&SOURCE_POSITION)),
	],
	oneofs: &["node"],
};

/// Descriptor of `aapt.pb.XmlElement`.
pub static XML_ELEMENT: MsgDef = MsgDef {
	name: "aapt.pb.XmlElement",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("namespace_declaration", 1, FieldType::Message(&XML_NAMESPACE)),
		field("namespace_uri", 2, FieldType::String),
		field("name", 3, FieldType::String),
		repeated("attribute", 4, FieldType::Message(&XML_ATTRIBUTE)),
		repeated("child", 5, FieldType::Message(&XML_NODE)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.XmlNamespace`.
pub static XML_NAMESPACE: MsgDef = MsgDef {
	name: "aapt.pb.XmlNamespace",
	syntax: Syntax::Proto3,
	fields: &[
		field("prefix", 1, FieldType::String),
		field("uri", 2, FieldType::String),
		field("source", 3, FieldType::Message(&SOURCE_POSITION)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.XmlAttribute`.
pub static XML_ATTRIBUTE: MsgDef = MsgDef {
	name: "aapt.pb.XmlAttribute",
	syntax: Syntax::Proto3,
	fields: &[
		field("namespace_uri", 1, FieldType::String),
		field("name", 2, FieldType::String),
		field("value", 3, FieldType::String),
		field("source", 4, FieldType::Message(&SOURCE_POSITION)),
		field("resource_id", 5, FieldType::UInt32),
		field("compiled_item", 6, FieldType::Message(&ITEM)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.MacroBody`.
pub static MACRO_BODY: MsgDef = MsgDef {
	name: "aapt.pb.MacroBody",
	syntax: Syntax::Proto3,
	fields: &[
		field("raw_string", 1, FieldType::String),
		field("style_string", 2, FieldType::Message(&STYLE_STRING)),
		repeated("untranslatable_sections", 3, FieldType::Message(&UNTRANSLATABLE_SECTION)),
		repeated("namespace_stack", 4, FieldType::Message(&NAMESPACE_ALIAS)),
		field("source", 5, FieldType::Message(&SOURCE_POSITION)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.NamespaceAlias`.
pub static NAMESPACE_ALIAS: MsgDef = MsgDef {
	name: "aapt.pb.NamespaceAlias",
	syntax: Syntax::Proto3,
	fields: &[
		field("prefix", 1, FieldType::String),
		field("package_name", 2, FieldType::String),
		field("is_private", 3, FieldType::Bool),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.StyleString`.
pub static STYLE_STRING: MsgDef = MsgDef {
	name: "aapt.pb.StyleString",
	syntax: Syntax::Proto3,
	fields: &[
		field("str", 1, FieldType::String),
		repeated("spans", 2, FieldType::Message(&STYLE_STRING_SPAN)),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.StyleString.Span`.
pub static STYLE_STRING_SPAN: MsgDef = MsgDef {
	name: "aapt.pb.StyleString.Span",
	syntax: Syntax::Proto3,
	fields: &[
		field("name", 1, FieldType::String),
		field("start_index", 2, FieldType::UInt32),
		field("end_index", 3, FieldType::UInt32),
	],
	oneofs: &[],
};

/// Descriptor of `aapt.pb.UntranslatableSection`.
pub static UNTRANSLATABLE_SECTION: MsgDef = MsgDef {
	name: "aapt.pb.UntranslatableSection",
	syntax: Syntax::Proto3,
	fields: &[
		field("start_index", 1, FieldType::UInt64),
		field("end_index", 2, FieldType::UInt64),
	],
	oneofs: &[],
};

/// Every message of `Resources.proto`, nested ones after their parent (`Resources.getDescriptor()`
/// order).
pub static ALL_MESSAGES: &[&MsgDef] = &[&STRING_POOL, &SOURCE_POSITION, &SOURCE, &TOOL_FINGERPRINT, &DYNAMIC_REF_TABLE, &RESOURCE_TABLE, &PACKAGE_ID, &PACKAGE, &TYPE_ID, &TYPE, &VISIBILITY, &ALLOW_NEW, &OVERLAYABLE, &OVERLAYABLE_ITEM, &STAGED_ID, &ENTRY_ID, &ENTRY, &CONFIG_VALUE, &VALUE, &ITEM, &COMPOUND_VALUE, &BOOLEAN, &REFERENCE, &ID, &STRING, &RAW_STRING, &STYLED_STRING, &STYLED_STRING_SPAN, &FILE_REFERENCE, &PRIMITIVE, &PRIMITIVE_NULL_TYPE, &PRIMITIVE_EMPTY_TYPE, &ATTRIBUTE, &ATTRIBUTE_SYMBOL, &STYLE, &STYLE_ENTRY, &STYLEABLE, &STYLEABLE_ENTRY, &ARRAY, &ARRAY_ELEMENT, &PLURAL, &PLURAL_ENTRY, &XML_NODE, &XML_ELEMENT, &XML_NAMESPACE, &XML_ATTRIBUTE, &MACRO_BODY, &NAMESPACE_ALIAS, &STYLE_STRING, &STYLE_STRING_SPAN, &UNTRANSLATABLE_SECTION];

/// Every enum of `Resources.proto`.
pub static ALL_ENUMS: &[(&str, &EnumDef)] = &[("aapt.pb.Visibility.Level", &VISIBILITY_LEVEL_ENUM), ("aapt.pb.OverlayableItem.Policy", &OVERLAYABLE_ITEM_POLICY_ENUM), ("aapt.pb.Reference.Type", &REFERENCE_TYPE_ENUM), ("aapt.pb.FileReference.Type", &FILE_REFERENCE_TYPE_ENUM), ("aapt.pb.Attribute.FormatFlags", &ATTRIBUTE_FORMAT_FLAGS_ENUM), ("aapt.pb.Plural.Arity", &PLURAL_ARITY_ENUM)];

// ---------------------------------------------------------------------------------------------
// Messages

/// `com.android.aapt.Resources.StringPool` (`aapt.pb.StringPool`).
#[derive(Clone, Debug, PartialEq)]
pub struct StringPool {
	msg: Msg,
}

message_common!(StringPool, STRING_POOL);

impl StringPool {
	pub const DATA_FIELD_NUMBER: i32 = 1;

	pub fn get_data(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::DATA_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.SourcePosition` (`aapt.pb.SourcePosition`).
#[derive(Clone, Debug, PartialEq)]
pub struct SourcePosition {
	msg: Msg,
}

message_common!(SourcePosition, SOURCE_POSITION);

impl SourcePosition {
	pub const LINE_NUMBER_FIELD_NUMBER: i32 = 1;
	pub const COLUMN_NUMBER_FIELD_NUMBER: i32 = 2;

	pub fn get_line_number(&self) -> i32 {
		self.msg.get_int(Self::LINE_NUMBER_FIELD_NUMBER)
	}

	pub fn get_column_number(&self) -> i32 {
		self.msg.get_int(Self::COLUMN_NUMBER_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Source` (`aapt.pb.Source`).
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
	msg: Msg,
}

message_common!(Source, SOURCE);

impl Source {
	pub const PATH_IDX_FIELD_NUMBER: i32 = 1;
	pub const POSITION_FIELD_NUMBER: i32 = 2;

	pub fn get_path_idx(&self) -> i32 {
		self.msg.get_int(Self::PATH_IDX_FIELD_NUMBER)
	}

	pub fn has_position(&self) -> bool {
		self.msg.has_field(Self::POSITION_FIELD_NUMBER)
	}

	pub fn get_position(&self) -> SourcePosition {
		SourcePosition::from_msg(self.msg.get_message(Self::POSITION_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.ToolFingerprint` (`aapt.pb.ToolFingerprint`).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolFingerprint {
	msg: Msg,
}

message_common!(ToolFingerprint, TOOL_FINGERPRINT);

impl ToolFingerprint {
	pub const TOOL_FIELD_NUMBER: i32 = 1;
	pub const VERSION_FIELD_NUMBER: i32 = 2;

	pub fn get_tool(&self) -> JStr {
		self.msg.get_string(Self::TOOL_FIELD_NUMBER)
	}

	pub fn get_tool_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::TOOL_FIELD_NUMBER)
	}

	pub fn get_version(&self) -> JStr {
		self.msg.get_string(Self::VERSION_FIELD_NUMBER)
	}

	pub fn get_version_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::VERSION_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.DynamicRefTable` (`aapt.pb.DynamicRefTable`).
#[derive(Clone, Debug, PartialEq)]
pub struct DynamicRefTable {
	msg: Msg,
}

message_common!(DynamicRefTable, DYNAMIC_REF_TABLE);

impl DynamicRefTable {
	pub const PACKAGE_ID_FIELD_NUMBER: i32 = 1;
	pub const PACKAGE_NAME_FIELD_NUMBER: i32 = 2;

	pub fn has_package_id(&self) -> bool {
		self.msg.has_field(Self::PACKAGE_ID_FIELD_NUMBER)
	}

	pub fn get_package_id(&self) -> PackageId {
		PackageId::from_msg(self.msg.get_message(Self::PACKAGE_ID_FIELD_NUMBER))
	}

	pub fn get_package_name(&self) -> JStr {
		self.msg.get_string(Self::PACKAGE_NAME_FIELD_NUMBER)
	}

	pub fn get_package_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PACKAGE_NAME_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.ResourceTable` (`aapt.pb.ResourceTable`).
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceTable {
	msg: Msg,
}

message_common!(ResourceTable, RESOURCE_TABLE);

impl ResourceTable {
	pub const SOURCE_POOL_FIELD_NUMBER: i32 = 1;
	pub const PACKAGE_FIELD_NUMBER: i32 = 2;
	pub const OVERLAYABLE_FIELD_NUMBER: i32 = 3;
	pub const TOOL_FINGERPRINT_FIELD_NUMBER: i32 = 4;
	pub const DYNAMIC_REF_TABLE_FIELD_NUMBER: i32 = 5;

	pub fn has_source_pool(&self) -> bool {
		self.msg.has_field(Self::SOURCE_POOL_FIELD_NUMBER)
	}

	pub fn get_source_pool(&self) -> StringPool {
		StringPool::from_msg(self.msg.get_message(Self::SOURCE_POOL_FIELD_NUMBER))
	}

	pub fn get_package_list(&self) -> Vec<Package> {
		self.msg.get_message_list(Self::PACKAGE_FIELD_NUMBER).into_iter().map(Package::from_msg).collect()
	}

	pub fn get_package_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::PACKAGE_FIELD_NUMBER)
	}

	pub fn get_package(&self, index: i32) -> Package {
		Package::from_msg(self.msg.get_message_at(Self::PACKAGE_FIELD_NUMBER, index))
	}

	pub fn get_overlayable_list(&self) -> Vec<Overlayable> {
		self.msg.get_message_list(Self::OVERLAYABLE_FIELD_NUMBER).into_iter().map(Overlayable::from_msg).collect()
	}

	pub fn get_overlayable_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::OVERLAYABLE_FIELD_NUMBER)
	}

	pub fn get_overlayable(&self, index: i32) -> Overlayable {
		Overlayable::from_msg(self.msg.get_message_at(Self::OVERLAYABLE_FIELD_NUMBER, index))
	}

	pub fn get_tool_fingerprint_list(&self) -> Vec<ToolFingerprint> {
		self.msg.get_message_list(Self::TOOL_FINGERPRINT_FIELD_NUMBER).into_iter().map(ToolFingerprint::from_msg).collect()
	}

	pub fn get_tool_fingerprint_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::TOOL_FINGERPRINT_FIELD_NUMBER)
	}

	pub fn get_tool_fingerprint(&self, index: i32) -> ToolFingerprint {
		ToolFingerprint::from_msg(self.msg.get_message_at(Self::TOOL_FINGERPRINT_FIELD_NUMBER, index))
	}

	pub fn get_dynamic_ref_table_list(&self) -> Vec<DynamicRefTable> {
		self.msg.get_message_list(Self::DYNAMIC_REF_TABLE_FIELD_NUMBER).into_iter().map(DynamicRefTable::from_msg).collect()
	}

	pub fn get_dynamic_ref_table_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::DYNAMIC_REF_TABLE_FIELD_NUMBER)
	}

	pub fn get_dynamic_ref_table(&self, index: i32) -> DynamicRefTable {
		DynamicRefTable::from_msg(self.msg.get_message_at(Self::DYNAMIC_REF_TABLE_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.PackageId` (`aapt.pb.PackageId`).
#[derive(Clone, Debug, PartialEq)]
pub struct PackageId {
	msg: Msg,
}

message_common!(PackageId, PACKAGE_ID);

impl PackageId {
	pub const ID_FIELD_NUMBER: i32 = 1;

	pub fn get_id(&self) -> i32 {
		self.msg.get_int(Self::ID_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Package` (`aapt.pb.Package`).
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
	msg: Msg,
}

message_common!(Package, PACKAGE);

impl Package {
	pub const PACKAGE_ID_FIELD_NUMBER: i32 = 1;
	pub const PACKAGE_NAME_FIELD_NUMBER: i32 = 2;
	pub const TYPE_FIELD_NUMBER: i32 = 3;

	pub fn has_package_id(&self) -> bool {
		self.msg.has_field(Self::PACKAGE_ID_FIELD_NUMBER)
	}

	pub fn get_package_id(&self) -> PackageId {
		PackageId::from_msg(self.msg.get_message(Self::PACKAGE_ID_FIELD_NUMBER))
	}

	pub fn get_package_name(&self) -> JStr {
		self.msg.get_string(Self::PACKAGE_NAME_FIELD_NUMBER)
	}

	pub fn get_package_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PACKAGE_NAME_FIELD_NUMBER)
	}

	pub fn get_type_list(&self) -> Vec<Type> {
		self.msg.get_message_list(Self::TYPE_FIELD_NUMBER).into_iter().map(Type::from_msg).collect()
	}

	pub fn get_type_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::TYPE_FIELD_NUMBER)
	}

	pub fn get_type(&self, index: i32) -> Type {
		Type::from_msg(self.msg.get_message_at(Self::TYPE_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.TypeId` (`aapt.pb.TypeId`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeId {
	msg: Msg,
}

message_common!(TypeId, TYPE_ID);

impl TypeId {
	pub const ID_FIELD_NUMBER: i32 = 1;

	pub fn get_id(&self) -> i32 {
		self.msg.get_int(Self::ID_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Type` (`aapt.pb.Type`).
#[derive(Clone, Debug, PartialEq)]
pub struct Type {
	msg: Msg,
}

message_common!(Type, TYPE);

impl Type {
	pub const TYPE_ID_FIELD_NUMBER: i32 = 1;
	pub const NAME_FIELD_NUMBER: i32 = 2;
	pub const ENTRY_FIELD_NUMBER: i32 = 3;

	pub fn has_type_id(&self) -> bool {
		self.msg.has_field(Self::TYPE_ID_FIELD_NUMBER)
	}

	pub fn get_type_id(&self) -> TypeId {
		TypeId::from_msg(self.msg.get_message(Self::TYPE_ID_FIELD_NUMBER))
	}

	pub fn get_name(&self) -> JStr {
		self.msg.get_string(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_entry_list(&self) -> Vec<Entry> {
		self.msg.get_message_list(Self::ENTRY_FIELD_NUMBER).into_iter().map(Entry::from_msg).collect()
	}

	pub fn get_entry_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::ENTRY_FIELD_NUMBER)
	}

	pub fn get_entry(&self, index: i32) -> Entry {
		Entry::from_msg(self.msg.get_message_at(Self::ENTRY_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.Visibility` (`aapt.pb.Visibility`).
#[derive(Clone, Debug, PartialEq)]
pub struct Visibility {
	msg: Msg,
}

message_common!(Visibility, VISIBILITY);

impl Visibility {
	pub const LEVEL_FIELD_NUMBER: i32 = 1;
	pub const SOURCE_FIELD_NUMBER: i32 = 2;
	pub const COMMENT_FIELD_NUMBER: i32 = 3;
	pub const STAGED_API_FIELD_NUMBER: i32 = 4;

	pub fn get_level_value(&self) -> i32 {
		self.msg.get_enum_value(Self::LEVEL_FIELD_NUMBER)
	}

	pub fn get_level(&self) -> VisibilityLevel {
		VisibilityLevel::for_number(self.get_level_value()).unwrap_or(VisibilityLevel::Unrecognized)
	}

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_staged_api(&self) -> bool {
		self.msg.get_bool(Self::STAGED_API_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.AllowNew` (`aapt.pb.AllowNew`).
#[derive(Clone, Debug, PartialEq)]
pub struct AllowNew {
	msg: Msg,
}

message_common!(AllowNew, ALLOW_NEW);

impl AllowNew {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Overlayable` (`aapt.pb.Overlayable`).
#[derive(Clone, Debug, PartialEq)]
pub struct Overlayable {
	msg: Msg,
}

message_common!(Overlayable, OVERLAYABLE);

impl Overlayable {
	pub const NAME_FIELD_NUMBER: i32 = 1;
	pub const SOURCE_FIELD_NUMBER: i32 = 2;
	pub const ACTOR_FIELD_NUMBER: i32 = 3;

	pub fn get_name(&self) -> JStr {
		self.msg.get_string(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAME_FIELD_NUMBER)
	}

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_actor(&self) -> JStr {
		self.msg.get_string(Self::ACTOR_FIELD_NUMBER)
	}

	pub fn get_actor_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::ACTOR_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.OverlayableItem` (`aapt.pb.OverlayableItem`).
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayableItem {
	msg: Msg,
}

message_common!(OverlayableItem, OVERLAYABLE_ITEM);

impl OverlayableItem {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;
	pub const POLICY_FIELD_NUMBER: i32 = 3;
	pub const OVERLAYABLE_IDX_FIELD_NUMBER: i32 = 4;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_policy_list(&self) -> Vec<OverlayableItemPolicy> {
		self.get_policy_value_list().into_iter().map(|v| OverlayableItemPolicy::for_number(v).unwrap_or(OverlayableItemPolicy::Unrecognized)).collect()
	}

	pub fn get_policy_value_list(&self) -> Vec<i32> {
		self.msg.get_int_list(Self::POLICY_FIELD_NUMBER)
	}

	pub fn get_policy_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::POLICY_FIELD_NUMBER)
	}

	pub fn get_policy(&self, index: i32) -> OverlayableItemPolicy {
		OverlayableItemPolicy::for_number(self.get_policy_value(index)).unwrap_or(OverlayableItemPolicy::Unrecognized)
	}

	/// The generated code keeps enum lists as `List<Integer>` (`Collections.emptyList()`, then an
	/// `ArrayList`), so out of range throws those lists' texts.
	pub fn get_policy_value(&self, index: i32) -> i32 {
		check_enum_list_index(self.msg.get_repeated_count(Self::POLICY_FIELD_NUMBER), index);
		self.msg.get_int_at(Self::POLICY_FIELD_NUMBER, index)
	}

	pub fn get_overlayable_idx(&self) -> i32 {
		self.msg.get_int(Self::OVERLAYABLE_IDX_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.StagedId` (`aapt.pb.StagedId`).
#[derive(Clone, Debug, PartialEq)]
pub struct StagedId {
	msg: Msg,
}

message_common!(StagedId, STAGED_ID);

impl StagedId {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const STAGED_ID_FIELD_NUMBER: i32 = 2;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_staged_id(&self) -> i32 {
		self.msg.get_int(Self::STAGED_ID_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.EntryId` (`aapt.pb.EntryId`).
#[derive(Clone, Debug, PartialEq)]
pub struct EntryId {
	msg: Msg,
}

message_common!(EntryId, ENTRY_ID);

impl EntryId {
	pub const ID_FIELD_NUMBER: i32 = 1;

	pub fn get_id(&self) -> i32 {
		self.msg.get_int(Self::ID_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Entry` (`aapt.pb.Entry`).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
	msg: Msg,
}

message_common!(Entry, ENTRY);

impl Entry {
	pub const ENTRY_ID_FIELD_NUMBER: i32 = 1;
	pub const NAME_FIELD_NUMBER: i32 = 2;
	pub const VISIBILITY_FIELD_NUMBER: i32 = 3;
	pub const ALLOW_NEW_FIELD_NUMBER: i32 = 4;
	pub const OVERLAYABLE_ITEM_FIELD_NUMBER: i32 = 5;
	pub const CONFIG_VALUE_FIELD_NUMBER: i32 = 6;
	pub const STAGED_ID_FIELD_NUMBER: i32 = 7;
	pub const FLAG_DISABLED_CONFIG_VALUE_FIELD_NUMBER: i32 = 8;
	pub const READWRITE_FLAG_CONFIG_VALUE_FIELD_NUMBER: i32 = 9;

	pub fn has_entry_id(&self) -> bool {
		self.msg.has_field(Self::ENTRY_ID_FIELD_NUMBER)
	}

	pub fn get_entry_id(&self) -> EntryId {
		EntryId::from_msg(self.msg.get_message(Self::ENTRY_ID_FIELD_NUMBER))
	}

	pub fn get_name(&self) -> JStr {
		self.msg.get_string(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAME_FIELD_NUMBER)
	}

	pub fn has_visibility(&self) -> bool {
		self.msg.has_field(Self::VISIBILITY_FIELD_NUMBER)
	}

	pub fn get_visibility(&self) -> Visibility {
		Visibility::from_msg(self.msg.get_message(Self::VISIBILITY_FIELD_NUMBER))
	}

	pub fn has_allow_new(&self) -> bool {
		self.msg.has_field(Self::ALLOW_NEW_FIELD_NUMBER)
	}

	pub fn get_allow_new(&self) -> AllowNew {
		AllowNew::from_msg(self.msg.get_message(Self::ALLOW_NEW_FIELD_NUMBER))
	}

	pub fn has_overlayable_item(&self) -> bool {
		self.msg.has_field(Self::OVERLAYABLE_ITEM_FIELD_NUMBER)
	}

	pub fn get_overlayable_item(&self) -> OverlayableItem {
		OverlayableItem::from_msg(self.msg.get_message(Self::OVERLAYABLE_ITEM_FIELD_NUMBER))
	}

	pub fn get_config_value_list(&self) -> Vec<ConfigValue> {
		self.msg.get_message_list(Self::CONFIG_VALUE_FIELD_NUMBER).into_iter().map(ConfigValue::from_msg).collect()
	}

	pub fn get_config_value_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::CONFIG_VALUE_FIELD_NUMBER)
	}

	pub fn get_config_value(&self, index: i32) -> ConfigValue {
		ConfigValue::from_msg(self.msg.get_message_at(Self::CONFIG_VALUE_FIELD_NUMBER, index))
	}

	pub fn has_staged_id(&self) -> bool {
		self.msg.has_field(Self::STAGED_ID_FIELD_NUMBER)
	}

	pub fn get_staged_id(&self) -> StagedId {
		StagedId::from_msg(self.msg.get_message(Self::STAGED_ID_FIELD_NUMBER))
	}

	pub fn get_flag_disabled_config_value_list(&self) -> Vec<ConfigValue> {
		self.msg.get_message_list(Self::FLAG_DISABLED_CONFIG_VALUE_FIELD_NUMBER).into_iter().map(ConfigValue::from_msg).collect()
	}

	pub fn get_flag_disabled_config_value_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::FLAG_DISABLED_CONFIG_VALUE_FIELD_NUMBER)
	}

	pub fn get_flag_disabled_config_value(&self, index: i32) -> ConfigValue {
		ConfigValue::from_msg(self.msg.get_message_at(Self::FLAG_DISABLED_CONFIG_VALUE_FIELD_NUMBER, index))
	}

	pub fn get_readwrite_flag_config_value_list(&self) -> Vec<ConfigValue> {
		self.msg.get_message_list(Self::READWRITE_FLAG_CONFIG_VALUE_FIELD_NUMBER).into_iter().map(ConfigValue::from_msg).collect()
	}

	pub fn get_readwrite_flag_config_value_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::READWRITE_FLAG_CONFIG_VALUE_FIELD_NUMBER)
	}

	pub fn get_readwrite_flag_config_value(&self, index: i32) -> ConfigValue {
		ConfigValue::from_msg(self.msg.get_message_at(Self::READWRITE_FLAG_CONFIG_VALUE_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.ConfigValue` (`aapt.pb.ConfigValue`).
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigValue {
	msg: Msg,
}

message_common!(ConfigValue, CONFIG_VALUE);

impl ConfigValue {
	pub const CONFIG_FIELD_NUMBER: i32 = 1;
	pub const VALUE_FIELD_NUMBER: i32 = 2;

	pub fn has_config(&self) -> bool {
		self.msg.has_field(Self::CONFIG_FIELD_NUMBER)
	}

	pub fn get_config(&self) -> Configuration {
		Configuration::from_msg(self.msg.get_message(Self::CONFIG_FIELD_NUMBER))
	}

	pub fn has_value(&self) -> bool {
		self.msg.has_field(Self::VALUE_FIELD_NUMBER)
	}

	pub fn get_value(&self) -> Value {
		Value::from_msg(self.msg.get_message(Self::VALUE_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.Value` (`aapt.pb.Value`).
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
	msg: Msg,
}

message_common!(Value, VALUE);

impl Value {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;
	pub const WEAK_FIELD_NUMBER: i32 = 3;
	pub const ITEM_FIELD_NUMBER: i32 = 4;
	pub const COMPOUND_VALUE_FIELD_NUMBER: i32 = 5;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_weak(&self) -> bool {
		self.msg.get_bool(Self::WEAK_FIELD_NUMBER)
	}

	pub fn has_item(&self) -> bool {
		self.msg.has_field(Self::ITEM_FIELD_NUMBER)
	}

	pub fn get_item(&self) -> Item {
		Item::from_msg(self.msg.get_message(Self::ITEM_FIELD_NUMBER))
	}

	pub fn has_compound_value(&self) -> bool {
		self.msg.has_field(Self::COMPOUND_VALUE_FIELD_NUMBER)
	}

	pub fn get_compound_value(&self) -> CompoundValue {
		CompoundValue::from_msg(self.msg.get_message(Self::COMPOUND_VALUE_FIELD_NUMBER))
	}

	/// `getValueCase()`.
	pub fn get_value_case(&self) -> ValueValueCase {
		ValueValueCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}
}

/// `com.android.aapt.Resources.Item` (`aapt.pb.Item`).
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
	msg: Msg,
}

message_common!(Item, ITEM);

impl Item {
	pub const REF_FIELD_NUMBER: i32 = 1;
	pub const STR_FIELD_NUMBER: i32 = 2;
	pub const RAW_STR_FIELD_NUMBER: i32 = 3;
	pub const STYLED_STR_FIELD_NUMBER: i32 = 4;
	pub const FILE_FIELD_NUMBER: i32 = 5;
	pub const ID_FIELD_NUMBER: i32 = 6;
	pub const PRIM_FIELD_NUMBER: i32 = 7;
	pub const FLAG_STATUS_FIELD_NUMBER: i32 = 8;
	pub const FLAG_NEGATED_FIELD_NUMBER: i32 = 9;
	pub const FLAG_NAME_FIELD_NUMBER: i32 = 10;

	pub fn has_ref(&self) -> bool {
		self.msg.has_field(Self::REF_FIELD_NUMBER)
	}

	pub fn get_ref(&self) -> Reference {
		Reference::from_msg(self.msg.get_message(Self::REF_FIELD_NUMBER))
	}

	pub fn has_str(&self) -> bool {
		self.msg.has_field(Self::STR_FIELD_NUMBER)
	}

	pub fn get_str(&self) -> String_ {
		String_::from_msg(self.msg.get_message(Self::STR_FIELD_NUMBER))
	}

	pub fn has_raw_str(&self) -> bool {
		self.msg.has_field(Self::RAW_STR_FIELD_NUMBER)
	}

	pub fn get_raw_str(&self) -> RawString {
		RawString::from_msg(self.msg.get_message(Self::RAW_STR_FIELD_NUMBER))
	}

	pub fn has_styled_str(&self) -> bool {
		self.msg.has_field(Self::STYLED_STR_FIELD_NUMBER)
	}

	pub fn get_styled_str(&self) -> StyledString {
		StyledString::from_msg(self.msg.get_message(Self::STYLED_STR_FIELD_NUMBER))
	}

	pub fn has_file(&self) -> bool {
		self.msg.has_field(Self::FILE_FIELD_NUMBER)
	}

	pub fn get_file(&self) -> FileReference {
		FileReference::from_msg(self.msg.get_message(Self::FILE_FIELD_NUMBER))
	}

	pub fn has_id(&self) -> bool {
		self.msg.has_field(Self::ID_FIELD_NUMBER)
	}

	pub fn get_id(&self) -> Id {
		Id::from_msg(self.msg.get_message(Self::ID_FIELD_NUMBER))
	}

	pub fn has_prim(&self) -> bool {
		self.msg.has_field(Self::PRIM_FIELD_NUMBER)
	}

	pub fn get_prim(&self) -> Primitive {
		Primitive::from_msg(self.msg.get_message(Self::PRIM_FIELD_NUMBER))
	}

	pub fn get_flag_status(&self) -> i32 {
		self.msg.get_int(Self::FLAG_STATUS_FIELD_NUMBER)
	}

	pub fn get_flag_negated(&self) -> bool {
		self.msg.get_bool(Self::FLAG_NEGATED_FIELD_NUMBER)
	}

	pub fn get_flag_name(&self) -> JStr {
		self.msg.get_string(Self::FLAG_NAME_FIELD_NUMBER)
	}

	pub fn get_flag_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::FLAG_NAME_FIELD_NUMBER)
	}

	/// `getValueCase()`.
	pub fn get_value_case(&self) -> ItemValueCase {
		ItemValueCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}
}

/// `com.android.aapt.Resources.CompoundValue` (`aapt.pb.CompoundValue`).
#[derive(Clone, Debug, PartialEq)]
pub struct CompoundValue {
	msg: Msg,
}

message_common!(CompoundValue, COMPOUND_VALUE);

impl CompoundValue {
	pub const ATTR_FIELD_NUMBER: i32 = 1;
	pub const STYLE_FIELD_NUMBER: i32 = 2;
	pub const STYLEABLE_FIELD_NUMBER: i32 = 3;
	pub const ARRAY_FIELD_NUMBER: i32 = 4;
	pub const PLURAL_FIELD_NUMBER: i32 = 5;
	pub const MACRO_FIELD_NUMBER: i32 = 6;
	pub const FLAG_STATUS_FIELD_NUMBER: i32 = 7;
	pub const FLAG_NEGATED_FIELD_NUMBER: i32 = 8;
	pub const FLAG_NAME_FIELD_NUMBER: i32 = 9;

	pub fn has_attr(&self) -> bool {
		self.msg.has_field(Self::ATTR_FIELD_NUMBER)
	}

	pub fn get_attr(&self) -> Attribute {
		Attribute::from_msg(self.msg.get_message(Self::ATTR_FIELD_NUMBER))
	}

	pub fn has_style(&self) -> bool {
		self.msg.has_field(Self::STYLE_FIELD_NUMBER)
	}

	pub fn get_style(&self) -> Style {
		Style::from_msg(self.msg.get_message(Self::STYLE_FIELD_NUMBER))
	}

	pub fn has_styleable(&self) -> bool {
		self.msg.has_field(Self::STYLEABLE_FIELD_NUMBER)
	}

	pub fn get_styleable(&self) -> Styleable {
		Styleable::from_msg(self.msg.get_message(Self::STYLEABLE_FIELD_NUMBER))
	}

	pub fn has_array(&self) -> bool {
		self.msg.has_field(Self::ARRAY_FIELD_NUMBER)
	}

	pub fn get_array(&self) -> Array {
		Array::from_msg(self.msg.get_message(Self::ARRAY_FIELD_NUMBER))
	}

	pub fn has_plural(&self) -> bool {
		self.msg.has_field(Self::PLURAL_FIELD_NUMBER)
	}

	pub fn get_plural(&self) -> Plural {
		Plural::from_msg(self.msg.get_message(Self::PLURAL_FIELD_NUMBER))
	}

	pub fn has_macro(&self) -> bool {
		self.msg.has_field(Self::MACRO_FIELD_NUMBER)
	}

	pub fn get_macro(&self) -> MacroBody {
		MacroBody::from_msg(self.msg.get_message(Self::MACRO_FIELD_NUMBER))
	}

	pub fn get_flag_status(&self) -> i32 {
		self.msg.get_int(Self::FLAG_STATUS_FIELD_NUMBER)
	}

	pub fn get_flag_negated(&self) -> bool {
		self.msg.get_bool(Self::FLAG_NEGATED_FIELD_NUMBER)
	}

	pub fn get_flag_name(&self) -> JStr {
		self.msg.get_string(Self::FLAG_NAME_FIELD_NUMBER)
	}

	pub fn get_flag_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::FLAG_NAME_FIELD_NUMBER)
	}

	/// `getValueCase()`.
	pub fn get_value_case(&self) -> CompoundValueValueCase {
		CompoundValueValueCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}
}

/// `com.android.aapt.Resources.Boolean` (`aapt.pb.Boolean`).
#[derive(Clone, Debug, PartialEq)]
pub struct Boolean {
	msg: Msg,
}

message_common!(Boolean, BOOLEAN);

impl Boolean {
	pub const VALUE_FIELD_NUMBER: i32 = 1;

	pub fn get_value(&self) -> bool {
		self.msg.get_bool(Self::VALUE_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Reference` (`aapt.pb.Reference`).
#[derive(Clone, Debug, PartialEq)]
pub struct Reference {
	msg: Msg,
}

message_common!(Reference, REFERENCE);

impl Reference {
	pub const TYPE_FIELD_NUMBER: i32 = 1;
	pub const ID_FIELD_NUMBER: i32 = 2;
	pub const NAME_FIELD_NUMBER: i32 = 3;
	pub const PRIVATE_FIELD_NUMBER: i32 = 4;
	pub const IS_DYNAMIC_FIELD_NUMBER: i32 = 5;
	pub const TYPE_FLAGS_FIELD_NUMBER: i32 = 6;
	pub const ALLOW_RAW_FIELD_NUMBER: i32 = 7;

	pub fn get_type_value(&self) -> i32 {
		self.msg.get_enum_value(Self::TYPE_FIELD_NUMBER)
	}

	pub fn get_type(&self) -> ReferenceType {
		ReferenceType::for_number(self.get_type_value()).unwrap_or(ReferenceType::Unrecognized)
	}

	pub fn get_id(&self) -> i32 {
		self.msg.get_int(Self::ID_FIELD_NUMBER)
	}

	pub fn get_name(&self) -> JStr {
		self.msg.get_string(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_private(&self) -> bool {
		self.msg.get_bool(Self::PRIVATE_FIELD_NUMBER)
	}

	pub fn has_is_dynamic(&self) -> bool {
		self.msg.has_field(Self::IS_DYNAMIC_FIELD_NUMBER)
	}

	pub fn get_is_dynamic(&self) -> Boolean {
		Boolean::from_msg(self.msg.get_message(Self::IS_DYNAMIC_FIELD_NUMBER))
	}

	pub fn get_type_flags(&self) -> i32 {
		self.msg.get_int(Self::TYPE_FLAGS_FIELD_NUMBER)
	}

	pub fn get_allow_raw(&self) -> bool {
		self.msg.get_bool(Self::ALLOW_RAW_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Id` (`aapt.pb.Id`).
#[derive(Clone, Debug, PartialEq)]
pub struct Id {
	msg: Msg,
}

message_common!(Id, ID);

impl Id {
}

/// `com.android.aapt.Resources.String` (`aapt.pb.String`).
#[derive(Clone, Debug, PartialEq)]
pub struct String_ {
	msg: Msg,
}

message_common!(String_, STRING);

impl String_ {
	pub const VALUE_FIELD_NUMBER: i32 = 1;

	pub fn get_value(&self) -> JStr {
		self.msg.get_string(Self::VALUE_FIELD_NUMBER)
	}

	pub fn get_value_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::VALUE_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.RawString` (`aapt.pb.RawString`).
#[derive(Clone, Debug, PartialEq)]
pub struct RawString {
	msg: Msg,
}

message_common!(RawString, RAW_STRING);

impl RawString {
	pub const VALUE_FIELD_NUMBER: i32 = 1;

	pub fn get_value(&self) -> JStr {
		self.msg.get_string(Self::VALUE_FIELD_NUMBER)
	}

	pub fn get_value_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::VALUE_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.StyledString` (`aapt.pb.StyledString`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyledString {
	msg: Msg,
}

message_common!(StyledString, STYLED_STRING);

impl StyledString {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const SPAN_FIELD_NUMBER: i32 = 2;

	pub fn get_value(&self) -> JStr {
		self.msg.get_string(Self::VALUE_FIELD_NUMBER)
	}

	pub fn get_value_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::VALUE_FIELD_NUMBER)
	}

	pub fn get_span_list(&self) -> Vec<StyledStringSpan> {
		self.msg.get_message_list(Self::SPAN_FIELD_NUMBER).into_iter().map(StyledStringSpan::from_msg).collect()
	}

	pub fn get_span_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::SPAN_FIELD_NUMBER)
	}

	pub fn get_span(&self, index: i32) -> StyledStringSpan {
		StyledStringSpan::from_msg(self.msg.get_message_at(Self::SPAN_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.StyledString.Span` (`aapt.pb.StyledString.Span`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyledStringSpan {
	msg: Msg,
}

message_common!(StyledStringSpan, STYLED_STRING_SPAN);

impl StyledStringSpan {
	pub const TAG_FIELD_NUMBER: i32 = 1;
	pub const FIRST_CHAR_FIELD_NUMBER: i32 = 2;
	pub const LAST_CHAR_FIELD_NUMBER: i32 = 3;

	pub fn get_tag(&self) -> JStr {
		self.msg.get_string(Self::TAG_FIELD_NUMBER)
	}

	pub fn get_tag_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::TAG_FIELD_NUMBER)
	}

	pub fn get_first_char(&self) -> i32 {
		self.msg.get_int(Self::FIRST_CHAR_FIELD_NUMBER)
	}

	pub fn get_last_char(&self) -> i32 {
		self.msg.get_int(Self::LAST_CHAR_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.FileReference` (`aapt.pb.FileReference`).
#[derive(Clone, Debug, PartialEq)]
pub struct FileReference {
	msg: Msg,
}

message_common!(FileReference, FILE_REFERENCE);

impl FileReference {
	pub const PATH_FIELD_NUMBER: i32 = 1;
	pub const TYPE_FIELD_NUMBER: i32 = 2;

	pub fn get_path(&self) -> JStr {
		self.msg.get_string(Self::PATH_FIELD_NUMBER)
	}

	pub fn get_path_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PATH_FIELD_NUMBER)
	}

	pub fn get_type_value(&self) -> i32 {
		self.msg.get_enum_value(Self::TYPE_FIELD_NUMBER)
	}

	pub fn get_type(&self) -> FileReferenceType {
		FileReferenceType::for_number(self.get_type_value()).unwrap_or(FileReferenceType::Unrecognized)
	}
}

/// `com.android.aapt.Resources.Primitive` (`aapt.pb.Primitive`).
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
	msg: Msg,
}

message_common!(Primitive, PRIMITIVE);

impl Primitive {
	pub const NULL_VALUE_FIELD_NUMBER: i32 = 1;
	pub const EMPTY_VALUE_FIELD_NUMBER: i32 = 2;
	pub const FLOAT_VALUE_FIELD_NUMBER: i32 = 3;
	pub const DIMENSION_VALUE_FIELD_NUMBER: i32 = 13;
	pub const FRACTION_VALUE_FIELD_NUMBER: i32 = 14;
	pub const INT_DECIMAL_VALUE_FIELD_NUMBER: i32 = 6;
	pub const INT_HEXADECIMAL_VALUE_FIELD_NUMBER: i32 = 7;
	pub const BOOLEAN_VALUE_FIELD_NUMBER: i32 = 8;
	pub const COLOR_ARGB8_VALUE_FIELD_NUMBER: i32 = 9;
	pub const COLOR_RGB8_VALUE_FIELD_NUMBER: i32 = 10;
	pub const COLOR_ARGB4_VALUE_FIELD_NUMBER: i32 = 11;
	pub const COLOR_RGB4_VALUE_FIELD_NUMBER: i32 = 12;
	pub const DIMENSION_VALUE_DEPRECATED_FIELD_NUMBER: i32 = 4;
	pub const FRACTION_VALUE_DEPRECATED_FIELD_NUMBER: i32 = 5;

	pub fn has_null_value(&self) -> bool {
		self.msg.has_field(Self::NULL_VALUE_FIELD_NUMBER)
	}

	pub fn get_null_value(&self) -> PrimitiveNullType {
		PrimitiveNullType::from_msg(self.msg.get_message(Self::NULL_VALUE_FIELD_NUMBER))
	}

	pub fn has_empty_value(&self) -> bool {
		self.msg.has_field(Self::EMPTY_VALUE_FIELD_NUMBER)
	}

	pub fn get_empty_value(&self) -> PrimitiveEmptyType {
		PrimitiveEmptyType::from_msg(self.msg.get_message(Self::EMPTY_VALUE_FIELD_NUMBER))
	}

	pub fn has_float_value(&self) -> bool {
		self.msg.has_field(Self::FLOAT_VALUE_FIELD_NUMBER)
	}

	pub fn get_float_value(&self) -> f32 {
		self.msg.get_float(Self::FLOAT_VALUE_FIELD_NUMBER)
	}

	pub fn has_dimension_value(&self) -> bool {
		self.msg.has_field(Self::DIMENSION_VALUE_FIELD_NUMBER)
	}

	pub fn get_dimension_value(&self) -> i32 {
		self.msg.get_int(Self::DIMENSION_VALUE_FIELD_NUMBER)
	}

	pub fn has_fraction_value(&self) -> bool {
		self.msg.has_field(Self::FRACTION_VALUE_FIELD_NUMBER)
	}

	pub fn get_fraction_value(&self) -> i32 {
		self.msg.get_int(Self::FRACTION_VALUE_FIELD_NUMBER)
	}

	pub fn has_int_decimal_value(&self) -> bool {
		self.msg.has_field(Self::INT_DECIMAL_VALUE_FIELD_NUMBER)
	}

	pub fn get_int_decimal_value(&self) -> i32 {
		self.msg.get_int(Self::INT_DECIMAL_VALUE_FIELD_NUMBER)
	}

	pub fn has_int_hexadecimal_value(&self) -> bool {
		self.msg.has_field(Self::INT_HEXADECIMAL_VALUE_FIELD_NUMBER)
	}

	pub fn get_int_hexadecimal_value(&self) -> i32 {
		self.msg.get_int(Self::INT_HEXADECIMAL_VALUE_FIELD_NUMBER)
	}

	pub fn has_boolean_value(&self) -> bool {
		self.msg.has_field(Self::BOOLEAN_VALUE_FIELD_NUMBER)
	}

	pub fn get_boolean_value(&self) -> bool {
		self.msg.get_bool(Self::BOOLEAN_VALUE_FIELD_NUMBER)
	}

	pub fn has_color_argb8_value(&self) -> bool {
		self.msg.has_field(Self::COLOR_ARGB8_VALUE_FIELD_NUMBER)
	}

	pub fn get_color_argb8_value(&self) -> i32 {
		self.msg.get_int(Self::COLOR_ARGB8_VALUE_FIELD_NUMBER)
	}

	pub fn has_color_rgb8_value(&self) -> bool {
		self.msg.has_field(Self::COLOR_RGB8_VALUE_FIELD_NUMBER)
	}

	pub fn get_color_rgb8_value(&self) -> i32 {
		self.msg.get_int(Self::COLOR_RGB8_VALUE_FIELD_NUMBER)
	}

	pub fn has_color_argb4_value(&self) -> bool {
		self.msg.has_field(Self::COLOR_ARGB4_VALUE_FIELD_NUMBER)
	}

	pub fn get_color_argb4_value(&self) -> i32 {
		self.msg.get_int(Self::COLOR_ARGB4_VALUE_FIELD_NUMBER)
	}

	pub fn has_color_rgb4_value(&self) -> bool {
		self.msg.has_field(Self::COLOR_RGB4_VALUE_FIELD_NUMBER)
	}

	pub fn get_color_rgb4_value(&self) -> i32 {
		self.msg.get_int(Self::COLOR_RGB4_VALUE_FIELD_NUMBER)
	}

	pub fn has_dimension_value_deprecated(&self) -> bool {
		self.msg.has_field(Self::DIMENSION_VALUE_DEPRECATED_FIELD_NUMBER)
	}

	pub fn get_dimension_value_deprecated(&self) -> f32 {
		self.msg.get_float(Self::DIMENSION_VALUE_DEPRECATED_FIELD_NUMBER)
	}

	pub fn has_fraction_value_deprecated(&self) -> bool {
		self.msg.has_field(Self::FRACTION_VALUE_DEPRECATED_FIELD_NUMBER)
	}

	pub fn get_fraction_value_deprecated(&self) -> f32 {
		self.msg.get_float(Self::FRACTION_VALUE_DEPRECATED_FIELD_NUMBER)
	}

	/// `getOneofValueCase()`.
	pub fn get_oneof_value_case(&self) -> PrimitiveOneofValueCase {
		PrimitiveOneofValueCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}
}

/// `com.android.aapt.Resources.Primitive.NullType` (`aapt.pb.Primitive.NullType`).
#[derive(Clone, Debug, PartialEq)]
pub struct PrimitiveNullType {
	msg: Msg,
}

message_common!(PrimitiveNullType, PRIMITIVE_NULL_TYPE);

impl PrimitiveNullType {
}

/// `com.android.aapt.Resources.Primitive.EmptyType` (`aapt.pb.Primitive.EmptyType`).
#[derive(Clone, Debug, PartialEq)]
pub struct PrimitiveEmptyType {
	msg: Msg,
}

message_common!(PrimitiveEmptyType, PRIMITIVE_EMPTY_TYPE);

impl PrimitiveEmptyType {
}

/// `com.android.aapt.Resources.Attribute` (`aapt.pb.Attribute`).
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
	msg: Msg,
}

message_common!(Attribute, ATTRIBUTE);

impl Attribute {
	pub const FORMAT_FLAGS_FIELD_NUMBER: i32 = 1;
	pub const MIN_INT_FIELD_NUMBER: i32 = 2;
	pub const MAX_INT_FIELD_NUMBER: i32 = 3;
	pub const SYMBOL_FIELD_NUMBER: i32 = 4;

	pub fn get_format_flags(&self) -> i32 {
		self.msg.get_int(Self::FORMAT_FLAGS_FIELD_NUMBER)
	}

	pub fn get_min_int(&self) -> i32 {
		self.msg.get_int(Self::MIN_INT_FIELD_NUMBER)
	}

	pub fn get_max_int(&self) -> i32 {
		self.msg.get_int(Self::MAX_INT_FIELD_NUMBER)
	}

	pub fn get_symbol_list(&self) -> Vec<AttributeSymbol> {
		self.msg.get_message_list(Self::SYMBOL_FIELD_NUMBER).into_iter().map(AttributeSymbol::from_msg).collect()
	}

	pub fn get_symbol_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::SYMBOL_FIELD_NUMBER)
	}

	pub fn get_symbol(&self, index: i32) -> AttributeSymbol {
		AttributeSymbol::from_msg(self.msg.get_message_at(Self::SYMBOL_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.Attribute.Symbol` (`aapt.pb.Attribute.Symbol`).
#[derive(Clone, Debug, PartialEq)]
pub struct AttributeSymbol {
	msg: Msg,
}

message_common!(AttributeSymbol, ATTRIBUTE_SYMBOL);

impl AttributeSymbol {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;
	pub const NAME_FIELD_NUMBER: i32 = 3;
	pub const VALUE_FIELD_NUMBER: i32 = 4;
	pub const TYPE_FIELD_NUMBER: i32 = 5;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn has_name(&self) -> bool {
		self.msg.has_field(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name(&self) -> Reference {
		Reference::from_msg(self.msg.get_message(Self::NAME_FIELD_NUMBER))
	}

	pub fn get_value(&self) -> i32 {
		self.msg.get_int(Self::VALUE_FIELD_NUMBER)
	}

	pub fn get_type(&self) -> i32 {
		self.msg.get_int(Self::TYPE_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.Style` (`aapt.pb.Style`).
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
	msg: Msg,
}

message_common!(Style, STYLE);

impl Style {
	pub const PARENT_FIELD_NUMBER: i32 = 1;
	pub const PARENT_SOURCE_FIELD_NUMBER: i32 = 2;
	pub const ENTRY_FIELD_NUMBER: i32 = 3;

	pub fn has_parent(&self) -> bool {
		self.msg.has_field(Self::PARENT_FIELD_NUMBER)
	}

	pub fn get_parent(&self) -> Reference {
		Reference::from_msg(self.msg.get_message(Self::PARENT_FIELD_NUMBER))
	}

	pub fn has_parent_source(&self) -> bool {
		self.msg.has_field(Self::PARENT_SOURCE_FIELD_NUMBER)
	}

	pub fn get_parent_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::PARENT_SOURCE_FIELD_NUMBER))
	}

	pub fn get_entry_list(&self) -> Vec<StyleEntry> {
		self.msg.get_message_list(Self::ENTRY_FIELD_NUMBER).into_iter().map(StyleEntry::from_msg).collect()
	}

	pub fn get_entry_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::ENTRY_FIELD_NUMBER)
	}

	pub fn get_entry(&self, index: i32) -> StyleEntry {
		StyleEntry::from_msg(self.msg.get_message_at(Self::ENTRY_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.Style.Entry` (`aapt.pb.Style.Entry`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyleEntry {
	msg: Msg,
}

message_common!(StyleEntry, STYLE_ENTRY);

impl StyleEntry {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;
	pub const KEY_FIELD_NUMBER: i32 = 3;
	pub const ITEM_FIELD_NUMBER: i32 = 4;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn has_key(&self) -> bool {
		self.msg.has_field(Self::KEY_FIELD_NUMBER)
	}

	pub fn get_key(&self) -> Reference {
		Reference::from_msg(self.msg.get_message(Self::KEY_FIELD_NUMBER))
	}

	pub fn has_item(&self) -> bool {
		self.msg.has_field(Self::ITEM_FIELD_NUMBER)
	}

	pub fn get_item(&self) -> Item {
		Item::from_msg(self.msg.get_message(Self::ITEM_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.Styleable` (`aapt.pb.Styleable`).
#[derive(Clone, Debug, PartialEq)]
pub struct Styleable {
	msg: Msg,
}

message_common!(Styleable, STYLEABLE);

impl Styleable {
	pub const ENTRY_FIELD_NUMBER: i32 = 1;

	pub fn get_entry_list(&self) -> Vec<StyleableEntry> {
		self.msg.get_message_list(Self::ENTRY_FIELD_NUMBER).into_iter().map(StyleableEntry::from_msg).collect()
	}

	pub fn get_entry_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::ENTRY_FIELD_NUMBER)
	}

	pub fn get_entry(&self, index: i32) -> StyleableEntry {
		StyleableEntry::from_msg(self.msg.get_message_at(Self::ENTRY_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.Styleable.Entry` (`aapt.pb.Styleable.Entry`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyleableEntry {
	msg: Msg,
}

message_common!(StyleableEntry, STYLEABLE_ENTRY);

impl StyleableEntry {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;
	pub const ATTR_FIELD_NUMBER: i32 = 3;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn has_attr(&self) -> bool {
		self.msg.has_field(Self::ATTR_FIELD_NUMBER)
	}

	pub fn get_attr(&self) -> Reference {
		Reference::from_msg(self.msg.get_message(Self::ATTR_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.Array` (`aapt.pb.Array`).
#[derive(Clone, Debug, PartialEq)]
pub struct Array {
	msg: Msg,
}

message_common!(Array, ARRAY);

impl Array {
	pub const ELEMENT_FIELD_NUMBER: i32 = 1;

	pub fn get_element_list(&self) -> Vec<ArrayElement> {
		self.msg.get_message_list(Self::ELEMENT_FIELD_NUMBER).into_iter().map(ArrayElement::from_msg).collect()
	}

	pub fn get_element_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::ELEMENT_FIELD_NUMBER)
	}

	pub fn get_element(&self, index: i32) -> ArrayElement {
		ArrayElement::from_msg(self.msg.get_message_at(Self::ELEMENT_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.Array.Element` (`aapt.pb.Array.Element`).
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayElement {
	msg: Msg,
}

message_common!(ArrayElement, ARRAY_ELEMENT);

impl ArrayElement {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;
	pub const ITEM_FIELD_NUMBER: i32 = 3;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn has_item(&self) -> bool {
		self.msg.has_field(Self::ITEM_FIELD_NUMBER)
	}

	pub fn get_item(&self) -> Item {
		Item::from_msg(self.msg.get_message(Self::ITEM_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.Plural` (`aapt.pb.Plural`).
#[derive(Clone, Debug, PartialEq)]
pub struct Plural {
	msg: Msg,
}

message_common!(Plural, PLURAL);

impl Plural {
	pub const ENTRY_FIELD_NUMBER: i32 = 1;

	pub fn get_entry_list(&self) -> Vec<PluralEntry> {
		self.msg.get_message_list(Self::ENTRY_FIELD_NUMBER).into_iter().map(PluralEntry::from_msg).collect()
	}

	pub fn get_entry_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::ENTRY_FIELD_NUMBER)
	}

	pub fn get_entry(&self, index: i32) -> PluralEntry {
		PluralEntry::from_msg(self.msg.get_message_at(Self::ENTRY_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.Plural.Entry` (`aapt.pb.Plural.Entry`).
#[derive(Clone, Debug, PartialEq)]
pub struct PluralEntry {
	msg: Msg,
}

message_common!(PluralEntry, PLURAL_ENTRY);

impl PluralEntry {
	pub const SOURCE_FIELD_NUMBER: i32 = 1;
	pub const COMMENT_FIELD_NUMBER: i32 = 2;
	pub const ARITY_FIELD_NUMBER: i32 = 3;
	pub const ITEM_FIELD_NUMBER: i32 = 4;

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> Source {
		Source::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_comment(&self) -> JStr {
		self.msg.get_string(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_comment_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::COMMENT_FIELD_NUMBER)
	}

	pub fn get_arity_value(&self) -> i32 {
		self.msg.get_enum_value(Self::ARITY_FIELD_NUMBER)
	}

	pub fn get_arity(&self) -> PluralArity {
		PluralArity::for_number(self.get_arity_value()).unwrap_or(PluralArity::Unrecognized)
	}

	pub fn has_item(&self) -> bool {
		self.msg.has_field(Self::ITEM_FIELD_NUMBER)
	}

	pub fn get_item(&self) -> Item {
		Item::from_msg(self.msg.get_message(Self::ITEM_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.XmlNode` (`aapt.pb.XmlNode`).
#[derive(Clone, Debug, PartialEq)]
pub struct XmlNode {
	msg: Msg,
}

message_common!(XmlNode, XML_NODE);

impl XmlNode {
	pub const ELEMENT_FIELD_NUMBER: i32 = 1;
	pub const TEXT_FIELD_NUMBER: i32 = 2;
	pub const SOURCE_FIELD_NUMBER: i32 = 3;

	pub fn has_element(&self) -> bool {
		self.msg.has_field(Self::ELEMENT_FIELD_NUMBER)
	}

	pub fn get_element(&self) -> XmlElement {
		XmlElement::from_msg(self.msg.get_message(Self::ELEMENT_FIELD_NUMBER))
	}

	pub fn has_text(&self) -> bool {
		self.msg.has_field(Self::TEXT_FIELD_NUMBER)
	}

	pub fn get_text(&self) -> JStr {
		self.msg.get_string(Self::TEXT_FIELD_NUMBER)
	}

	pub fn get_text_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::TEXT_FIELD_NUMBER)
	}

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> SourcePosition {
		SourcePosition::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	/// `getNodeCase()`.
	pub fn get_node_case(&self) -> XmlNodeNodeCase {
		XmlNodeNodeCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}
}

/// `com.android.aapt.Resources.XmlElement` (`aapt.pb.XmlElement`).
#[derive(Clone, Debug, PartialEq)]
pub struct XmlElement {
	msg: Msg,
}

message_common!(XmlElement, XML_ELEMENT);

impl XmlElement {
	pub const NAMESPACE_DECLARATION_FIELD_NUMBER: i32 = 1;
	pub const NAMESPACE_URI_FIELD_NUMBER: i32 = 2;
	pub const NAME_FIELD_NUMBER: i32 = 3;
	pub const ATTRIBUTE_FIELD_NUMBER: i32 = 4;
	pub const CHILD_FIELD_NUMBER: i32 = 5;

	pub fn get_namespace_declaration_list(&self) -> Vec<XmlNamespace> {
		self.msg.get_message_list(Self::NAMESPACE_DECLARATION_FIELD_NUMBER).into_iter().map(XmlNamespace::from_msg).collect()
	}

	pub fn get_namespace_declaration_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::NAMESPACE_DECLARATION_FIELD_NUMBER)
	}

	pub fn get_namespace_declaration(&self, index: i32) -> XmlNamespace {
		XmlNamespace::from_msg(self.msg.get_message_at(Self::NAMESPACE_DECLARATION_FIELD_NUMBER, index))
	}

	pub fn get_namespace_uri(&self) -> JStr {
		self.msg.get_string(Self::NAMESPACE_URI_FIELD_NUMBER)
	}

	pub fn get_namespace_uri_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAMESPACE_URI_FIELD_NUMBER)
	}

	pub fn get_name(&self) -> JStr {
		self.msg.get_string(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_attribute_list(&self) -> Vec<XmlAttribute> {
		self.msg.get_message_list(Self::ATTRIBUTE_FIELD_NUMBER).into_iter().map(XmlAttribute::from_msg).collect()
	}

	pub fn get_attribute_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::ATTRIBUTE_FIELD_NUMBER)
	}

	pub fn get_attribute(&self, index: i32) -> XmlAttribute {
		XmlAttribute::from_msg(self.msg.get_message_at(Self::ATTRIBUTE_FIELD_NUMBER, index))
	}

	pub fn get_child_list(&self) -> Vec<XmlNode> {
		self.msg.get_message_list(Self::CHILD_FIELD_NUMBER).into_iter().map(XmlNode::from_msg).collect()
	}

	pub fn get_child_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::CHILD_FIELD_NUMBER)
	}

	pub fn get_child(&self, index: i32) -> XmlNode {
		XmlNode::from_msg(self.msg.get_message_at(Self::CHILD_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.XmlNamespace` (`aapt.pb.XmlNamespace`).
#[derive(Clone, Debug, PartialEq)]
pub struct XmlNamespace {
	msg: Msg,
}

message_common!(XmlNamespace, XML_NAMESPACE);

impl XmlNamespace {
	pub const PREFIX_FIELD_NUMBER: i32 = 1;
	pub const URI_FIELD_NUMBER: i32 = 2;
	pub const SOURCE_FIELD_NUMBER: i32 = 3;

	pub fn get_prefix(&self) -> JStr {
		self.msg.get_string(Self::PREFIX_FIELD_NUMBER)
	}

	pub fn get_prefix_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PREFIX_FIELD_NUMBER)
	}

	pub fn get_uri(&self) -> JStr {
		self.msg.get_string(Self::URI_FIELD_NUMBER)
	}

	pub fn get_uri_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::URI_FIELD_NUMBER)
	}

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> SourcePosition {
		SourcePosition::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.XmlAttribute` (`aapt.pb.XmlAttribute`).
#[derive(Clone, Debug, PartialEq)]
pub struct XmlAttribute {
	msg: Msg,
}

message_common!(XmlAttribute, XML_ATTRIBUTE);

impl XmlAttribute {
	pub const NAMESPACE_URI_FIELD_NUMBER: i32 = 1;
	pub const NAME_FIELD_NUMBER: i32 = 2;
	pub const VALUE_FIELD_NUMBER: i32 = 3;
	pub const SOURCE_FIELD_NUMBER: i32 = 4;
	pub const RESOURCE_ID_FIELD_NUMBER: i32 = 5;
	pub const COMPILED_ITEM_FIELD_NUMBER: i32 = 6;

	pub fn get_namespace_uri(&self) -> JStr {
		self.msg.get_string(Self::NAMESPACE_URI_FIELD_NUMBER)
	}

	pub fn get_namespace_uri_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAMESPACE_URI_FIELD_NUMBER)
	}

	pub fn get_name(&self) -> JStr {
		self.msg.get_string(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_value(&self) -> JStr {
		self.msg.get_string(Self::VALUE_FIELD_NUMBER)
	}

	pub fn get_value_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::VALUE_FIELD_NUMBER)
	}

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> SourcePosition {
		SourcePosition::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}

	pub fn get_resource_id(&self) -> i32 {
		self.msg.get_int(Self::RESOURCE_ID_FIELD_NUMBER)
	}

	pub fn has_compiled_item(&self) -> bool {
		self.msg.has_field(Self::COMPILED_ITEM_FIELD_NUMBER)
	}

	pub fn get_compiled_item(&self) -> Item {
		Item::from_msg(self.msg.get_message(Self::COMPILED_ITEM_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.MacroBody` (`aapt.pb.MacroBody`).
#[derive(Clone, Debug, PartialEq)]
pub struct MacroBody {
	msg: Msg,
}

message_common!(MacroBody, MACRO_BODY);

impl MacroBody {
	pub const RAW_STRING_FIELD_NUMBER: i32 = 1;
	pub const STYLE_STRING_FIELD_NUMBER: i32 = 2;
	pub const UNTRANSLATABLE_SECTIONS_FIELD_NUMBER: i32 = 3;
	pub const NAMESPACE_STACK_FIELD_NUMBER: i32 = 4;
	pub const SOURCE_FIELD_NUMBER: i32 = 5;

	pub fn get_raw_string(&self) -> JStr {
		self.msg.get_string(Self::RAW_STRING_FIELD_NUMBER)
	}

	pub fn get_raw_string_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::RAW_STRING_FIELD_NUMBER)
	}

	pub fn has_style_string(&self) -> bool {
		self.msg.has_field(Self::STYLE_STRING_FIELD_NUMBER)
	}

	pub fn get_style_string(&self) -> StyleString {
		StyleString::from_msg(self.msg.get_message(Self::STYLE_STRING_FIELD_NUMBER))
	}

	pub fn get_untranslatable_sections_list(&self) -> Vec<UntranslatableSection> {
		self.msg.get_message_list(Self::UNTRANSLATABLE_SECTIONS_FIELD_NUMBER).into_iter().map(UntranslatableSection::from_msg).collect()
	}

	pub fn get_untranslatable_sections_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::UNTRANSLATABLE_SECTIONS_FIELD_NUMBER)
	}

	pub fn get_untranslatable_sections(&self, index: i32) -> UntranslatableSection {
		UntranslatableSection::from_msg(self.msg.get_message_at(Self::UNTRANSLATABLE_SECTIONS_FIELD_NUMBER, index))
	}

	pub fn get_namespace_stack_list(&self) -> Vec<NamespaceAlias> {
		self.msg.get_message_list(Self::NAMESPACE_STACK_FIELD_NUMBER).into_iter().map(NamespaceAlias::from_msg).collect()
	}

	pub fn get_namespace_stack_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::NAMESPACE_STACK_FIELD_NUMBER)
	}

	pub fn get_namespace_stack(&self, index: i32) -> NamespaceAlias {
		NamespaceAlias::from_msg(self.msg.get_message_at(Self::NAMESPACE_STACK_FIELD_NUMBER, index))
	}

	pub fn has_source(&self) -> bool {
		self.msg.has_field(Self::SOURCE_FIELD_NUMBER)
	}

	pub fn get_source(&self) -> SourcePosition {
		SourcePosition::from_msg(self.msg.get_message(Self::SOURCE_FIELD_NUMBER))
	}
}

/// `com.android.aapt.Resources.NamespaceAlias` (`aapt.pb.NamespaceAlias`).
#[derive(Clone, Debug, PartialEq)]
pub struct NamespaceAlias {
	msg: Msg,
}

message_common!(NamespaceAlias, NAMESPACE_ALIAS);

impl NamespaceAlias {
	pub const PREFIX_FIELD_NUMBER: i32 = 1;
	pub const PACKAGE_NAME_FIELD_NUMBER: i32 = 2;
	pub const IS_PRIVATE_FIELD_NUMBER: i32 = 3;

	pub fn get_prefix(&self) -> JStr {
		self.msg.get_string(Self::PREFIX_FIELD_NUMBER)
	}

	pub fn get_prefix_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PREFIX_FIELD_NUMBER)
	}

	pub fn get_package_name(&self) -> JStr {
		self.msg.get_string(Self::PACKAGE_NAME_FIELD_NUMBER)
	}

	pub fn get_package_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PACKAGE_NAME_FIELD_NUMBER)
	}

	pub fn get_is_private(&self) -> bool {
		self.msg.get_bool(Self::IS_PRIVATE_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.StyleString` (`aapt.pb.StyleString`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyleString {
	msg: Msg,
}

message_common!(StyleString, STYLE_STRING);

impl StyleString {
	pub const STR_FIELD_NUMBER: i32 = 1;
	pub const SPANS_FIELD_NUMBER: i32 = 2;

	pub fn get_str(&self) -> JStr {
		self.msg.get_string(Self::STR_FIELD_NUMBER)
	}

	pub fn get_str_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::STR_FIELD_NUMBER)
	}

	pub fn get_spans_list(&self) -> Vec<StyleStringSpan> {
		self.msg.get_message_list(Self::SPANS_FIELD_NUMBER).into_iter().map(StyleStringSpan::from_msg).collect()
	}

	pub fn get_spans_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::SPANS_FIELD_NUMBER)
	}

	pub fn get_spans(&self, index: i32) -> StyleStringSpan {
		StyleStringSpan::from_msg(self.msg.get_message_at(Self::SPANS_FIELD_NUMBER, index))
	}
}

/// `com.android.aapt.Resources.StyleString.Span` (`aapt.pb.StyleString.Span`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyleStringSpan {
	msg: Msg,
}

message_common!(StyleStringSpan, STYLE_STRING_SPAN);

impl StyleStringSpan {
	pub const NAME_FIELD_NUMBER: i32 = 1;
	pub const START_INDEX_FIELD_NUMBER: i32 = 2;
	pub const END_INDEX_FIELD_NUMBER: i32 = 3;

	pub fn get_name(&self) -> JStr {
		self.msg.get_string(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_name_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::NAME_FIELD_NUMBER)
	}

	pub fn get_start_index(&self) -> i32 {
		self.msg.get_int(Self::START_INDEX_FIELD_NUMBER)
	}

	pub fn get_end_index(&self) -> i32 {
		self.msg.get_int(Self::END_INDEX_FIELD_NUMBER)
	}
}

/// `com.android.aapt.Resources.UntranslatableSection` (`aapt.pb.UntranslatableSection`).
#[derive(Clone, Debug, PartialEq)]
pub struct UntranslatableSection {
	msg: Msg,
}

message_common!(UntranslatableSection, UNTRANSLATABLE_SECTION);

impl UntranslatableSection {
	pub const START_INDEX_FIELD_NUMBER: i32 = 1;
	pub const END_INDEX_FIELD_NUMBER: i32 = 2;

	pub fn get_start_index(&self) -> i64 {
		self.msg.get_long(Self::START_INDEX_FIELD_NUMBER)
	}

	pub fn get_end_index(&self) -> i64 {
		self.msg.get_long(Self::END_INDEX_FIELD_NUMBER)
	}
}

#[cfg(test)]
mod tests {
	//! Fixtures printed by `testdata/ResourcesGen.java` with the real aapt2-proto 9.2.1-15009934
	//! classes on protobuf-java 3.25.3: the descriptor dump (`resources_descriptor.txt`) and, for
	//! each case of `resources_cases.txt`, `parseFrom(byte[])` (checked equal to
	//! `parseFrom(InputStream)`) with every getter, `getSerializedSize()` and `toString()`
	//! (`resources_expected.txt`).
	use super::*;

	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::fmt::float_to_string;
	use jadx_java::java::io::ByteArrayInputStream;

	const DESCRIPTOR: &str = include_str!("testdata/resources_descriptor.txt");
	const CASES: &str = include_str!("testdata/resources_cases.txt");
	const EXPECTED: &str = include_str!("testdata/resources_expected.txt");

	/// `ResourcesGen.hex`: space-separated hex bytes, `XX*N` = byte repeated N times.
	fn hex(h: &str) -> Vec<u8> {
		let mut out = Vec::new();
		for t in h.split_whitespace() {
			let (b, n) = match t.split_once('*') {
				Some((b, n)) => (b, n.parse::<usize>().unwrap()),
				None => (t, 1),
			};
			let b = u8::from_str_radix(b, 16).unwrap();
			out.extend(std::iter::repeat(b).take(n));
		}
		out
	}

	fn q(s: &str) -> String {
		format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\0', "\\0"))
	}

	fn hex_of(b: &[u8]) -> String {
		let mut s = String::from("0x");
		for x in b {
			s.push_str(&format!("{:02x}", x));
		}
		s
	}

	fn rep<T>(name: &str, count: i32, list: &[T], f: impl Fn(i32) -> String) -> String {
		assert_eq!(list.len() as i32, count, "{}", name);
		let items: Vec<String> = (0..count).map(f).collect();
		format!("{}#{}=[{}]", name, count, items.join(","))
	}

	fn msg_field(name: &str, has: bool, dump: impl FnOnce() -> String, default_size: i32) -> String {
		if has {
			format!("{}?true={}", name, dump())
		} else {
			assert_eq!(default_size, 0, "{}", name);
			format!("{}?false", name)
		}
	}

	fn run<T>(
		data: &[u8],
		from_bytes: fn(&[u8]) -> JResult<T>,
		from_stream: fn(&mut dyn InputStream) -> JResult<T>,
		size: fn(&T) -> i32,
		to_string: fn(&T) -> JStr,
		dump: fn(&T) -> String,
	) -> String {
		let mut input = ByteArrayInputStream::new(data.iter().map(|&b| b as i8).collect());
		let print = |r: JResult<T>| match r {
			Ok(m) => format!("OK {} {} {}", size(&m), dump(&m), to_string(&m)),
			Err(e) => format!("ERR {}", e),
		};
		let streamed = print(from_stream(&mut input));
		let parsed = print(from_bytes(data));
		assert_eq!(streamed, parsed, "parseFrom(InputStream)");
		parsed
	}

	/// `aapt.pb.Configuration` (Configuration.proto), same format.
	fn dump_configuration(c: &Configuration) -> String {
		let e = |v: i32, n: &dyn std::fmt::Display| format!("{}/{}", v, n);
		let p = [
			format!("mcc={}", c.get_mcc()),
			format!("mnc={}", c.get_mnc()),
			format!("locale={}/{}", q(&c.get_locale().to_string()), c.get_locale_bytes().len()),
			format!("layout_direction={}", e(c.get_layout_direction_value(), &c.get_layout_direction())),
			format!("screen_width={}", c.get_screen_width()),
			format!("screen_height={}", c.get_screen_height()),
			format!("screen_width_dp={}", c.get_screen_width_dp()),
			format!("screen_height_dp={}", c.get_screen_height_dp()),
			format!("smallest_screen_width_dp={}", c.get_smallest_screen_width_dp()),
			format!("screen_layout_size={}", e(c.get_screen_layout_size_value(), &c.get_screen_layout_size())),
			format!("screen_layout_long={}", e(c.get_screen_layout_long_value(), &c.get_screen_layout_long())),
			format!("screen_round={}", e(c.get_screen_round_value(), &c.get_screen_round())),
			format!("wide_color_gamut={}", e(c.get_wide_color_gamut_value(), &c.get_wide_color_gamut())),
			format!("hdr={}", e(c.get_hdr_value(), &c.get_hdr())),
			format!("orientation={}", e(c.get_orientation_value(), &c.get_orientation())),
			format!("ui_mode_type={}", e(c.get_ui_mode_type_value(), &c.get_ui_mode_type())),
			format!("ui_mode_night={}", e(c.get_ui_mode_night_value(), &c.get_ui_mode_night())),
			format!("density={}", c.get_density()),
			format!("touchscreen={}", e(c.get_touchscreen_value(), &c.get_touchscreen())),
			format!("keys_hidden={}", e(c.get_keys_hidden_value(), &c.get_keys_hidden())),
			format!("keyboard={}", e(c.get_keyboard_value(), &c.get_keyboard())),
			format!("nav_hidden={}", e(c.get_nav_hidden_value(), &c.get_nav_hidden())),
			format!("navigation={}", e(c.get_navigation_value(), &c.get_navigation())),
			format!("sdk_version={}", c.get_sdk_version()),
			format!("sdk_version_minor={}", c.get_sdk_version_minor()),
			format!("grammatical_gender={}", e(c.get_grammatical_gender_value(), &c.get_grammatical_gender())),
			format!("product={}/{}", q(&c.get_product().to_string()), c.get_product_bytes().len()),
		];
		format!("Configuration{{{}}}", p.join(","))
	}

	// --- generated dumpers: every getter, in the format of `testdata/ResourcesGen.java` ---

	fn dump_string_pool(m: &StringPool) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "data".to_string(), hex_of(&m.get_data())));
		format!("StringPool{{{}}}", p.join(","))
	}

	fn dump_source_position(m: &SourcePosition) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "line_number".to_string(), m.get_line_number().to_string()));
		p.push(format!("{}={}", "column_number".to_string(), m.get_column_number().to_string()));
		format!("SourcePosition{{{}}}", p.join(","))
	}

	fn dump_source(m: &Source) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "path_idx".to_string(), m.get_path_idx().to_string()));
		p.push(msg_field("position", m.has_position(), || dump_source_position(&m.get_position()), m.get_position().get_serialized_size()));
		format!("Source{{{}}}", p.join(","))
	}

	fn dump_tool_fingerprint(m: &ToolFingerprint) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "tool".to_string(), format!("{}/{}", q(&m.get_tool().to_string()), m.get_tool_bytes().len())));
		p.push(format!("{}={}", "version".to_string(), format!("{}/{}", q(&m.get_version().to_string()), m.get_version_bytes().len())));
		format!("ToolFingerprint{{{}}}", p.join(","))
	}

	fn dump_dynamic_ref_table(m: &DynamicRefTable) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("package_id", m.has_package_id(), || dump_package_id(&m.get_package_id()), m.get_package_id().get_serialized_size()));
		p.push(format!("{}={}", "package_name".to_string(), format!("{}/{}", q(&m.get_package_name().to_string()), m.get_package_name_bytes().len())));
		format!("DynamicRefTable{{{}}}", p.join(","))
	}

	fn dump_resource_table(m: &ResourceTable) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source_pool", m.has_source_pool(), || dump_string_pool(&m.get_source_pool()), m.get_source_pool().get_serialized_size()));
		p.push(rep("package", m.get_package_count(), &m.get_package_list(), |i| dump_package(&m.get_package(i))));
		p.push(rep("overlayable", m.get_overlayable_count(), &m.get_overlayable_list(), |i| dump_overlayable(&m.get_overlayable(i))));
		p.push(rep("tool_fingerprint", m.get_tool_fingerprint_count(), &m.get_tool_fingerprint_list(), |i| dump_tool_fingerprint(&m.get_tool_fingerprint(i))));
		p.push(rep("dynamic_ref_table", m.get_dynamic_ref_table_count(), &m.get_dynamic_ref_table_list(), |i| dump_dynamic_ref_table(&m.get_dynamic_ref_table(i))));
		format!("ResourceTable{{{}}}", p.join(","))
	}

	fn dump_package_id(m: &PackageId) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "id".to_string(), m.get_id().to_string()));
		format!("PackageId{{{}}}", p.join(","))
	}

	fn dump_package(m: &Package) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("package_id", m.has_package_id(), || dump_package_id(&m.get_package_id()), m.get_package_id().get_serialized_size()));
		p.push(format!("{}={}", "package_name".to_string(), format!("{}/{}", q(&m.get_package_name().to_string()), m.get_package_name_bytes().len())));
		p.push(rep("type", m.get_type_count(), &m.get_type_list(), |i| dump_type(&m.get_type(i))));
		format!("Package{{{}}}", p.join(","))
	}

	fn dump_type_id(m: &TypeId) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "id".to_string(), m.get_id().to_string()));
		format!("TypeId{{{}}}", p.join(","))
	}

	fn dump_type(m: &Type) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("type_id", m.has_type_id(), || dump_type_id(&m.get_type_id()), m.get_type_id().get_serialized_size()));
		p.push(format!("{}={}", "name".to_string(), format!("{}/{}", q(&m.get_name().to_string()), m.get_name_bytes().len())));
		p.push(rep("entry", m.get_entry_count(), &m.get_entry_list(), |i| dump_entry(&m.get_entry(i))));
		format!("Type{{{}}}", p.join(","))
	}

	fn dump_visibility(m: &Visibility) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "level".to_string(), format!("{}/{}", m.get_level_value(), m.get_level())));
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(format!("{}={}", "staged_api".to_string(), m.get_staged_api().to_string()));
		format!("Visibility{{{}}}", p.join(","))
	}

	fn dump_allow_new(m: &AllowNew) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		format!("AllowNew{{{}}}", p.join(","))
	}

	fn dump_overlayable(m: &Overlayable) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "name".to_string(), format!("{}/{}", q(&m.get_name().to_string()), m.get_name_bytes().len())));
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "actor".to_string(), format!("{}/{}", q(&m.get_actor().to_string()), m.get_actor_bytes().len())));
		format!("Overlayable{{{}}}", p.join(","))
	}

	fn dump_overlayable_item(m: &OverlayableItem) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(rep("policy", m.get_policy_count(), &m.get_policy_list(), |i| format!("{}/{}", m.get_policy_value(i), m.get_policy(i))));
		assert_eq!(m.get_policy_value_list().len() as i32, m.get_policy_count());
		p.push(format!("{}={}", "overlayable_idx".to_string(), m.get_overlayable_idx().to_string()));
		format!("OverlayableItem{{{}}}", p.join(","))
	}

	fn dump_staged_id(m: &StagedId) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "staged_id".to_string(), m.get_staged_id().to_string()));
		format!("StagedId{{{}}}", p.join(","))
	}

	fn dump_entry_id(m: &EntryId) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "id".to_string(), m.get_id().to_string()));
		format!("EntryId{{{}}}", p.join(","))
	}

	fn dump_entry(m: &Entry) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("entry_id", m.has_entry_id(), || dump_entry_id(&m.get_entry_id()), m.get_entry_id().get_serialized_size()));
		p.push(format!("{}={}", "name".to_string(), format!("{}/{}", q(&m.get_name().to_string()), m.get_name_bytes().len())));
		p.push(msg_field("visibility", m.has_visibility(), || dump_visibility(&m.get_visibility()), m.get_visibility().get_serialized_size()));
		p.push(msg_field("allow_new", m.has_allow_new(), || dump_allow_new(&m.get_allow_new()), m.get_allow_new().get_serialized_size()));
		p.push(msg_field("overlayable_item", m.has_overlayable_item(), || dump_overlayable_item(&m.get_overlayable_item()), m.get_overlayable_item().get_serialized_size()));
		p.push(rep("config_value", m.get_config_value_count(), &m.get_config_value_list(), |i| dump_config_value(&m.get_config_value(i))));
		p.push(msg_field("staged_id", m.has_staged_id(), || dump_staged_id(&m.get_staged_id()), m.get_staged_id().get_serialized_size()));
		p.push(rep("flag_disabled_config_value", m.get_flag_disabled_config_value_count(), &m.get_flag_disabled_config_value_list(), |i| dump_config_value(&m.get_flag_disabled_config_value(i))));
		p.push(rep("readwrite_flag_config_value", m.get_readwrite_flag_config_value_count(), &m.get_readwrite_flag_config_value_list(), |i| dump_config_value(&m.get_readwrite_flag_config_value(i))));
		format!("Entry{{{}}}", p.join(","))
	}

	fn dump_config_value(m: &ConfigValue) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("config", m.has_config(), || dump_configuration(&m.get_config()), m.get_config().get_serialized_size()));
		p.push(msg_field("value", m.has_value(), || dump_value(&m.get_value()), m.get_value().get_serialized_size()));
		format!("ConfigValue{{{}}}", p.join(","))
	}

	fn dump_value(m: &Value) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(format!("{}={}", "weak".to_string(), m.get_weak().to_string()));
		p.push(msg_field("item", m.has_item(), || dump_item(&m.get_item()), m.get_item().get_serialized_size()));
		p.push(msg_field("compound_value", m.has_compound_value(), || dump_compound_value(&m.get_compound_value()), m.get_compound_value().get_serialized_size()));
		let c = m.get_value_case();
		p.push(format!("case:value={}/{}", c, c.get_number()));
		format!("Value{{{}}}", p.join(","))
	}

	fn dump_item(m: &Item) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("ref", m.has_ref(), || dump_reference(&m.get_ref()), m.get_ref().get_serialized_size()));
		p.push(msg_field("str", m.has_str(), || dump_string(&m.get_str()), m.get_str().get_serialized_size()));
		p.push(msg_field("raw_str", m.has_raw_str(), || dump_raw_string(&m.get_raw_str()), m.get_raw_str().get_serialized_size()));
		p.push(msg_field("styled_str", m.has_styled_str(), || dump_styled_string(&m.get_styled_str()), m.get_styled_str().get_serialized_size()));
		p.push(msg_field("file", m.has_file(), || dump_file_reference(&m.get_file()), m.get_file().get_serialized_size()));
		p.push(msg_field("id", m.has_id(), || dump_id(&m.get_id()), m.get_id().get_serialized_size()));
		p.push(msg_field("prim", m.has_prim(), || dump_primitive(&m.get_prim()), m.get_prim().get_serialized_size()));
		p.push(format!("{}={}", "flag_status".to_string(), m.get_flag_status().to_string()));
		p.push(format!("{}={}", "flag_negated".to_string(), m.get_flag_negated().to_string()));
		p.push(format!("{}={}", "flag_name".to_string(), format!("{}/{}", q(&m.get_flag_name().to_string()), m.get_flag_name_bytes().len())));
		let c = m.get_value_case();
		p.push(format!("case:value={}/{}", c, c.get_number()));
		format!("Item{{{}}}", p.join(","))
	}

	fn dump_compound_value(m: &CompoundValue) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("attr", m.has_attr(), || dump_attribute(&m.get_attr()), m.get_attr().get_serialized_size()));
		p.push(msg_field("style", m.has_style(), || dump_style(&m.get_style()), m.get_style().get_serialized_size()));
		p.push(msg_field("styleable", m.has_styleable(), || dump_styleable(&m.get_styleable()), m.get_styleable().get_serialized_size()));
		p.push(msg_field("array", m.has_array(), || dump_array(&m.get_array()), m.get_array().get_serialized_size()));
		p.push(msg_field("plural", m.has_plural(), || dump_plural(&m.get_plural()), m.get_plural().get_serialized_size()));
		p.push(msg_field("macro", m.has_macro(), || dump_macro_body(&m.get_macro()), m.get_macro().get_serialized_size()));
		p.push(format!("{}={}", "flag_status".to_string(), m.get_flag_status().to_string()));
		p.push(format!("{}={}", "flag_negated".to_string(), m.get_flag_negated().to_string()));
		p.push(format!("{}={}", "flag_name".to_string(), format!("{}/{}", q(&m.get_flag_name().to_string()), m.get_flag_name_bytes().len())));
		let c = m.get_value_case();
		p.push(format!("case:value={}/{}", c, c.get_number()));
		format!("CompoundValue{{{}}}", p.join(","))
	}

	fn dump_boolean(m: &Boolean) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "value".to_string(), m.get_value().to_string()));
		format!("Boolean{{{}}}", p.join(","))
	}

	fn dump_reference(m: &Reference) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "type".to_string(), format!("{}/{}", m.get_type_value(), m.get_type())));
		p.push(format!("{}={}", "id".to_string(), m.get_id().to_string()));
		p.push(format!("{}={}", "name".to_string(), format!("{}/{}", q(&m.get_name().to_string()), m.get_name_bytes().len())));
		p.push(format!("{}={}", "private".to_string(), m.get_private().to_string()));
		p.push(msg_field("is_dynamic", m.has_is_dynamic(), || dump_boolean(&m.get_is_dynamic()), m.get_is_dynamic().get_serialized_size()));
		p.push(format!("{}={}", "type_flags".to_string(), m.get_type_flags().to_string()));
		p.push(format!("{}={}", "allow_raw".to_string(), m.get_allow_raw().to_string()));
		format!("Reference{{{}}}", p.join(","))
	}

	fn dump_id(m: &Id) -> String {
		let p: Vec<String> = Vec::new();
		format!("Id{{{}}}", p.join(","))
	}

	fn dump_string(m: &String_) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "value".to_string(), format!("{}/{}", q(&m.get_value().to_string()), m.get_value_bytes().len())));
		format!("String{{{}}}", p.join(","))
	}

	fn dump_raw_string(m: &RawString) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "value".to_string(), format!("{}/{}", q(&m.get_value().to_string()), m.get_value_bytes().len())));
		format!("RawString{{{}}}", p.join(","))
	}

	fn dump_styled_string(m: &StyledString) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "value".to_string(), format!("{}/{}", q(&m.get_value().to_string()), m.get_value_bytes().len())));
		p.push(rep("span", m.get_span_count(), &m.get_span_list(), |i| dump_styled_string_span(&m.get_span(i))));
		format!("StyledString{{{}}}", p.join(","))
	}

	fn dump_styled_string_span(m: &StyledStringSpan) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "tag".to_string(), format!("{}/{}", q(&m.get_tag().to_string()), m.get_tag_bytes().len())));
		p.push(format!("{}={}", "first_char".to_string(), m.get_first_char().to_string()));
		p.push(format!("{}={}", "last_char".to_string(), m.get_last_char().to_string()));
		format!("Span{{{}}}", p.join(","))
	}

	fn dump_file_reference(m: &FileReference) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "path".to_string(), format!("{}/{}", q(&m.get_path().to_string()), m.get_path_bytes().len())));
		p.push(format!("{}={}", "type".to_string(), format!("{}/{}", m.get_type_value(), m.get_type())));
		format!("FileReference{{{}}}", p.join(","))
	}

	fn dump_primitive(m: &Primitive) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("null_value", m.has_null_value(), || dump_primitive_null_type(&m.get_null_value()), m.get_null_value().get_serialized_size()));
		p.push(msg_field("empty_value", m.has_empty_value(), || dump_primitive_empty_type(&m.get_empty_value()), m.get_empty_value().get_serialized_size()));
		p.push(format!("{}={}", format!("float_value?{}", m.has_float_value()), float_to_string(m.get_float_value())));
		p.push(format!("{}={}", format!("dimension_value?{}", m.has_dimension_value()), m.get_dimension_value().to_string()));
		p.push(format!("{}={}", format!("fraction_value?{}", m.has_fraction_value()), m.get_fraction_value().to_string()));
		p.push(format!("{}={}", format!("int_decimal_value?{}", m.has_int_decimal_value()), m.get_int_decimal_value().to_string()));
		p.push(format!("{}={}", format!("int_hexadecimal_value?{}", m.has_int_hexadecimal_value()), m.get_int_hexadecimal_value().to_string()));
		p.push(format!("{}={}", format!("boolean_value?{}", m.has_boolean_value()), m.get_boolean_value().to_string()));
		p.push(format!("{}={}", format!("color_argb8_value?{}", m.has_color_argb8_value()), m.get_color_argb8_value().to_string()));
		p.push(format!("{}={}", format!("color_rgb8_value?{}", m.has_color_rgb8_value()), m.get_color_rgb8_value().to_string()));
		p.push(format!("{}={}", format!("color_argb4_value?{}", m.has_color_argb4_value()), m.get_color_argb4_value().to_string()));
		p.push(format!("{}={}", format!("color_rgb4_value?{}", m.has_color_rgb4_value()), m.get_color_rgb4_value().to_string()));
		p.push(format!("{}={}", format!("dimension_value_deprecated?{}", m.has_dimension_value_deprecated()), float_to_string(m.get_dimension_value_deprecated())));
		p.push(format!("{}={}", format!("fraction_value_deprecated?{}", m.has_fraction_value_deprecated()), float_to_string(m.get_fraction_value_deprecated())));
		let c = m.get_oneof_value_case();
		p.push(format!("case:oneof_value={}/{}", c, c.get_number()));
		format!("Primitive{{{}}}", p.join(","))
	}

	fn dump_primitive_null_type(m: &PrimitiveNullType) -> String {
		let p: Vec<String> = Vec::new();
		format!("NullType{{{}}}", p.join(","))
	}

	fn dump_primitive_empty_type(m: &PrimitiveEmptyType) -> String {
		let p: Vec<String> = Vec::new();
		format!("EmptyType{{{}}}", p.join(","))
	}

	fn dump_attribute(m: &Attribute) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "format_flags".to_string(), m.get_format_flags().to_string()));
		p.push(format!("{}={}", "min_int".to_string(), m.get_min_int().to_string()));
		p.push(format!("{}={}", "max_int".to_string(), m.get_max_int().to_string()));
		p.push(rep("symbol", m.get_symbol_count(), &m.get_symbol_list(), |i| dump_attribute_symbol(&m.get_symbol(i))));
		format!("Attribute{{{}}}", p.join(","))
	}

	fn dump_attribute_symbol(m: &AttributeSymbol) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(msg_field("name", m.has_name(), || dump_reference(&m.get_name()), m.get_name().get_serialized_size()));
		p.push(format!("{}={}", "value".to_string(), m.get_value().to_string()));
		p.push(format!("{}={}", "type".to_string(), m.get_type().to_string()));
		format!("Symbol{{{}}}", p.join(","))
	}

	fn dump_style(m: &Style) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("parent", m.has_parent(), || dump_reference(&m.get_parent()), m.get_parent().get_serialized_size()));
		p.push(msg_field("parent_source", m.has_parent_source(), || dump_source(&m.get_parent_source()), m.get_parent_source().get_serialized_size()));
		p.push(rep("entry", m.get_entry_count(), &m.get_entry_list(), |i| dump_style_entry(&m.get_entry(i))));
		format!("Style{{{}}}", p.join(","))
	}

	fn dump_style_entry(m: &StyleEntry) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(msg_field("key", m.has_key(), || dump_reference(&m.get_key()), m.get_key().get_serialized_size()));
		p.push(msg_field("item", m.has_item(), || dump_item(&m.get_item()), m.get_item().get_serialized_size()));
		format!("Entry{{{}}}", p.join(","))
	}

	fn dump_styleable(m: &Styleable) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(rep("entry", m.get_entry_count(), &m.get_entry_list(), |i| dump_styleable_entry(&m.get_entry(i))));
		format!("Styleable{{{}}}", p.join(","))
	}

	fn dump_styleable_entry(m: &StyleableEntry) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(msg_field("attr", m.has_attr(), || dump_reference(&m.get_attr()), m.get_attr().get_serialized_size()));
		format!("Entry{{{}}}", p.join(","))
	}

	fn dump_array(m: &Array) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(rep("element", m.get_element_count(), &m.get_element_list(), |i| dump_array_element(&m.get_element(i))));
		format!("Array{{{}}}", p.join(","))
	}

	fn dump_array_element(m: &ArrayElement) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(msg_field("item", m.has_item(), || dump_item(&m.get_item()), m.get_item().get_serialized_size()));
		format!("Element{{{}}}", p.join(","))
	}

	fn dump_plural(m: &Plural) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(rep("entry", m.get_entry_count(), &m.get_entry_list(), |i| dump_plural_entry(&m.get_entry(i))));
		format!("Plural{{{}}}", p.join(","))
	}

	fn dump_plural_entry(m: &PluralEntry) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("source", m.has_source(), || dump_source(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "comment".to_string(), format!("{}/{}", q(&m.get_comment().to_string()), m.get_comment_bytes().len())));
		p.push(format!("{}={}", "arity".to_string(), format!("{}/{}", m.get_arity_value(), m.get_arity())));
		p.push(msg_field("item", m.has_item(), || dump_item(&m.get_item()), m.get_item().get_serialized_size()));
		format!("Entry{{{}}}", p.join(","))
	}

	fn dump_xml_node(m: &XmlNode) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("element", m.has_element(), || dump_xml_element(&m.get_element()), m.get_element().get_serialized_size()));
		p.push(format!("{}={}", format!("text?{}", m.has_text()), format!("{}/{}", q(&m.get_text().to_string()), m.get_text_bytes().len())));
		p.push(msg_field("source", m.has_source(), || dump_source_position(&m.get_source()), m.get_source().get_serialized_size()));
		let c = m.get_node_case();
		p.push(format!("case:node={}/{}", c, c.get_number()));
		format!("XmlNode{{{}}}", p.join(","))
	}

	fn dump_xml_element(m: &XmlElement) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(rep("namespace_declaration", m.get_namespace_declaration_count(), &m.get_namespace_declaration_list(), |i| dump_xml_namespace(&m.get_namespace_declaration(i))));
		p.push(format!("{}={}", "namespace_uri".to_string(), format!("{}/{}", q(&m.get_namespace_uri().to_string()), m.get_namespace_uri_bytes().len())));
		p.push(format!("{}={}", "name".to_string(), format!("{}/{}", q(&m.get_name().to_string()), m.get_name_bytes().len())));
		p.push(rep("attribute", m.get_attribute_count(), &m.get_attribute_list(), |i| dump_xml_attribute(&m.get_attribute(i))));
		p.push(rep("child", m.get_child_count(), &m.get_child_list(), |i| dump_xml_node(&m.get_child(i))));
		format!("XmlElement{{{}}}", p.join(","))
	}

	fn dump_xml_namespace(m: &XmlNamespace) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "prefix".to_string(), format!("{}/{}", q(&m.get_prefix().to_string()), m.get_prefix_bytes().len())));
		p.push(format!("{}={}", "uri".to_string(), format!("{}/{}", q(&m.get_uri().to_string()), m.get_uri_bytes().len())));
		p.push(msg_field("source", m.has_source(), || dump_source_position(&m.get_source()), m.get_source().get_serialized_size()));
		format!("XmlNamespace{{{}}}", p.join(","))
	}

	fn dump_xml_attribute(m: &XmlAttribute) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "namespace_uri".to_string(), format!("{}/{}", q(&m.get_namespace_uri().to_string()), m.get_namespace_uri_bytes().len())));
		p.push(format!("{}={}", "name".to_string(), format!("{}/{}", q(&m.get_name().to_string()), m.get_name_bytes().len())));
		p.push(format!("{}={}", "value".to_string(), format!("{}/{}", q(&m.get_value().to_string()), m.get_value_bytes().len())));
		p.push(msg_field("source", m.has_source(), || dump_source_position(&m.get_source()), m.get_source().get_serialized_size()));
		p.push(format!("{}={}", "resource_id".to_string(), m.get_resource_id().to_string()));
		p.push(msg_field("compiled_item", m.has_compiled_item(), || dump_item(&m.get_compiled_item()), m.get_compiled_item().get_serialized_size()));
		format!("XmlAttribute{{{}}}", p.join(","))
	}

	fn dump_macro_body(m: &MacroBody) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "raw_string".to_string(), format!("{}/{}", q(&m.get_raw_string().to_string()), m.get_raw_string_bytes().len())));
		p.push(msg_field("style_string", m.has_style_string(), || dump_style_string(&m.get_style_string()), m.get_style_string().get_serialized_size()));
		p.push(rep("untranslatable_sections", m.get_untranslatable_sections_count(), &m.get_untranslatable_sections_list(), |i| dump_untranslatable_section(&m.get_untranslatable_sections(i))));
		p.push(rep("namespace_stack", m.get_namespace_stack_count(), &m.get_namespace_stack_list(), |i| dump_namespace_alias(&m.get_namespace_stack(i))));
		p.push(msg_field("source", m.has_source(), || dump_source_position(&m.get_source()), m.get_source().get_serialized_size()));
		format!("MacroBody{{{}}}", p.join(","))
	}

	fn dump_namespace_alias(m: &NamespaceAlias) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "prefix".to_string(), format!("{}/{}", q(&m.get_prefix().to_string()), m.get_prefix_bytes().len())));
		p.push(format!("{}={}", "package_name".to_string(), format!("{}/{}", q(&m.get_package_name().to_string()), m.get_package_name_bytes().len())));
		p.push(format!("{}={}", "is_private".to_string(), m.get_is_private().to_string()));
		format!("NamespaceAlias{{{}}}", p.join(","))
	}

	fn dump_style_string(m: &StyleString) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "str".to_string(), format!("{}/{}", q(&m.get_str().to_string()), m.get_str_bytes().len())));
		p.push(rep("spans", m.get_spans_count(), &m.get_spans_list(), |i| dump_style_string_span(&m.get_spans(i))));
		format!("StyleString{{{}}}", p.join(","))
	}

	fn dump_style_string_span(m: &StyleStringSpan) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "name".to_string(), format!("{}/{}", q(&m.get_name().to_string()), m.get_name_bytes().len())));
		p.push(format!("{}={}", "start_index".to_string(), m.get_start_index().to_string()));
		p.push(format!("{}={}", "end_index".to_string(), m.get_end_index().to_string()));
		format!("Span{{{}}}", p.join(","))
	}

	fn dump_untranslatable_section(m: &UntranslatableSection) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "start_index".to_string(), m.get_start_index().to_string()));
		p.push(format!("{}={}", "end_index".to_string(), m.get_end_index().to_string()));
		format!("UntranslatableSection{{{}}}", p.join(","))
	}

	/// Parses `data` as the message named like the Java nested class (`Style.Entry`) with both
	/// `parseFrom` forms and prints `OK <size> <dump> <toString>` / `ERR <exception>`.
	fn run_case(ty: &str, data: &[u8]) -> String {
		match ty {
			"StringPool" => run::<StringPool>(data, StringPool::parse_from_bytes, StringPool::parse_from_input_stream, StringPool::get_serialized_size, StringPool::to_jstring, dump_string_pool),
			"SourcePosition" => run::<SourcePosition>(data, SourcePosition::parse_from_bytes, SourcePosition::parse_from_input_stream, SourcePosition::get_serialized_size, SourcePosition::to_jstring, dump_source_position),
			"Source" => run::<Source>(data, Source::parse_from_bytes, Source::parse_from_input_stream, Source::get_serialized_size, Source::to_jstring, dump_source),
			"ToolFingerprint" => run::<ToolFingerprint>(data, ToolFingerprint::parse_from_bytes, ToolFingerprint::parse_from_input_stream, ToolFingerprint::get_serialized_size, ToolFingerprint::to_jstring, dump_tool_fingerprint),
			"DynamicRefTable" => run::<DynamicRefTable>(data, DynamicRefTable::parse_from_bytes, DynamicRefTable::parse_from_input_stream, DynamicRefTable::get_serialized_size, DynamicRefTable::to_jstring, dump_dynamic_ref_table),
			"ResourceTable" => run::<ResourceTable>(data, ResourceTable::parse_from_bytes, ResourceTable::parse_from_input_stream, ResourceTable::get_serialized_size, ResourceTable::to_jstring, dump_resource_table),
			"PackageId" => run::<PackageId>(data, PackageId::parse_from_bytes, PackageId::parse_from_input_stream, PackageId::get_serialized_size, PackageId::to_jstring, dump_package_id),
			"Package" => run::<Package>(data, Package::parse_from_bytes, Package::parse_from_input_stream, Package::get_serialized_size, Package::to_jstring, dump_package),
			"TypeId" => run::<TypeId>(data, TypeId::parse_from_bytes, TypeId::parse_from_input_stream, TypeId::get_serialized_size, TypeId::to_jstring, dump_type_id),
			"Type" => run::<Type>(data, Type::parse_from_bytes, Type::parse_from_input_stream, Type::get_serialized_size, Type::to_jstring, dump_type),
			"Visibility" => run::<Visibility>(data, Visibility::parse_from_bytes, Visibility::parse_from_input_stream, Visibility::get_serialized_size, Visibility::to_jstring, dump_visibility),
			"AllowNew" => run::<AllowNew>(data, AllowNew::parse_from_bytes, AllowNew::parse_from_input_stream, AllowNew::get_serialized_size, AllowNew::to_jstring, dump_allow_new),
			"Overlayable" => run::<Overlayable>(data, Overlayable::parse_from_bytes, Overlayable::parse_from_input_stream, Overlayable::get_serialized_size, Overlayable::to_jstring, dump_overlayable),
			"OverlayableItem" => run::<OverlayableItem>(data, OverlayableItem::parse_from_bytes, OverlayableItem::parse_from_input_stream, OverlayableItem::get_serialized_size, OverlayableItem::to_jstring, dump_overlayable_item),
			"StagedId" => run::<StagedId>(data, StagedId::parse_from_bytes, StagedId::parse_from_input_stream, StagedId::get_serialized_size, StagedId::to_jstring, dump_staged_id),
			"EntryId" => run::<EntryId>(data, EntryId::parse_from_bytes, EntryId::parse_from_input_stream, EntryId::get_serialized_size, EntryId::to_jstring, dump_entry_id),
			"Entry" => run::<Entry>(data, Entry::parse_from_bytes, Entry::parse_from_input_stream, Entry::get_serialized_size, Entry::to_jstring, dump_entry),
			"ConfigValue" => run::<ConfigValue>(data, ConfigValue::parse_from_bytes, ConfigValue::parse_from_input_stream, ConfigValue::get_serialized_size, ConfigValue::to_jstring, dump_config_value),
			"Value" => run::<Value>(data, Value::parse_from_bytes, Value::parse_from_input_stream, Value::get_serialized_size, Value::to_jstring, dump_value),
			"Item" => run::<Item>(data, Item::parse_from_bytes, Item::parse_from_input_stream, Item::get_serialized_size, Item::to_jstring, dump_item),
			"CompoundValue" => run::<CompoundValue>(data, CompoundValue::parse_from_bytes, CompoundValue::parse_from_input_stream, CompoundValue::get_serialized_size, CompoundValue::to_jstring, dump_compound_value),
			"Boolean" => run::<Boolean>(data, Boolean::parse_from_bytes, Boolean::parse_from_input_stream, Boolean::get_serialized_size, Boolean::to_jstring, dump_boolean),
			"Reference" => run::<Reference>(data, Reference::parse_from_bytes, Reference::parse_from_input_stream, Reference::get_serialized_size, Reference::to_jstring, dump_reference),
			"Id" => run::<Id>(data, Id::parse_from_bytes, Id::parse_from_input_stream, Id::get_serialized_size, Id::to_jstring, dump_id),
			"String" => run::<String_>(data, String_::parse_from_bytes, String_::parse_from_input_stream, String_::get_serialized_size, String_::to_jstring, dump_string),
			"RawString" => run::<RawString>(data, RawString::parse_from_bytes, RawString::parse_from_input_stream, RawString::get_serialized_size, RawString::to_jstring, dump_raw_string),
			"StyledString" => run::<StyledString>(data, StyledString::parse_from_bytes, StyledString::parse_from_input_stream, StyledString::get_serialized_size, StyledString::to_jstring, dump_styled_string),
			"StyledString.Span" => run::<StyledStringSpan>(data, StyledStringSpan::parse_from_bytes, StyledStringSpan::parse_from_input_stream, StyledStringSpan::get_serialized_size, StyledStringSpan::to_jstring, dump_styled_string_span),
			"FileReference" => run::<FileReference>(data, FileReference::parse_from_bytes, FileReference::parse_from_input_stream, FileReference::get_serialized_size, FileReference::to_jstring, dump_file_reference),
			"Primitive" => run::<Primitive>(data, Primitive::parse_from_bytes, Primitive::parse_from_input_stream, Primitive::get_serialized_size, Primitive::to_jstring, dump_primitive),
			"Primitive.NullType" => run::<PrimitiveNullType>(data, PrimitiveNullType::parse_from_bytes, PrimitiveNullType::parse_from_input_stream, PrimitiveNullType::get_serialized_size, PrimitiveNullType::to_jstring, dump_primitive_null_type),
			"Primitive.EmptyType" => run::<PrimitiveEmptyType>(data, PrimitiveEmptyType::parse_from_bytes, PrimitiveEmptyType::parse_from_input_stream, PrimitiveEmptyType::get_serialized_size, PrimitiveEmptyType::to_jstring, dump_primitive_empty_type),
			"Attribute" => run::<Attribute>(data, Attribute::parse_from_bytes, Attribute::parse_from_input_stream, Attribute::get_serialized_size, Attribute::to_jstring, dump_attribute),
			"Attribute.Symbol" => run::<AttributeSymbol>(data, AttributeSymbol::parse_from_bytes, AttributeSymbol::parse_from_input_stream, AttributeSymbol::get_serialized_size, AttributeSymbol::to_jstring, dump_attribute_symbol),
			"Style" => run::<Style>(data, Style::parse_from_bytes, Style::parse_from_input_stream, Style::get_serialized_size, Style::to_jstring, dump_style),
			"Style.Entry" => run::<StyleEntry>(data, StyleEntry::parse_from_bytes, StyleEntry::parse_from_input_stream, StyleEntry::get_serialized_size, StyleEntry::to_jstring, dump_style_entry),
			"Styleable" => run::<Styleable>(data, Styleable::parse_from_bytes, Styleable::parse_from_input_stream, Styleable::get_serialized_size, Styleable::to_jstring, dump_styleable),
			"Styleable.Entry" => run::<StyleableEntry>(data, StyleableEntry::parse_from_bytes, StyleableEntry::parse_from_input_stream, StyleableEntry::get_serialized_size, StyleableEntry::to_jstring, dump_styleable_entry),
			"Array" => run::<Array>(data, Array::parse_from_bytes, Array::parse_from_input_stream, Array::get_serialized_size, Array::to_jstring, dump_array),
			"Array.Element" => run::<ArrayElement>(data, ArrayElement::parse_from_bytes, ArrayElement::parse_from_input_stream, ArrayElement::get_serialized_size, ArrayElement::to_jstring, dump_array_element),
			"Plural" => run::<Plural>(data, Plural::parse_from_bytes, Plural::parse_from_input_stream, Plural::get_serialized_size, Plural::to_jstring, dump_plural),
			"Plural.Entry" => run::<PluralEntry>(data, PluralEntry::parse_from_bytes, PluralEntry::parse_from_input_stream, PluralEntry::get_serialized_size, PluralEntry::to_jstring, dump_plural_entry),
			"XmlNode" => run::<XmlNode>(data, XmlNode::parse_from_bytes, XmlNode::parse_from_input_stream, XmlNode::get_serialized_size, XmlNode::to_jstring, dump_xml_node),
			"XmlElement" => run::<XmlElement>(data, XmlElement::parse_from_bytes, XmlElement::parse_from_input_stream, XmlElement::get_serialized_size, XmlElement::to_jstring, dump_xml_element),
			"XmlNamespace" => run::<XmlNamespace>(data, XmlNamespace::parse_from_bytes, XmlNamespace::parse_from_input_stream, XmlNamespace::get_serialized_size, XmlNamespace::to_jstring, dump_xml_namespace),
			"XmlAttribute" => run::<XmlAttribute>(data, XmlAttribute::parse_from_bytes, XmlAttribute::parse_from_input_stream, XmlAttribute::get_serialized_size, XmlAttribute::to_jstring, dump_xml_attribute),
			"MacroBody" => run::<MacroBody>(data, MacroBody::parse_from_bytes, MacroBody::parse_from_input_stream, MacroBody::get_serialized_size, MacroBody::to_jstring, dump_macro_body),
			"NamespaceAlias" => run::<NamespaceAlias>(data, NamespaceAlias::parse_from_bytes, NamespaceAlias::parse_from_input_stream, NamespaceAlias::get_serialized_size, NamespaceAlias::to_jstring, dump_namespace_alias),
			"StyleString" => run::<StyleString>(data, StyleString::parse_from_bytes, StyleString::parse_from_input_stream, StyleString::get_serialized_size, StyleString::to_jstring, dump_style_string),
			"StyleString.Span" => run::<StyleStringSpan>(data, StyleStringSpan::parse_from_bytes, StyleStringSpan::parse_from_input_stream, StyleStringSpan::get_serialized_size, StyleStringSpan::to_jstring, dump_style_string_span),
			"UntranslatableSection" => run::<UntranslatableSection>(data, UntranslatableSection::parse_from_bytes, UntranslatableSection::parse_from_input_stream, UntranslatableSection::get_serialized_size, UntranslatableSection::to_jstring, dump_untranslatable_section),
			_ => panic!("unknown type {}", ty),
		}
	}

	#[test]
	fn cases_match_aapt2_proto() {
		let cases: Vec<&str> = CASES.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
		let expected: Vec<&str> = EXPECTED.lines().collect();
		assert_eq!(cases.len(), expected.len());
		for (case, exp) in cases.iter().zip(expected) {
			let (ty, h) = case.split_once('|').unwrap();
			let got = run_case(ty.trim(), &hex(h)).replace('\\', "\\\\").replace('\n', "\\n");
			assert_eq!(got, exp, "[{}]", case);
		}
	}

	fn type_name(ty: FieldType) -> String {
		match ty {
			FieldType::Double => "DOUBLE".into(),
			FieldType::Float => "FLOAT".into(),
			FieldType::Int64 => "INT64".into(),
			FieldType::UInt64 => "UINT64".into(),
			FieldType::Int32 => "INT32".into(),
			FieldType::Fixed64 => "FIXED64".into(),
			FieldType::Fixed32 => "FIXED32".into(),
			FieldType::Bool => "BOOL".into(),
			FieldType::String => "STRING".into(),
			FieldType::Bytes => "BYTES".into(),
			FieldType::UInt32 => "UINT32".into(),
			FieldType::SFixed32 => "SFIXED32".into(),
			FieldType::SFixed64 => "SFIXED64".into(),
			FieldType::SInt32 => "SINT32".into(),
			FieldType::SInt64 => "SINT64".into(),
			FieldType::Enum(e) => {
				let full = ALL_ENUMS.iter().find(|(_, d)| std::ptr::eq(*d, e)).unwrap().0;
				format!("ENUM:{}", full)
			}
			FieldType::Message(m) => format!("MESSAGE:{}", m.name),
		}
	}

	/// The tables describe exactly the compiled descriptors of the 9.2.1-15009934 classes.
	#[test]
	fn descriptor_matches_aapt2_proto() {
		let mut msgs = String::new();
		for m in ALL_MESSAGES {
			assert_eq!(m.syntax, Syntax::Proto3);
			let oneofs: Vec<&str> = m.oneofs.to_vec();
			msgs.push_str(&format!("message {} oneofs=[{}]\n", m.name, oneofs.join(", ")));
			for f in m.fields {
				msgs.push_str(&format!(
					"  {}={} {}{}{}\n",
					f.name,
					f.number,
					type_name(f.ty),
					if f.repeated { " repeated" } else { "" },
					f.oneof.map(|o| format!(" oneof={}", o)).unwrap_or_default()
				));
			}
		}
		let java_msgs: String =
			DESCRIPTOR.lines().filter(|l| !l.starts_with("enum ")).map(|l| format!("{}\n", l)).collect();
		assert_eq!(msgs, java_msgs);

		let mut enums = String::new();
		for (full, e) in ALL_ENUMS {
			assert!(!e.closed);
			assert_eq!(Some(e.name), full.rsplit('.').next());
			enums.push_str(&format!("enum {} open", full));
			for (n, v) in e.values {
				enums.push_str(&format!(" {}={}", n, v));
			}
			enums.push('\n');
		}
		let mut java_enums: Vec<&str> = DESCRIPTOR.lines().filter(|l| l.starts_with("enum ")).collect();
		let mut rust_enums: Vec<&str> = enums.lines().collect();
		java_enums.sort();
		rust_enums.sort();
		assert_eq!(rust_enums, java_enums);
	}

	/// Texts printed by the real enum / case classes (9.2.1-15009934).
	#[test]
	fn enums_match_aapt2_proto() {
		let e = java_try(|| Ok(PluralArity::Unrecognized.get_number())).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IllegalArgumentException: Can't get the number of an unknown enum value.");
		let e = java_try(|| Ok(PluralArity::value_of("NOPE"))).unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: No enum constant com.android.aapt.Resources.Plural.Arity.NOPE"
		);
		let e = java_try(|| Ok(ItemValueCase::value_of("NOPE"))).unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: No enum constant com.android.aapt.Resources.Item.ValueCase.NOPE"
		);
		assert_eq!(PluralArity::Other.name(), "OTHER");
		assert_eq!(PluralArity::Unrecognized.ordinal(), 6);
		assert_eq!(PluralArity::value_of("FEW"), PluralArity::Few);
		assert_eq!(AttributeFormatFlags::for_number(0xffff), Some(AttributeFormatFlags::Any));
		assert_eq!(AttributeFormatFlags::Flags.get_number(), AttributeFormatFlags::FLAGS_VALUE);
		assert_eq!(AttributeFormatFlags::Any.ordinal(), 1);
		assert_eq!(AttributeFormatFlags::for_number(3), None);
		assert_eq!(ReferenceType::Attribute.to_string(), "ATTRIBUTE");
		let names: Vec<&str> = PrimitiveOneofValueCase::values().iter().map(|c| c.name()).collect();
		assert_eq!(
			format!("[{}]", names.join(", ")),
			"[NULL_VALUE, EMPTY_VALUE, FLOAT_VALUE, DIMENSION_VALUE, FRACTION_VALUE, INT_DECIMAL_VALUE, \
			INT_HEXADECIMAL_VALUE, BOOLEAN_VALUE, COLOR_ARGB8_VALUE, COLOR_RGB8_VALUE, COLOR_ARGB4_VALUE, \
			COLOR_RGB4_VALUE, DIMENSION_VALUE_DEPRECATED, FRACTION_VALUE_DEPRECATED, ONEOFVALUE_NOT_SET]"
		);
		assert_eq!(PrimitiveOneofValueCase::for_number(13), Some(PrimitiveOneofValueCase::DimensionValue));
		assert_eq!(PrimitiveOneofValueCase::for_number(0), Some(PrimitiveOneofValueCase::OneofValueNotSet));
		assert_eq!(PrimitiveOneofValueCase::for_number(15), None);
		assert_eq!(CompoundValueValueCase::Macro.get_number(), 6);
		assert_eq!(XmlNodeNodeCase::NodeNotSet.ordinal(), 2);
		assert_eq!(ValueValueCase::CompoundValue.to_string(), "COMPOUND_VALUE");
	}

	#[test]
	fn wrappers() {
		let d = ResourceTable::get_default_instance();
		assert_eq!(d, ResourceTable::parse_from_bytes(&[]).unwrap());
		assert!(std::ptr::eq(ResourceTable::get_descriptor(), &RESOURCE_TABLE));
		let m = Msg::parse_from_bytes(&ITEM, &hex("3a 05 1d 00 00 80 3f")).unwrap();
		let item = Item::from(m.clone());
		assert_eq!(item.msg(), &m);
		assert!(item.has_prim() && !item.has_ref());
		assert_eq!(item.get_prim().get_float_value(), 1.0);
		let cv = ConfigValue::parse_from_bytes(&hex("0a 03 08 b6 02")).unwrap();
		assert_eq!(cv.get_config().get_mcc(), 310);
		let e = java_try(|| Ok(Plural::get_default_instance().get_entry(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
		let p = OverlayableItem::parse_from_bytes(&hex("1a 02 01 07")).unwrap();
		let e = java_try(|| Ok(p.get_policy(2))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index 2 out of bounds for length 2");
		let e = java_try(|| Ok(p.get_policy_value(-1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index -1 out of bounds for length 2");
		let e = java_try(|| Ok(OverlayableItem::get_default_instance().get_policy(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
		assert_eq!(p.get_policy(1), OverlayableItemPolicy::Oem);
		assert_eq!(p.get_policy_list(), vec![OverlayableItemPolicy::Public, OverlayableItemPolicy::Oem]);
		let e = java_try(|| Ok(Style::get_default_instance().get_entry(-1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: -1");
	}
}
