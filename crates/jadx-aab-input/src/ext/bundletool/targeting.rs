// Ported from bundletool 1.18.3 targeting.proto (com/android/bundle/Targeting.java)
//
// All 28 messages and 4 nested enums of `targeting.proto` (`android.bundle`, proto3; verbatim copy
// in `proto/targeting.proto`), PORTING.md resolved question 19n: the `.proto` transcribed into the
// static `MsgDef` / `EnumDef` tables of the schema-driven `protobuf` subset (fields in declaration
// order, checked against `Targeting.getDescriptor()` of bundletool-1.18.3.jar:
// `testdata/targeting_descriptor.txt`), and one typed wrapper per message with the generated
// getters. Rust names concatenate the Java nested class names inside `Targeting`
// (`Targeting.ScreenDensity.DensityAlias` -> `ScreenDensityDensityAlias`,
// `Targeting.ScreenDensity.DensityOneofCase` -> `ScreenDensityDensityOneofCase`).
// `google.protobuf.Int32Value` (`SdkVersion.min`, `DeviceTierTargeting.value / alternatives`) is
// `crate::ext::protobuf::wrappers::Int32Value`.
//
// Getters follow the generated code: scalar `get_x()`, string `get_x()` + `get_x_bytes()`, enum
// `get_x_value()` + `get_x()` (a number with no constant -> `UNRECOGNIZED`), message `get_x()` (the
// default instance when unset) + `has_x()`, oneof members also `has_x()`, repeated
// `get_x_list()` / `get_x_count()` / `get_x(index)` (string: also `get_x_bytes(index)`), oneof
// `get_<oneof>_case()`. Enums follow the generated `ProtocolMessageEnum` (declared constants +
// `UNRECOGNIZED`), oneof cases the generated `<Oneof>Case` enums (members in declaration order +
// `<ONEOF>_NOT_SET`). Deprecated fields (`ApkTargeting.device_tier_targeting`, ...) keep their
// getters, as the Java ones (`@Deprecated`) do.
//
// jadx-aab-input reaches these messages through `files.proto` (`AssetsDirectoryTargeting`,
// `NativeDirectoryTargeting`, `ApexImageTargeting`) when printing `Files.Assets` /
// `Files.NativeLibraries` with `toString()`; every message of the file is still parsed in full.
//
// The tables, wrappers and test dumpers were generated mechanically from the descriptor dump;
// edit them together.

use std::fmt;

use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::io::InputStream;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JResult, JStr};
use jadx_java::jthrow;

use crate::ext::protobuf::message::{EnumDef, FieldDef, FieldType, Msg, MsgDef, Syntax};
use crate::ext::protobuf::text_format;
use crate::ext::protobuf::wrappers::{Int32Value, INT32_VALUE};
macro_rules! proto_enum {
	(
		$(#[$meta:meta])*
		$name:ident, $def:ident, $simple:literal, $canonical:literal,
		[$(($variant:ident, $cname:literal, $vconst:ident, $num:literal)),* $(,)?]
	) => {
		#[doc = concat!("Descriptor of `", $canonical, "` (`getDescriptor()`); open (proto3).")]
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
					None => jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant {}.{}", $canonical, name),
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

/// A generated `<Oneof>Case` enum: the oneof members in declaration order, then `*_NOT_SET`
/// (number 0).
macro_rules! oneof_case {
	(
		$(#[$meta:meta])*
		$name:ident, $canonical:literal,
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

			/// `valueOf(String)` (`Enum.valueOf`): unwinds `IllegalArgumentException("No enum
			/// constant <canonical name>.<name>")` for an unknown name.
			pub fn value_of(name: &str) -> $name {
				match <$name as JavaEnum>::VALUES.iter().find(|e| e.name() == name) {
					Some(e) => *e,
					None => jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant {}.{}", $canonical, name),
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

/// The typed wrapper of a message: struct over `Msg` plus the `parseFrom` / `toString` /
/// `getSerializedSize` / `getDefaultInstance` / `getDescriptor` members every generated class has.
macro_rules! proto_message {
	(
		$(#[$meta:meta])*
		$name:ident, $def:ident, $full:literal
	) => {
		$(#[$meta])*
		#[derive(Clone, Debug, PartialEq)]
		pub struct $name {
			msg: Msg,
		}

		impl $name {
			#[doc = concat!("Wraps a parsed message of type `", stringify!($def), "` (a `getX()` of a containing message).")]
			pub fn from_msg(msg: Msg) -> $name {
				assert!(std::ptr::eq(msg.def(), &$def), "protobuf: {} is not {}", msg.def().name, $full);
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

// getter generators (used inside `impl M { .. }`) ------------------------------------------------

/// Singular `string`: `getX()` + `getXBytes()`.
macro_rules! string_getters {
	($get:ident, $get_bytes:ident, $n:ident) => {
		pub fn $get(&self) -> JStr {
			self.msg.get_string(Self::$n)
		}

		pub fn $get_bytes(&self) -> Vec<u8> {
			self.msg.get_bytes(Self::$n)
		}
	};
}

/// Singular `bool`: `getX()`.
macro_rules! bool_getter {
	($get:ident, $n:ident) => {
		pub fn $get(&self) -> bool {
			self.msg.get_bool(Self::$n)
		}
	};
}

/// Singular enum: `getXValue()` + `getX()` (`UNRECOGNIZED` for an unknown number).
macro_rules! enum_getters {
	($get:ident, $get_value:ident, $e:ident, $n:ident) => {
		pub fn $get_value(&self) -> i32 {
			self.msg.get_enum_value(Self::$n)
		}

		pub fn $get(&self) -> $e {
			$e::for_number(self.$get_value()).unwrap_or($e::Unrecognized)
		}
	};
}

/// Singular message: `getX()` (default instance when unset) + `hasX()`.
macro_rules! message_getters {
	($get:ident, $has:ident, $m:ident, $n:ident) => {
		pub fn $get(&self) -> $m {
			$m::from_msg(self.msg.get_message(Self::$n))
		}

		pub fn $has(&self) -> bool {
			self.msg.has_field(Self::$n)
		}
	};
}

/// Repeated message: `getXList()`, `getXCount()`, `getX(int)`.
macro_rules! repeated_message_getters {
	($list:ident, $count:ident, $get:ident, $m:ident, $n:ident) => {
		pub fn $list(&self) -> Vec<$m> {
			self.msg.get_message_list(Self::$n).into_iter().map($m::from_msg).collect()
		}

		pub fn $count(&self) -> i32 {
			self.msg.get_repeated_count(Self::$n)
		}

		pub fn $get(&self, index: i32) -> $m {
			$m::from_msg(self.msg.get_message_at(Self::$n, index))
		}
	};
}

/// Repeated `string`: `getXList()`, `getXCount()`, `getX(int)`, `getXBytes(int)`.
macro_rules! repeated_string_getters {
	($list:ident, $count:ident, $get:ident, $get_bytes:ident, $n:ident) => {
		pub fn $list(&self) -> Vec<JStr> {
			self.msg.get_string_list(Self::$n)
		}

		pub fn $count(&self) -> i32 {
			self.msg.get_repeated_count(Self::$n)
		}

		pub fn $get(&self, index: i32) -> JStr {
			self.msg.get_string_at(Self::$n, index)
		}

		pub fn $get_bytes(&self, index: i32) -> Vec<u8> {
			self.msg.get_repeated_at(Self::$n, index).as_bytes().to_vec()
		}
	};
}

/// Singular `int32`: `getX()`.
macro_rules! int_getter {
	($get:ident, $n:ident) => {
		pub fn $get(&self) -> i32 {
			self.msg.get_int(Self::$n)
		}
	};
}

/// Oneof member: `hasX()`.
macro_rules! has_getter {
	($has:ident, $n:ident) => {
		pub fn $has(&self) -> bool {
			self.msg.has_field(Self::$n)
		}
	};
}

// ---------------------------------------------------------------------------------------------
// Enums

proto_enum!(
	/// `Targeting.ScreenDensity.DensityAlias`.
	ScreenDensityDensityAlias, SCREEN_DENSITY_DENSITY_ALIAS_ENUM, "DensityAlias", "com.android.bundle.Targeting.ScreenDensity.DensityAlias", [
	(DensityUnspecified, "DENSITY_UNSPECIFIED", DENSITY_UNSPECIFIED_VALUE, 0),
	(Nodpi, "NODPI", NODPI_VALUE, 1),
	(Ldpi, "LDPI", LDPI_VALUE, 2),
	(Mdpi, "MDPI", MDPI_VALUE, 3),
	(Tvdpi, "TVDPI", TVDPI_VALUE, 4),
	(Hdpi, "HDPI", HDPI_VALUE, 5),
	(Xhdpi, "XHDPI", XHDPI_VALUE, 6),
	(Xxhdpi, "XXHDPI", XXHDPI_VALUE, 7),
	(Xxxhdpi, "XXXHDPI", XXXHDPI_VALUE, 8),
]);

proto_enum!(
	/// `Targeting.TextureCompressionFormat.TextureCompressionFormatAlias`.
	TextureCompressionFormatTextureCompressionFormatAlias, TEXTURE_COMPRESSION_FORMAT_TEXTURE_COMPRESSION_FORMAT_ALIAS_ENUM, "TextureCompressionFormatAlias", "com.android.bundle.Targeting.TextureCompressionFormat.TextureCompressionFormatAlias", [
	(UnspecifiedTextureCompressionFormat, "UNSPECIFIED_TEXTURE_COMPRESSION_FORMAT", UNSPECIFIED_TEXTURE_COMPRESSION_FORMAT_VALUE, 0),
	(Etc1Rgb8, "ETC1_RGB8", ETC1_RGB8_VALUE, 1),
	(Paletted, "PALETTED", PALETTED_VALUE, 2),
	(ThreeDc, "THREE_DC", THREE_DC_VALUE, 3),
	(Atc, "ATC", ATC_VALUE, 4),
	(Latc, "LATC", LATC_VALUE, 5),
	(Dxt1, "DXT1", DXT1_VALUE, 6),
	(S3tc, "S3TC", S3TC_VALUE, 7),
	(Pvrtc, "PVRTC", PVRTC_VALUE, 8),
	(Astc, "ASTC", ASTC_VALUE, 9),
	(Etc2, "ETC2", ETC2_VALUE, 10),
]);

proto_enum!(
	/// `Targeting.Abi.AbiAlias`.
	AbiAbiAlias, ABI_ABI_ALIAS_ENUM, "AbiAlias", "com.android.bundle.Targeting.Abi.AbiAlias", [
	(UnspecifiedCpuArchitecture, "UNSPECIFIED_CPU_ARCHITECTURE", UNSPECIFIED_CPU_ARCHITECTURE_VALUE, 0),
	(Armeabi, "ARMEABI", ARMEABI_VALUE, 1),
	(ArmeabiV7a, "ARMEABI_V7A", ARMEABI_V7A_VALUE, 2),
	(Arm64V8a, "ARM64_V8A", ARM64_V8A_VALUE, 3),
	(X86, "X86", X86_VALUE, 4),
	(X86_64, "X86_64", X86_64_VALUE, 5),
	(Mips, "MIPS", MIPS_VALUE, 6),
	(Mips64, "MIPS64", MIPS64_VALUE, 7),
	(Riscv64, "RISCV64", RISCV64_VALUE, 8),
]);

proto_enum!(
	/// `Targeting.Sanitizer.SanitizerAlias`.
	SanitizerSanitizerAlias, SANITIZER_SANITIZER_ALIAS_ENUM, "SanitizerAlias", "com.android.bundle.Targeting.Sanitizer.SanitizerAlias", [
	(None, "NONE", NONE_VALUE, 0),
	(Hwaddress, "HWADDRESS", HWADDRESS_VALUE, 1),
]);

// ---------------------------------------------------------------------------------------------
// Oneof cases

oneof_case!(
	/// `Targeting.ScreenDensity.DensityOneofCase`.
	ScreenDensityDensityOneofCase, "com.android.bundle.Targeting.ScreenDensity.DensityOneofCase", [
	(DensityAlias, "DENSITY_ALIAS", 1),
	(DensityDpi, "DENSITY_DPI", 2),
], (DensityOneofNotSet, "DENSITYONEOF_NOT_SET"));

// ---------------------------------------------------------------------------------------------
// Descriptors

const fn field(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: None }
}

const fn repeated(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: true, oneof: None }
}

const fn member(name: &'static str, number: i32, ty: FieldType, oneof: usize) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: Some(oneof) }
}

/// `android.bundle.VariantTargeting`.
pub static VARIANT_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.VariantTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		field("sdk_version_targeting", 1, FieldType::Message(&SDK_VERSION_TARGETING)),
		field("abi_targeting", 2, FieldType::Message(&ABI_TARGETING)),
		field("screen_density_targeting", 3, FieldType::Message(&SCREEN_DENSITY_TARGETING)),
		field("multi_abi_targeting", 4, FieldType::Message(&MULTI_ABI_TARGETING)),
		field("texture_compression_format_targeting", 5, FieldType::Message(&TEXTURE_COMPRESSION_FORMAT_TARGETING)),
		field("sdk_runtime_targeting", 6, FieldType::Message(&SDK_RUNTIME_TARGETING)),
	],
	oneofs: &[],
};

/// `android.bundle.ApkTargeting` (field 2 is reserved).
pub static APK_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.ApkTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		field("abi_targeting", 1, FieldType::Message(&ABI_TARGETING)),
		field("language_targeting", 3, FieldType::Message(&LANGUAGE_TARGETING)),
		field("screen_density_targeting", 4, FieldType::Message(&SCREEN_DENSITY_TARGETING)),
		field("sdk_version_targeting", 5, FieldType::Message(&SDK_VERSION_TARGETING)),
		field("texture_compression_format_targeting", 6, FieldType::Message(&TEXTURE_COMPRESSION_FORMAT_TARGETING)),
		field("multi_abi_targeting", 7, FieldType::Message(&MULTI_ABI_TARGETING)),
		field("sanitizer_targeting", 8, FieldType::Message(&SANITIZER_TARGETING)),
		field("device_tier_targeting", 9, FieldType::Message(&DEVICE_TIER_TARGETING)),
		field("country_set_targeting", 10, FieldType::Message(&COUNTRY_SET_TARGETING)),
		field("device_group_targeting", 11, FieldType::Message(&DEVICE_GROUP_TARGETING)),
	],
	oneofs: &[],
};

/// `android.bundle.ModuleTargeting` (field 4 is reserved).
pub static MODULE_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.ModuleTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		field("sdk_version_targeting", 1, FieldType::Message(&SDK_VERSION_TARGETING)),
		repeated("device_feature_targeting", 2, FieldType::Message(&DEVICE_FEATURE_TARGETING)),
		field("user_countries_targeting", 3, FieldType::Message(&USER_COUNTRIES_TARGETING)),
		field("device_group_targeting", 5, FieldType::Message(&DEVICE_GROUP_MODULE_TARGETING)),
	],
	oneofs: &[],
};

/// `android.bundle.AssetModuleTargeting`.
pub static ASSET_MODULE_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.AssetModuleTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		field("user_countries_targeting", 1, FieldType::Message(&USER_COUNTRIES_TARGETING)),
		field("device_group_targeting", 2, FieldType::Message(&DEVICE_GROUP_MODULE_TARGETING)),
	],
	oneofs: &[],
};

/// `android.bundle.UserCountriesTargeting`.
pub static USER_COUNTRIES_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.UserCountriesTargeting",
	syntax: Syntax::Proto3,
	fields: &[repeated("country_codes", 1, FieldType::String), field("exclude", 2, FieldType::Bool)],
	oneofs: &[],
};

/// `android.bundle.ScreenDensity`.
pub static SCREEN_DENSITY: MsgDef = MsgDef {
	name: "android.bundle.ScreenDensity",
	syntax: Syntax::Proto3,
	fields: &[
		member("density_alias", 1, FieldType::Enum(&SCREEN_DENSITY_DENSITY_ALIAS_ENUM), 0),
		member("density_dpi", 2, FieldType::Int32, 0),
	],
	oneofs: &["density_oneof"],
};

/// `android.bundle.SdkVersion`.
pub static SDK_VERSION: MsgDef = MsgDef {
	name: "android.bundle.SdkVersion",
	syntax: Syntax::Proto3,
	fields: &[field("min", 1, FieldType::Message(&INT32_VALUE))],
	oneofs: &[],
};

/// `android.bundle.TextureCompressionFormat`.
pub static TEXTURE_COMPRESSION_FORMAT: MsgDef = MsgDef {
	name: "android.bundle.TextureCompressionFormat",
	syntax: Syntax::Proto3,
	fields: &[field("alias", 1, FieldType::Enum(&TEXTURE_COMPRESSION_FORMAT_TEXTURE_COMPRESSION_FORMAT_ALIAS_ENUM))],
	oneofs: &[],
};

/// `android.bundle.Abi`.
pub static ABI: MsgDef = MsgDef {
	name: "android.bundle.Abi",
	syntax: Syntax::Proto3,
	fields: &[field("alias", 1, FieldType::Enum(&ABI_ABI_ALIAS_ENUM))],
	oneofs: &[],
};

/// `android.bundle.MultiAbi`.
pub static MULTI_ABI: MsgDef = MsgDef {
	name: "android.bundle.MultiAbi",
	syntax: Syntax::Proto3,
	fields: &[repeated("abi", 1, FieldType::Message(&ABI))],
	oneofs: &[],
};

/// `android.bundle.Sanitizer`.
pub static SANITIZER: MsgDef = MsgDef {
	name: "android.bundle.Sanitizer",
	syntax: Syntax::Proto3,
	fields: &[field("alias", 1, FieldType::Enum(&SANITIZER_SANITIZER_ALIAS_ENUM))],
	oneofs: &[],
};

/// `android.bundle.DeviceFeature`.
pub static DEVICE_FEATURE: MsgDef = MsgDef {
	name: "android.bundle.DeviceFeature",
	syntax: Syntax::Proto3,
	fields: &[field("feature_name", 1, FieldType::String), field("feature_version", 2, FieldType::Int32)],
	oneofs: &[],
};

/// `android.bundle.AssetsDirectoryTargeting` (field 2 is reserved).
pub static ASSETS_DIRECTORY_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.AssetsDirectoryTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		field("abi", 1, FieldType::Message(&ABI_TARGETING)),
		field("texture_compression_format", 3, FieldType::Message(&TEXTURE_COMPRESSION_FORMAT_TARGETING)),
		field("language", 4, FieldType::Message(&LANGUAGE_TARGETING)),
		field("device_tier", 5, FieldType::Message(&DEVICE_TIER_TARGETING)),
		field("country_set", 6, FieldType::Message(&COUNTRY_SET_TARGETING)),
		field("device_group", 7, FieldType::Message(&DEVICE_GROUP_TARGETING)),
	],
	oneofs: &[],
};

/// `android.bundle.NativeDirectoryTargeting` (field 2 is reserved).
pub static NATIVE_DIRECTORY_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.NativeDirectoryTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		field("abi", 1, FieldType::Message(&ABI)),
		field("texture_compression_format", 3, FieldType::Message(&TEXTURE_COMPRESSION_FORMAT)),
		field("sanitizer", 4, FieldType::Message(&SANITIZER)),
	],
	oneofs: &[],
};

/// `android.bundle.ApexImageTargeting`.
pub static APEX_IMAGE_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.ApexImageTargeting",
	syntax: Syntax::Proto3,
	fields: &[field("multi_abi", 1, FieldType::Message(&MULTI_ABI_TARGETING))],
	oneofs: &[],
};

/// `android.bundle.AbiTargeting`.
pub static ABI_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.AbiTargeting",
	syntax: Syntax::Proto3,
	fields: &[repeated("value", 1, FieldType::Message(&ABI)), repeated("alternatives", 2, FieldType::Message(&ABI))],
	oneofs: &[],
};

/// `android.bundle.MultiAbiTargeting`.
pub static MULTI_ABI_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.MultiAbiTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("value", 1, FieldType::Message(&MULTI_ABI)),
		repeated("alternatives", 2, FieldType::Message(&MULTI_ABI)),
	],
	oneofs: &[],
};

/// `android.bundle.ScreenDensityTargeting`.
pub static SCREEN_DENSITY_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.ScreenDensityTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("value", 1, FieldType::Message(&SCREEN_DENSITY)),
		repeated("alternatives", 2, FieldType::Message(&SCREEN_DENSITY)),
	],
	oneofs: &[],
};

/// `android.bundle.LanguageTargeting`.
pub static LANGUAGE_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.LanguageTargeting",
	syntax: Syntax::Proto3,
	fields: &[repeated("value", 1, FieldType::String), repeated("alternatives", 2, FieldType::String)],
	oneofs: &[],
};

/// `android.bundle.SdkVersionTargeting`.
pub static SDK_VERSION_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.SdkVersionTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("value", 1, FieldType::Message(&SDK_VERSION)),
		repeated("alternatives", 2, FieldType::Message(&SDK_VERSION)),
	],
	oneofs: &[],
};

/// `android.bundle.TextureCompressionFormatTargeting`.
pub static TEXTURE_COMPRESSION_FORMAT_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.TextureCompressionFormatTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("value", 1, FieldType::Message(&TEXTURE_COMPRESSION_FORMAT)),
		repeated("alternatives", 2, FieldType::Message(&TEXTURE_COMPRESSION_FORMAT)),
	],
	oneofs: &[],
};

/// `android.bundle.SanitizerTargeting`.
pub static SANITIZER_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.SanitizerTargeting",
	syntax: Syntax::Proto3,
	fields: &[repeated("value", 1, FieldType::Message(&SANITIZER))],
	oneofs: &[],
};

/// `android.bundle.DeviceFeatureTargeting`.
pub static DEVICE_FEATURE_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.DeviceFeatureTargeting",
	syntax: Syntax::Proto3,
	fields: &[field("required_feature", 1, FieldType::Message(&DEVICE_FEATURE))],
	oneofs: &[],
};

/// `android.bundle.DeviceTierTargeting` (fields 1 and 2 are reserved).
pub static DEVICE_TIER_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.DeviceTierTargeting",
	syntax: Syntax::Proto3,
	fields: &[
		repeated("value", 3, FieldType::Message(&INT32_VALUE)),
		repeated("alternatives", 4, FieldType::Message(&INT32_VALUE)),
	],
	oneofs: &[],
};

/// `android.bundle.CountrySetTargeting`.
pub static COUNTRY_SET_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.CountrySetTargeting",
	syntax: Syntax::Proto3,
	fields: &[repeated("value", 1, FieldType::String), repeated("alternatives", 2, FieldType::String)],
	oneofs: &[],
};

/// `android.bundle.DeviceGroupTargeting`.
pub static DEVICE_GROUP_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.DeviceGroupTargeting",
	syntax: Syntax::Proto3,
	fields: &[repeated("value", 1, FieldType::String), repeated("alternatives", 2, FieldType::String)],
	oneofs: &[],
};

/// `android.bundle.DeviceGroupModuleTargeting`.
pub static DEVICE_GROUP_MODULE_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.DeviceGroupModuleTargeting",
	syntax: Syntax::Proto3,
	fields: &[repeated("value", 1, FieldType::String)],
	oneofs: &[],
};

/// `android.bundle.SdkRuntimeTargeting`.
pub static SDK_RUNTIME_TARGETING: MsgDef = MsgDef {
	name: "android.bundle.SdkRuntimeTargeting",
	syntax: Syntax::Proto3,
	fields: &[field("requires_sdk_runtime", 1, FieldType::Bool)],
	oneofs: &[],
};

/// Every message of `targeting.proto`, in declaration order.
pub static ALL_MESSAGES: &[&MsgDef] = &[
	&VARIANT_TARGETING,
	&APK_TARGETING,
	&MODULE_TARGETING,
	&ASSET_MODULE_TARGETING,
	&USER_COUNTRIES_TARGETING,
	&SCREEN_DENSITY,
	&SDK_VERSION,
	&TEXTURE_COMPRESSION_FORMAT,
	&ABI,
	&MULTI_ABI,
	&SANITIZER,
	&DEVICE_FEATURE,
	&ASSETS_DIRECTORY_TARGETING,
	&NATIVE_DIRECTORY_TARGETING,
	&APEX_IMAGE_TARGETING,
	&ABI_TARGETING,
	&MULTI_ABI_TARGETING,
	&SCREEN_DENSITY_TARGETING,
	&LANGUAGE_TARGETING,
	&SDK_VERSION_TARGETING,
	&TEXTURE_COMPRESSION_FORMAT_TARGETING,
	&SANITIZER_TARGETING,
	&DEVICE_FEATURE_TARGETING,
	&DEVICE_TIER_TARGETING,
	&COUNTRY_SET_TARGETING,
	&DEVICE_GROUP_TARGETING,
	&DEVICE_GROUP_MODULE_TARGETING,
	&SDK_RUNTIME_TARGETING,
];

/// Every enum of `targeting.proto` with its full name.
pub static ALL_ENUMS: &[(&str, &EnumDef)] = &[
	("android.bundle.ScreenDensity.DensityAlias", &SCREEN_DENSITY_DENSITY_ALIAS_ENUM),
	(
		"android.bundle.TextureCompressionFormat.TextureCompressionFormatAlias",
		&TEXTURE_COMPRESSION_FORMAT_TEXTURE_COMPRESSION_FORMAT_ALIAS_ENUM,
	),
	("android.bundle.Abi.AbiAlias", &ABI_ABI_ALIAS_ENUM),
	("android.bundle.Sanitizer.SanitizerAlias", &SANITIZER_SANITIZER_ALIAS_ENUM),
];

// ---------------------------------------------------------------------------------------------
// Messages

proto_message!(
	/// `com.android.bundle.Targeting.VariantTargeting`.
	VariantTargeting, VARIANT_TARGETING, "android.bundle.VariantTargeting"
);

impl VariantTargeting {
	pub const SDK_VERSION_TARGETING_FIELD_NUMBER: i32 = 1;
	pub const ABI_TARGETING_FIELD_NUMBER: i32 = 2;
	pub const SCREEN_DENSITY_TARGETING_FIELD_NUMBER: i32 = 3;
	pub const MULTI_ABI_TARGETING_FIELD_NUMBER: i32 = 4;
	pub const TEXTURE_COMPRESSION_FORMAT_TARGETING_FIELD_NUMBER: i32 = 5;
	pub const SDK_RUNTIME_TARGETING_FIELD_NUMBER: i32 = 6;

	message_getters!(
		get_sdk_version_targeting,
		has_sdk_version_targeting,
		SdkVersionTargeting,
		SDK_VERSION_TARGETING_FIELD_NUMBER
	);
	message_getters!(get_abi_targeting, has_abi_targeting, AbiTargeting, ABI_TARGETING_FIELD_NUMBER);
	message_getters!(
		get_screen_density_targeting,
		has_screen_density_targeting,
		ScreenDensityTargeting,
		SCREEN_DENSITY_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_multi_abi_targeting,
		has_multi_abi_targeting,
		MultiAbiTargeting,
		MULTI_ABI_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_texture_compression_format_targeting,
		has_texture_compression_format_targeting,
		TextureCompressionFormatTargeting,
		TEXTURE_COMPRESSION_FORMAT_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_sdk_runtime_targeting,
		has_sdk_runtime_targeting,
		SdkRuntimeTargeting,
		SDK_RUNTIME_TARGETING_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.ApkTargeting`.
	ApkTargeting, APK_TARGETING, "android.bundle.ApkTargeting"
);

impl ApkTargeting {
	pub const ABI_TARGETING_FIELD_NUMBER: i32 = 1;
	pub const LANGUAGE_TARGETING_FIELD_NUMBER: i32 = 3;
	pub const SCREEN_DENSITY_TARGETING_FIELD_NUMBER: i32 = 4;
	pub const SDK_VERSION_TARGETING_FIELD_NUMBER: i32 = 5;
	pub const TEXTURE_COMPRESSION_FORMAT_TARGETING_FIELD_NUMBER: i32 = 6;
	pub const MULTI_ABI_TARGETING_FIELD_NUMBER: i32 = 7;
	pub const SANITIZER_TARGETING_FIELD_NUMBER: i32 = 8;
	pub const DEVICE_TIER_TARGETING_FIELD_NUMBER: i32 = 9;
	pub const COUNTRY_SET_TARGETING_FIELD_NUMBER: i32 = 10;
	pub const DEVICE_GROUP_TARGETING_FIELD_NUMBER: i32 = 11;

	message_getters!(get_abi_targeting, has_abi_targeting, AbiTargeting, ABI_TARGETING_FIELD_NUMBER);
	message_getters!(
		get_language_targeting,
		has_language_targeting,
		LanguageTargeting,
		LANGUAGE_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_screen_density_targeting,
		has_screen_density_targeting,
		ScreenDensityTargeting,
		SCREEN_DENSITY_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_sdk_version_targeting,
		has_sdk_version_targeting,
		SdkVersionTargeting,
		SDK_VERSION_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_texture_compression_format_targeting,
		has_texture_compression_format_targeting,
		TextureCompressionFormatTargeting,
		TEXTURE_COMPRESSION_FORMAT_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_multi_abi_targeting,
		has_multi_abi_targeting,
		MultiAbiTargeting,
		MULTI_ABI_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_sanitizer_targeting,
		has_sanitizer_targeting,
		SanitizerTargeting,
		SANITIZER_TARGETING_FIELD_NUMBER
	);
	// `@Deprecated` in the generated class (`[deprecated = true]`).
	message_getters!(
		get_device_tier_targeting,
		has_device_tier_targeting,
		DeviceTierTargeting,
		DEVICE_TIER_TARGETING_FIELD_NUMBER
	);
	// `@Deprecated` in the generated class (`[deprecated = true]`).
	message_getters!(
		get_country_set_targeting,
		has_country_set_targeting,
		CountrySetTargeting,
		COUNTRY_SET_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_device_group_targeting,
		has_device_group_targeting,
		DeviceGroupTargeting,
		DEVICE_GROUP_TARGETING_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.ModuleTargeting`.
	ModuleTargeting, MODULE_TARGETING, "android.bundle.ModuleTargeting"
);

impl ModuleTargeting {
	pub const SDK_VERSION_TARGETING_FIELD_NUMBER: i32 = 1;
	pub const DEVICE_FEATURE_TARGETING_FIELD_NUMBER: i32 = 2;
	pub const USER_COUNTRIES_TARGETING_FIELD_NUMBER: i32 = 3;
	pub const DEVICE_GROUP_TARGETING_FIELD_NUMBER: i32 = 5;

	message_getters!(
		get_sdk_version_targeting,
		has_sdk_version_targeting,
		SdkVersionTargeting,
		SDK_VERSION_TARGETING_FIELD_NUMBER
	);
	repeated_message_getters!(
		get_device_feature_targeting_list,
		get_device_feature_targeting_count,
		get_device_feature_targeting,
		DeviceFeatureTargeting,
		DEVICE_FEATURE_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_user_countries_targeting,
		has_user_countries_targeting,
		UserCountriesTargeting,
		USER_COUNTRIES_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_device_group_targeting,
		has_device_group_targeting,
		DeviceGroupModuleTargeting,
		DEVICE_GROUP_TARGETING_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.AssetModuleTargeting`.
	AssetModuleTargeting, ASSET_MODULE_TARGETING, "android.bundle.AssetModuleTargeting"
);

impl AssetModuleTargeting {
	pub const USER_COUNTRIES_TARGETING_FIELD_NUMBER: i32 = 1;
	pub const DEVICE_GROUP_TARGETING_FIELD_NUMBER: i32 = 2;

	message_getters!(
		get_user_countries_targeting,
		has_user_countries_targeting,
		UserCountriesTargeting,
		USER_COUNTRIES_TARGETING_FIELD_NUMBER
	);
	message_getters!(
		get_device_group_targeting,
		has_device_group_targeting,
		DeviceGroupModuleTargeting,
		DEVICE_GROUP_TARGETING_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.UserCountriesTargeting`.
	UserCountriesTargeting, USER_COUNTRIES_TARGETING, "android.bundle.UserCountriesTargeting"
);

impl UserCountriesTargeting {
	pub const COUNTRY_CODES_FIELD_NUMBER: i32 = 1;
	pub const EXCLUDE_FIELD_NUMBER: i32 = 2;

	repeated_string_getters!(
		get_country_codes_list,
		get_country_codes_count,
		get_country_codes,
		get_country_codes_bytes,
		COUNTRY_CODES_FIELD_NUMBER
	);
	bool_getter!(get_exclude, EXCLUDE_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.ScreenDensity`.
	ScreenDensity, SCREEN_DENSITY, "android.bundle.ScreenDensity"
);

impl ScreenDensity {
	pub const DENSITY_ALIAS_FIELD_NUMBER: i32 = 1;
	pub const DENSITY_DPI_FIELD_NUMBER: i32 = 2;

	has_getter!(has_density_alias, DENSITY_ALIAS_FIELD_NUMBER);
	enum_getters!(get_density_alias, get_density_alias_value, ScreenDensityDensityAlias, DENSITY_ALIAS_FIELD_NUMBER);
	has_getter!(has_density_dpi, DENSITY_DPI_FIELD_NUMBER);
	int_getter!(get_density_dpi, DENSITY_DPI_FIELD_NUMBER);

	/// `getDensityOneofCase()`.
	pub fn get_density_oneof_case(&self) -> ScreenDensityDensityOneofCase {
		ScreenDensityDensityOneofCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}
}

proto_message!(
	/// `com.android.bundle.Targeting.SdkVersion`.
	SdkVersion, SDK_VERSION, "android.bundle.SdkVersion"
);

impl SdkVersion {
	pub const MIN_FIELD_NUMBER: i32 = 1;

	message_getters!(get_min, has_min, Int32Value, MIN_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.TextureCompressionFormat`.
	TextureCompressionFormat, TEXTURE_COMPRESSION_FORMAT, "android.bundle.TextureCompressionFormat"
);

impl TextureCompressionFormat {
	pub const ALIAS_FIELD_NUMBER: i32 = 1;

	enum_getters!(
		get_alias,
		get_alias_value,
		TextureCompressionFormatTextureCompressionFormatAlias,
		ALIAS_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.Abi`.
	Abi, ABI, "android.bundle.Abi"
);

impl Abi {
	pub const ALIAS_FIELD_NUMBER: i32 = 1;

	enum_getters!(get_alias, get_alias_value, AbiAbiAlias, ALIAS_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.MultiAbi`.
	MultiAbi, MULTI_ABI, "android.bundle.MultiAbi"
);

impl MultiAbi {
	pub const ABI_FIELD_NUMBER: i32 = 1;

	repeated_message_getters!(get_abi_list, get_abi_count, get_abi, Abi, ABI_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.Sanitizer`.
	Sanitizer, SANITIZER, "android.bundle.Sanitizer"
);

impl Sanitizer {
	pub const ALIAS_FIELD_NUMBER: i32 = 1;

	enum_getters!(get_alias, get_alias_value, SanitizerSanitizerAlias, ALIAS_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.DeviceFeature`.
	DeviceFeature, DEVICE_FEATURE, "android.bundle.DeviceFeature"
);

impl DeviceFeature {
	pub const FEATURE_NAME_FIELD_NUMBER: i32 = 1;
	pub const FEATURE_VERSION_FIELD_NUMBER: i32 = 2;

	string_getters!(get_feature_name, get_feature_name_bytes, FEATURE_NAME_FIELD_NUMBER);
	int_getter!(get_feature_version, FEATURE_VERSION_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.AssetsDirectoryTargeting`.
	AssetsDirectoryTargeting, ASSETS_DIRECTORY_TARGETING, "android.bundle.AssetsDirectoryTargeting"
);

impl AssetsDirectoryTargeting {
	pub const ABI_FIELD_NUMBER: i32 = 1;
	pub const TEXTURE_COMPRESSION_FORMAT_FIELD_NUMBER: i32 = 3;
	pub const LANGUAGE_FIELD_NUMBER: i32 = 4;
	pub const DEVICE_TIER_FIELD_NUMBER: i32 = 5;
	pub const COUNTRY_SET_FIELD_NUMBER: i32 = 6;
	pub const DEVICE_GROUP_FIELD_NUMBER: i32 = 7;

	message_getters!(get_abi, has_abi, AbiTargeting, ABI_FIELD_NUMBER);
	message_getters!(
		get_texture_compression_format,
		has_texture_compression_format,
		TextureCompressionFormatTargeting,
		TEXTURE_COMPRESSION_FORMAT_FIELD_NUMBER
	);
	message_getters!(get_language, has_language, LanguageTargeting, LANGUAGE_FIELD_NUMBER);
	// `@Deprecated` in the generated class (`[deprecated = true]`).
	message_getters!(get_device_tier, has_device_tier, DeviceTierTargeting, DEVICE_TIER_FIELD_NUMBER);
	// `@Deprecated` in the generated class (`[deprecated = true]`).
	message_getters!(get_country_set, has_country_set, CountrySetTargeting, COUNTRY_SET_FIELD_NUMBER);
	message_getters!(get_device_group, has_device_group, DeviceGroupTargeting, DEVICE_GROUP_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.NativeDirectoryTargeting`.
	NativeDirectoryTargeting, NATIVE_DIRECTORY_TARGETING, "android.bundle.NativeDirectoryTargeting"
);

impl NativeDirectoryTargeting {
	pub const ABI_FIELD_NUMBER: i32 = 1;
	pub const TEXTURE_COMPRESSION_FORMAT_FIELD_NUMBER: i32 = 3;
	pub const SANITIZER_FIELD_NUMBER: i32 = 4;

	message_getters!(get_abi, has_abi, Abi, ABI_FIELD_NUMBER);
	message_getters!(
		get_texture_compression_format,
		has_texture_compression_format,
		TextureCompressionFormat,
		TEXTURE_COMPRESSION_FORMAT_FIELD_NUMBER
	);
	message_getters!(get_sanitizer, has_sanitizer, Sanitizer, SANITIZER_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.ApexImageTargeting`.
	ApexImageTargeting, APEX_IMAGE_TARGETING, "android.bundle.ApexImageTargeting"
);

impl ApexImageTargeting {
	pub const MULTI_ABI_FIELD_NUMBER: i32 = 1;

	message_getters!(get_multi_abi, has_multi_abi, MultiAbiTargeting, MULTI_ABI_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.AbiTargeting`.
	AbiTargeting, ABI_TARGETING, "android.bundle.AbiTargeting"
);

impl AbiTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_message_getters!(get_value_list, get_value_count, get_value, Abi, VALUE_FIELD_NUMBER);
	repeated_message_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		Abi,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.MultiAbiTargeting`.
	MultiAbiTargeting, MULTI_ABI_TARGETING, "android.bundle.MultiAbiTargeting"
);

impl MultiAbiTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_message_getters!(get_value_list, get_value_count, get_value, MultiAbi, VALUE_FIELD_NUMBER);
	repeated_message_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		MultiAbi,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.ScreenDensityTargeting`.
	ScreenDensityTargeting, SCREEN_DENSITY_TARGETING, "android.bundle.ScreenDensityTargeting"
);

impl ScreenDensityTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_message_getters!(get_value_list, get_value_count, get_value, ScreenDensity, VALUE_FIELD_NUMBER);
	repeated_message_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		ScreenDensity,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.LanguageTargeting`.
	LanguageTargeting, LANGUAGE_TARGETING, "android.bundle.LanguageTargeting"
);

impl LanguageTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_string_getters!(get_value_list, get_value_count, get_value, get_value_bytes, VALUE_FIELD_NUMBER);
	repeated_string_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		get_alternatives_bytes,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.SdkVersionTargeting`.
	SdkVersionTargeting, SDK_VERSION_TARGETING, "android.bundle.SdkVersionTargeting"
);

impl SdkVersionTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_message_getters!(get_value_list, get_value_count, get_value, SdkVersion, VALUE_FIELD_NUMBER);
	repeated_message_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		SdkVersion,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.TextureCompressionFormatTargeting`.
	TextureCompressionFormatTargeting, TEXTURE_COMPRESSION_FORMAT_TARGETING, "android.bundle.TextureCompressionFormatTargeting"
);

impl TextureCompressionFormatTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_message_getters!(get_value_list, get_value_count, get_value, TextureCompressionFormat, VALUE_FIELD_NUMBER);
	repeated_message_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		TextureCompressionFormat,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.SanitizerTargeting`.
	SanitizerTargeting, SANITIZER_TARGETING, "android.bundle.SanitizerTargeting"
);

impl SanitizerTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;

	repeated_message_getters!(get_value_list, get_value_count, get_value, Sanitizer, VALUE_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.DeviceFeatureTargeting`.
	DeviceFeatureTargeting, DEVICE_FEATURE_TARGETING, "android.bundle.DeviceFeatureTargeting"
);

impl DeviceFeatureTargeting {
	pub const REQUIRED_FEATURE_FIELD_NUMBER: i32 = 1;

	message_getters!(get_required_feature, has_required_feature, DeviceFeature, REQUIRED_FEATURE_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.DeviceTierTargeting`.
	DeviceTierTargeting, DEVICE_TIER_TARGETING, "android.bundle.DeviceTierTargeting"
);

impl DeviceTierTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 3;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 4;

	repeated_message_getters!(get_value_list, get_value_count, get_value, Int32Value, VALUE_FIELD_NUMBER);
	repeated_message_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		Int32Value,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.CountrySetTargeting`.
	CountrySetTargeting, COUNTRY_SET_TARGETING, "android.bundle.CountrySetTargeting"
);

impl CountrySetTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_string_getters!(get_value_list, get_value_count, get_value, get_value_bytes, VALUE_FIELD_NUMBER);
	repeated_string_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		get_alternatives_bytes,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.DeviceGroupTargeting`.
	DeviceGroupTargeting, DEVICE_GROUP_TARGETING, "android.bundle.DeviceGroupTargeting"
);

impl DeviceGroupTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const ALTERNATIVES_FIELD_NUMBER: i32 = 2;

	repeated_string_getters!(get_value_list, get_value_count, get_value, get_value_bytes, VALUE_FIELD_NUMBER);
	repeated_string_getters!(
		get_alternatives_list,
		get_alternatives_count,
		get_alternatives,
		get_alternatives_bytes,
		ALTERNATIVES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Targeting.DeviceGroupModuleTargeting`.
	DeviceGroupModuleTargeting, DEVICE_GROUP_MODULE_TARGETING, "android.bundle.DeviceGroupModuleTargeting"
);

impl DeviceGroupModuleTargeting {
	pub const VALUE_FIELD_NUMBER: i32 = 1;

	repeated_string_getters!(get_value_list, get_value_count, get_value, get_value_bytes, VALUE_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Targeting.SdkRuntimeTargeting`.
	SdkRuntimeTargeting, SDK_RUNTIME_TARGETING, "android.bundle.SdkRuntimeTargeting"
);

impl SdkRuntimeTargeting {
	pub const REQUIRES_SDK_RUNTIME_FIELD_NUMBER: i32 = 1;

	bool_getter!(get_requires_sdk_runtime, REQUIRES_SDK_RUNTIME_FIELD_NUMBER);
}

#[cfg(test)]
mod tests {
	//! Fixtures printed by `testdata/TargetingGen.java` with the real bundletool 1.18.3 classes on
	//! protobuf-java 3.25.3: the descriptor dump (`targeting_descriptor.txt`) and, for each case of
	//! `targeting_cases.txt`, `parseFrom(byte[])` (checked equal to `parseFrom(InputStream)`) with
	//! every getter, `getSerializedSize()` and `toString()` (`targeting_expected.txt`).
	use super::*;

	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::io::ByteArrayInputStream;

	const DESCRIPTOR: &str = include_str!("testdata/targeting_descriptor.txt");
	const CASES: &str = include_str!("testdata/targeting_cases.txt");
	const EXPECTED: &str = include_str!("testdata/targeting_expected.txt");

	/// `TargetingGen.hex`: space-separated hex bytes, `XX*N` = byte repeated N times.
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

	// --- generated dumpers: every getter, in the format of `testdata/TargetingGen.java` ---

	fn dump_variant_targeting(m: &VariantTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field(
			"sdk_version_targeting",
			m.has_sdk_version_targeting(),
			|| dump_sdk_version_targeting(&m.get_sdk_version_targeting()),
			m.get_sdk_version_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"abi_targeting",
			m.has_abi_targeting(),
			|| dump_abi_targeting(&m.get_abi_targeting()),
			m.get_abi_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"screen_density_targeting",
			m.has_screen_density_targeting(),
			|| dump_screen_density_targeting(&m.get_screen_density_targeting()),
			m.get_screen_density_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"multi_abi_targeting",
			m.has_multi_abi_targeting(),
			|| dump_multi_abi_targeting(&m.get_multi_abi_targeting()),
			m.get_multi_abi_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"texture_compression_format_targeting",
			m.has_texture_compression_format_targeting(),
			|| dump_texture_compression_format_targeting(&m.get_texture_compression_format_targeting()),
			m.get_texture_compression_format_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"sdk_runtime_targeting",
			m.has_sdk_runtime_targeting(),
			|| dump_sdk_runtime_targeting(&m.get_sdk_runtime_targeting()),
			m.get_sdk_runtime_targeting().get_serialized_size(),
		));
		format!("VariantTargeting{{{}}}", p.join(","))
	}

	fn dump_apk_targeting(m: &ApkTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field(
			"abi_targeting",
			m.has_abi_targeting(),
			|| dump_abi_targeting(&m.get_abi_targeting()),
			m.get_abi_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"language_targeting",
			m.has_language_targeting(),
			|| dump_language_targeting(&m.get_language_targeting()),
			m.get_language_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"screen_density_targeting",
			m.has_screen_density_targeting(),
			|| dump_screen_density_targeting(&m.get_screen_density_targeting()),
			m.get_screen_density_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"sdk_version_targeting",
			m.has_sdk_version_targeting(),
			|| dump_sdk_version_targeting(&m.get_sdk_version_targeting()),
			m.get_sdk_version_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"texture_compression_format_targeting",
			m.has_texture_compression_format_targeting(),
			|| dump_texture_compression_format_targeting(&m.get_texture_compression_format_targeting()),
			m.get_texture_compression_format_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"multi_abi_targeting",
			m.has_multi_abi_targeting(),
			|| dump_multi_abi_targeting(&m.get_multi_abi_targeting()),
			m.get_multi_abi_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"sanitizer_targeting",
			m.has_sanitizer_targeting(),
			|| dump_sanitizer_targeting(&m.get_sanitizer_targeting()),
			m.get_sanitizer_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"device_tier_targeting",
			m.has_device_tier_targeting(),
			|| dump_device_tier_targeting(&m.get_device_tier_targeting()),
			m.get_device_tier_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"country_set_targeting",
			m.has_country_set_targeting(),
			|| dump_country_set_targeting(&m.get_country_set_targeting()),
			m.get_country_set_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"device_group_targeting",
			m.has_device_group_targeting(),
			|| dump_device_group_targeting(&m.get_device_group_targeting()),
			m.get_device_group_targeting().get_serialized_size(),
		));
		format!("ApkTargeting{{{}}}", p.join(","))
	}

	fn dump_module_targeting(m: &ModuleTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field(
			"sdk_version_targeting",
			m.has_sdk_version_targeting(),
			|| dump_sdk_version_targeting(&m.get_sdk_version_targeting()),
			m.get_sdk_version_targeting().get_serialized_size(),
		));
		let l = m.get_device_feature_targeting_list();
		p.push(rep("device_feature_targeting", m.get_device_feature_targeting_count(), &l, |i| {
			assert_eq!(m.get_device_feature_targeting(i), l[i as usize]);
			dump_device_feature_targeting(&l[i as usize])
		}));
		p.push(msg_field(
			"user_countries_targeting",
			m.has_user_countries_targeting(),
			|| dump_user_countries_targeting(&m.get_user_countries_targeting()),
			m.get_user_countries_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"device_group_targeting",
			m.has_device_group_targeting(),
			|| dump_device_group_module_targeting(&m.get_device_group_targeting()),
			m.get_device_group_targeting().get_serialized_size(),
		));
		format!("ModuleTargeting{{{}}}", p.join(","))
	}

	fn dump_asset_module_targeting(m: &AssetModuleTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field(
			"user_countries_targeting",
			m.has_user_countries_targeting(),
			|| dump_user_countries_targeting(&m.get_user_countries_targeting()),
			m.get_user_countries_targeting().get_serialized_size(),
		));
		p.push(msg_field(
			"device_group_targeting",
			m.has_device_group_targeting(),
			|| dump_device_group_module_targeting(&m.get_device_group_targeting()),
			m.get_device_group_targeting().get_serialized_size(),
		));
		format!("AssetModuleTargeting{{{}}}", p.join(","))
	}

	fn dump_user_countries_targeting(m: &UserCountriesTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_country_codes_list();
		p.push(rep("country_codes", m.get_country_codes_count(), &l, |i| {
			assert_eq!(m.get_country_codes(i), l[i as usize]);
			assert_eq!(m.get_country_codes_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		p.push(format!("{}={}", "exclude".to_string(), m.get_exclude().to_string()));
		format!("UserCountriesTargeting{{{}}}", p.join(","))
	}

	fn dump_screen_density(m: &ScreenDensity) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!(
			"{}={}",
			format!("density_alias?{}", m.has_density_alias()),
			format!("{}/{}", m.get_density_alias_value(), m.get_density_alias())
		));
		p.push(format!("{}={}", format!("density_dpi?{}", m.has_density_dpi()), m.get_density_dpi().to_string()));
		let c = m.get_density_oneof_case();
		p.push(format!("case:density_oneof={}/{}", c, c.get_number()));
		format!("ScreenDensity{{{}}}", p.join(","))
	}

	fn dump_sdk_version(m: &SdkVersion) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("min", m.has_min(), || dump_int32_value(&m.get_min()), m.get_min().get_serialized_size()));
		format!("SdkVersion{{{}}}", p.join(","))
	}

	fn dump_texture_compression_format(m: &TextureCompressionFormat) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "alias".to_string(), format!("{}/{}", m.get_alias_value(), m.get_alias())));
		format!("TextureCompressionFormat{{{}}}", p.join(","))
	}

	fn dump_abi(m: &Abi) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "alias".to_string(), format!("{}/{}", m.get_alias_value(), m.get_alias())));
		format!("Abi{{{}}}", p.join(","))
	}

	fn dump_multi_abi(m: &MultiAbi) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_abi_list();
		p.push(rep("abi", m.get_abi_count(), &l, |i| {
			assert_eq!(m.get_abi(i), l[i as usize]);
			dump_abi(&l[i as usize])
		}));
		format!("MultiAbi{{{}}}", p.join(","))
	}

	fn dump_sanitizer(m: &Sanitizer) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "alias".to_string(), format!("{}/{}", m.get_alias_value(), m.get_alias())));
		format!("Sanitizer{{{}}}", p.join(","))
	}

	fn dump_device_feature(m: &DeviceFeature) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!(
			"{}={}",
			"feature_name".to_string(),
			format!("{}/{}", q(&m.get_feature_name().to_string()), m.get_feature_name_bytes().len())
		));
		p.push(format!("{}={}", "feature_version".to_string(), m.get_feature_version().to_string()));
		format!("DeviceFeature{{{}}}", p.join(","))
	}

	fn dump_assets_directory_targeting(m: &AssetsDirectoryTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("abi", m.has_abi(), || dump_abi_targeting(&m.get_abi()), m.get_abi().get_serialized_size()));
		p.push(msg_field(
			"texture_compression_format",
			m.has_texture_compression_format(),
			|| dump_texture_compression_format_targeting(&m.get_texture_compression_format()),
			m.get_texture_compression_format().get_serialized_size(),
		));
		p.push(msg_field(
			"language",
			m.has_language(),
			|| dump_language_targeting(&m.get_language()),
			m.get_language().get_serialized_size(),
		));
		p.push(msg_field(
			"device_tier",
			m.has_device_tier(),
			|| dump_device_tier_targeting(&m.get_device_tier()),
			m.get_device_tier().get_serialized_size(),
		));
		p.push(msg_field(
			"country_set",
			m.has_country_set(),
			|| dump_country_set_targeting(&m.get_country_set()),
			m.get_country_set().get_serialized_size(),
		));
		p.push(msg_field(
			"device_group",
			m.has_device_group(),
			|| dump_device_group_targeting(&m.get_device_group()),
			m.get_device_group().get_serialized_size(),
		));
		format!("AssetsDirectoryTargeting{{{}}}", p.join(","))
	}

	fn dump_native_directory_targeting(m: &NativeDirectoryTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field("abi", m.has_abi(), || dump_abi(&m.get_abi()), m.get_abi().get_serialized_size()));
		p.push(msg_field(
			"texture_compression_format",
			m.has_texture_compression_format(),
			|| dump_texture_compression_format(&m.get_texture_compression_format()),
			m.get_texture_compression_format().get_serialized_size(),
		));
		p.push(msg_field(
			"sanitizer",
			m.has_sanitizer(),
			|| dump_sanitizer(&m.get_sanitizer()),
			m.get_sanitizer().get_serialized_size(),
		));
		format!("NativeDirectoryTargeting{{{}}}", p.join(","))
	}

	fn dump_apex_image_targeting(m: &ApexImageTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field(
			"multi_abi",
			m.has_multi_abi(),
			|| dump_multi_abi_targeting(&m.get_multi_abi()),
			m.get_multi_abi().get_serialized_size(),
		));
		format!("ApexImageTargeting{{{}}}", p.join(","))
	}

	fn dump_abi_targeting(m: &AbiTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			dump_abi(&l[i as usize])
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			dump_abi(&l[i as usize])
		}));
		format!("AbiTargeting{{{}}}", p.join(","))
	}

	fn dump_multi_abi_targeting(m: &MultiAbiTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			dump_multi_abi(&l[i as usize])
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			dump_multi_abi(&l[i as usize])
		}));
		format!("MultiAbiTargeting{{{}}}", p.join(","))
	}

	fn dump_screen_density_targeting(m: &ScreenDensityTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			dump_screen_density(&l[i as usize])
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			dump_screen_density(&l[i as usize])
		}));
		format!("ScreenDensityTargeting{{{}}}", p.join(","))
	}

	fn dump_language_targeting(m: &LanguageTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			assert_eq!(m.get_value_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			assert_eq!(m.get_alternatives_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		format!("LanguageTargeting{{{}}}", p.join(","))
	}

	fn dump_sdk_version_targeting(m: &SdkVersionTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			dump_sdk_version(&l[i as usize])
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			dump_sdk_version(&l[i as usize])
		}));
		format!("SdkVersionTargeting{{{}}}", p.join(","))
	}

	fn dump_texture_compression_format_targeting(m: &TextureCompressionFormatTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			dump_texture_compression_format(&l[i as usize])
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			dump_texture_compression_format(&l[i as usize])
		}));
		format!("TextureCompressionFormatTargeting{{{}}}", p.join(","))
	}

	fn dump_sanitizer_targeting(m: &SanitizerTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			dump_sanitizer(&l[i as usize])
		}));
		format!("SanitizerTargeting{{{}}}", p.join(","))
	}

	fn dump_device_feature_targeting(m: &DeviceFeatureTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(msg_field(
			"required_feature",
			m.has_required_feature(),
			|| dump_device_feature(&m.get_required_feature()),
			m.get_required_feature().get_serialized_size(),
		));
		format!("DeviceFeatureTargeting{{{}}}", p.join(","))
	}

	fn dump_device_tier_targeting(m: &DeviceTierTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			dump_int32_value(&l[i as usize])
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			dump_int32_value(&l[i as usize])
		}));
		format!("DeviceTierTargeting{{{}}}", p.join(","))
	}

	fn dump_country_set_targeting(m: &CountrySetTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			assert_eq!(m.get_value_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			assert_eq!(m.get_alternatives_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		format!("CountrySetTargeting{{{}}}", p.join(","))
	}

	fn dump_device_group_targeting(m: &DeviceGroupTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			assert_eq!(m.get_value_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		let l = m.get_alternatives_list();
		p.push(rep("alternatives", m.get_alternatives_count(), &l, |i| {
			assert_eq!(m.get_alternatives(i), l[i as usize]);
			assert_eq!(m.get_alternatives_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		format!("DeviceGroupTargeting{{{}}}", p.join(","))
	}

	fn dump_device_group_module_targeting(m: &DeviceGroupModuleTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		let l = m.get_value_list();
		p.push(rep("value", m.get_value_count(), &l, |i| {
			assert_eq!(m.get_value(i), l[i as usize]);
			assert_eq!(m.get_value_bytes(i), l[i as usize].to_string().into_bytes());
			q(&l[i as usize].to_string())
		}));
		format!("DeviceGroupModuleTargeting{{{}}}", p.join(","))
	}

	fn dump_sdk_runtime_targeting(m: &SdkRuntimeTargeting) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "requires_sdk_runtime".to_string(), m.get_requires_sdk_runtime().to_string()));
		format!("SdkRuntimeTargeting{{{}}}", p.join(","))
	}

	fn dump_int32_value(m: &Int32Value) -> String {
		let mut p: Vec<String> = Vec::new();
		p.push(format!("{}={}", "value".to_string(), m.get_value().to_string()));
		format!("Int32Value{{{}}}", p.join(","))
	}

	/// Parses `data` as the message named like the Java nested class with both `parseFrom` forms
	/// and prints `OK <size> <dump> <toString>` / `ERR <exception>`.
	fn run_case(ty: &str, data: &[u8]) -> String {
		match ty {
			"VariantTargeting" => run::<VariantTargeting>(
				data,
				VariantTargeting::parse_from_bytes,
				VariantTargeting::parse_from_input_stream,
				VariantTargeting::get_serialized_size,
				VariantTargeting::to_jstring,
				dump_variant_targeting,
			),
			"ApkTargeting" => run::<ApkTargeting>(
				data,
				ApkTargeting::parse_from_bytes,
				ApkTargeting::parse_from_input_stream,
				ApkTargeting::get_serialized_size,
				ApkTargeting::to_jstring,
				dump_apk_targeting,
			),
			"ModuleTargeting" => run::<ModuleTargeting>(
				data,
				ModuleTargeting::parse_from_bytes,
				ModuleTargeting::parse_from_input_stream,
				ModuleTargeting::get_serialized_size,
				ModuleTargeting::to_jstring,
				dump_module_targeting,
			),
			"AssetModuleTargeting" => run::<AssetModuleTargeting>(
				data,
				AssetModuleTargeting::parse_from_bytes,
				AssetModuleTargeting::parse_from_input_stream,
				AssetModuleTargeting::get_serialized_size,
				AssetModuleTargeting::to_jstring,
				dump_asset_module_targeting,
			),
			"UserCountriesTargeting" => run::<UserCountriesTargeting>(
				data,
				UserCountriesTargeting::parse_from_bytes,
				UserCountriesTargeting::parse_from_input_stream,
				UserCountriesTargeting::get_serialized_size,
				UserCountriesTargeting::to_jstring,
				dump_user_countries_targeting,
			),
			"ScreenDensity" => run::<ScreenDensity>(
				data,
				ScreenDensity::parse_from_bytes,
				ScreenDensity::parse_from_input_stream,
				ScreenDensity::get_serialized_size,
				ScreenDensity::to_jstring,
				dump_screen_density,
			),
			"SdkVersion" => run::<SdkVersion>(
				data,
				SdkVersion::parse_from_bytes,
				SdkVersion::parse_from_input_stream,
				SdkVersion::get_serialized_size,
				SdkVersion::to_jstring,
				dump_sdk_version,
			),
			"TextureCompressionFormat" => run::<TextureCompressionFormat>(
				data,
				TextureCompressionFormat::parse_from_bytes,
				TextureCompressionFormat::parse_from_input_stream,
				TextureCompressionFormat::get_serialized_size,
				TextureCompressionFormat::to_jstring,
				dump_texture_compression_format,
			),
			"Abi" => run::<Abi>(
				data,
				Abi::parse_from_bytes,
				Abi::parse_from_input_stream,
				Abi::get_serialized_size,
				Abi::to_jstring,
				dump_abi,
			),
			"MultiAbi" => run::<MultiAbi>(
				data,
				MultiAbi::parse_from_bytes,
				MultiAbi::parse_from_input_stream,
				MultiAbi::get_serialized_size,
				MultiAbi::to_jstring,
				dump_multi_abi,
			),
			"Sanitizer" => run::<Sanitizer>(
				data,
				Sanitizer::parse_from_bytes,
				Sanitizer::parse_from_input_stream,
				Sanitizer::get_serialized_size,
				Sanitizer::to_jstring,
				dump_sanitizer,
			),
			"DeviceFeature" => run::<DeviceFeature>(
				data,
				DeviceFeature::parse_from_bytes,
				DeviceFeature::parse_from_input_stream,
				DeviceFeature::get_serialized_size,
				DeviceFeature::to_jstring,
				dump_device_feature,
			),
			"AssetsDirectoryTargeting" => run::<AssetsDirectoryTargeting>(
				data,
				AssetsDirectoryTargeting::parse_from_bytes,
				AssetsDirectoryTargeting::parse_from_input_stream,
				AssetsDirectoryTargeting::get_serialized_size,
				AssetsDirectoryTargeting::to_jstring,
				dump_assets_directory_targeting,
			),
			"NativeDirectoryTargeting" => run::<NativeDirectoryTargeting>(
				data,
				NativeDirectoryTargeting::parse_from_bytes,
				NativeDirectoryTargeting::parse_from_input_stream,
				NativeDirectoryTargeting::get_serialized_size,
				NativeDirectoryTargeting::to_jstring,
				dump_native_directory_targeting,
			),
			"ApexImageTargeting" => run::<ApexImageTargeting>(
				data,
				ApexImageTargeting::parse_from_bytes,
				ApexImageTargeting::parse_from_input_stream,
				ApexImageTargeting::get_serialized_size,
				ApexImageTargeting::to_jstring,
				dump_apex_image_targeting,
			),
			"AbiTargeting" => run::<AbiTargeting>(
				data,
				AbiTargeting::parse_from_bytes,
				AbiTargeting::parse_from_input_stream,
				AbiTargeting::get_serialized_size,
				AbiTargeting::to_jstring,
				dump_abi_targeting,
			),
			"MultiAbiTargeting" => run::<MultiAbiTargeting>(
				data,
				MultiAbiTargeting::parse_from_bytes,
				MultiAbiTargeting::parse_from_input_stream,
				MultiAbiTargeting::get_serialized_size,
				MultiAbiTargeting::to_jstring,
				dump_multi_abi_targeting,
			),
			"ScreenDensityTargeting" => run::<ScreenDensityTargeting>(
				data,
				ScreenDensityTargeting::parse_from_bytes,
				ScreenDensityTargeting::parse_from_input_stream,
				ScreenDensityTargeting::get_serialized_size,
				ScreenDensityTargeting::to_jstring,
				dump_screen_density_targeting,
			),
			"LanguageTargeting" => run::<LanguageTargeting>(
				data,
				LanguageTargeting::parse_from_bytes,
				LanguageTargeting::parse_from_input_stream,
				LanguageTargeting::get_serialized_size,
				LanguageTargeting::to_jstring,
				dump_language_targeting,
			),
			"SdkVersionTargeting" => run::<SdkVersionTargeting>(
				data,
				SdkVersionTargeting::parse_from_bytes,
				SdkVersionTargeting::parse_from_input_stream,
				SdkVersionTargeting::get_serialized_size,
				SdkVersionTargeting::to_jstring,
				dump_sdk_version_targeting,
			),
			"TextureCompressionFormatTargeting" => run::<TextureCompressionFormatTargeting>(
				data,
				TextureCompressionFormatTargeting::parse_from_bytes,
				TextureCompressionFormatTargeting::parse_from_input_stream,
				TextureCompressionFormatTargeting::get_serialized_size,
				TextureCompressionFormatTargeting::to_jstring,
				dump_texture_compression_format_targeting,
			),
			"SanitizerTargeting" => run::<SanitizerTargeting>(
				data,
				SanitizerTargeting::parse_from_bytes,
				SanitizerTargeting::parse_from_input_stream,
				SanitizerTargeting::get_serialized_size,
				SanitizerTargeting::to_jstring,
				dump_sanitizer_targeting,
			),
			"DeviceFeatureTargeting" => run::<DeviceFeatureTargeting>(
				data,
				DeviceFeatureTargeting::parse_from_bytes,
				DeviceFeatureTargeting::parse_from_input_stream,
				DeviceFeatureTargeting::get_serialized_size,
				DeviceFeatureTargeting::to_jstring,
				dump_device_feature_targeting,
			),
			"DeviceTierTargeting" => run::<DeviceTierTargeting>(
				data,
				DeviceTierTargeting::parse_from_bytes,
				DeviceTierTargeting::parse_from_input_stream,
				DeviceTierTargeting::get_serialized_size,
				DeviceTierTargeting::to_jstring,
				dump_device_tier_targeting,
			),
			"CountrySetTargeting" => run::<CountrySetTargeting>(
				data,
				CountrySetTargeting::parse_from_bytes,
				CountrySetTargeting::parse_from_input_stream,
				CountrySetTargeting::get_serialized_size,
				CountrySetTargeting::to_jstring,
				dump_country_set_targeting,
			),
			"DeviceGroupTargeting" => run::<DeviceGroupTargeting>(
				data,
				DeviceGroupTargeting::parse_from_bytes,
				DeviceGroupTargeting::parse_from_input_stream,
				DeviceGroupTargeting::get_serialized_size,
				DeviceGroupTargeting::to_jstring,
				dump_device_group_targeting,
			),
			"DeviceGroupModuleTargeting" => run::<DeviceGroupModuleTargeting>(
				data,
				DeviceGroupModuleTargeting::parse_from_bytes,
				DeviceGroupModuleTargeting::parse_from_input_stream,
				DeviceGroupModuleTargeting::get_serialized_size,
				DeviceGroupModuleTargeting::to_jstring,
				dump_device_group_module_targeting,
			),
			"SdkRuntimeTargeting" => run::<SdkRuntimeTargeting>(
				data,
				SdkRuntimeTargeting::parse_from_bytes,
				SdkRuntimeTargeting::parse_from_input_stream,
				SdkRuntimeTargeting::get_serialized_size,
				SdkRuntimeTargeting::to_jstring,
				dump_sdk_runtime_targeting,
			),
			_ => panic!("unknown type {}", ty),
		}
	}

	#[test]
	fn cases_match_bundletool() {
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
			FieldType::Int32 => "INT32".into(),
			FieldType::Bool => "BOOL".into(),
			FieldType::String => "STRING".into(),
			FieldType::Enum(e) => {
				let full = ALL_ENUMS.iter().find(|(_, d)| std::ptr::eq(*d, e)).unwrap().0;
				format!("ENUM:{}", full)
			}
			FieldType::Message(m) => format!("MESSAGE:{}", m.name),
			_ => panic!("type not used by targeting.proto"),
		}
	}

	/// The tables describe exactly the compiled descriptors of the bundletool 1.18.3 classes
	/// (messages in declaration order, each followed by its nested enums).
	#[test]
	fn descriptor_matches_bundletool() {
		let mut out = String::new();
		for m in ALL_MESSAGES {
			assert_eq!(m.syntax, Syntax::Proto3);
			out.push_str(&format!("message {} oneofs=[{}]\n", m.name, m.oneofs.join(", ")));
			for f in m.fields {
				out.push_str(&format!(
					"  {}={} {}{}{}\n",
					f.name,
					f.number,
					type_name(f.ty),
					if f.repeated { " repeated" } else { "" },
					f.oneof.map(|o| format!(" oneof={}", o)).unwrap_or_default()
				));
			}
			for (full, e) in ALL_ENUMS {
				if full.rsplit_once('.').unwrap().0 != m.name {
					continue;
				}
				assert!(!e.closed);
				assert_eq!(Some(e.name), full.rsplit('.').next());
				out.push_str(&format!("enum {} open", full));
				for (n, v) in e.values {
					out.push_str(&format!(" {}={}", n, v));
				}
				out.push('\n');
			}
		}
		assert_eq!(out, DESCRIPTOR);
	}

	/// Texts printed by the real enum / case classes (bundletool 1.18.3).
	#[test]
	fn enums_match_bundletool() {
		let e = java_try(|| Ok(AbiAbiAlias::Unrecognized.get_number())).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IllegalArgumentException: Can't get the number of an unknown enum value.");
		let e = java_try(|| Ok(ScreenDensityDensityAlias::value_of("NOPE"))).unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: No enum constant com.android.bundle.Targeting.ScreenDensity.DensityAlias.NOPE"
		);
		let e = java_try(|| Ok(ScreenDensityDensityOneofCase::value_of("NOPE"))).unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: No enum constant com.android.bundle.Targeting.ScreenDensity.DensityOneofCase.NOPE"
		);
		let names: Vec<&str> = AbiAbiAlias::values().iter().map(|v| v.name()).collect();
		assert_eq!(
			format!("[{}]", names.join(", ")),
			"[UNSPECIFIED_CPU_ARCHITECTURE, ARMEABI, ARMEABI_V7A, ARM64_V8A, X86, X86_64, MIPS, MIPS64, RISCV64, \
			UNRECOGNIZED]"
		);
		assert_eq!(AbiAbiAlias::Unrecognized.ordinal(), 9);
		assert_eq!(AbiAbiAlias::for_number(9), None);
		assert_eq!(AbiAbiAlias::for_number(5), Some(AbiAbiAlias::X86_64));
		assert_eq!(AbiAbiAlias::value_of("ARM64_V8A").get_number(), AbiAbiAlias::ARM64_V8A_VALUE);
		assert_eq!(SanitizerSanitizerAlias::None.to_string(), "NONE");
		assert_eq!(SanitizerSanitizerAlias::value_of("UNRECOGNIZED"), SanitizerSanitizerAlias::Unrecognized);
		assert_eq!(
			TextureCompressionFormatTextureCompressionFormatAlias::Etc2.get_number(),
			TextureCompressionFormatTextureCompressionFormatAlias::ETC2_VALUE
		);
		assert_eq!(ScreenDensityDensityAlias::Xxxhdpi.ordinal(), 8);
		let names: Vec<&str> = ScreenDensityDensityOneofCase::values().iter().map(|c| c.name()).collect();
		assert_eq!(format!("[{}]", names.join(", ")), "[DENSITY_ALIAS, DENSITY_DPI, DENSITYONEOF_NOT_SET]");
		assert_eq!(
			ScreenDensityDensityOneofCase::for_number(0),
			Some(ScreenDensityDensityOneofCase::DensityOneofNotSet)
		);
		assert_eq!(ScreenDensityDensityOneofCase::for_number(3), None);
		assert_eq!(ScreenDensityDensityOneofCase::DensityDpi.get_number(), 2);
		assert_eq!(ScreenDensityDensityOneofCase::DensityOneofNotSet.ordinal(), 2);
		assert!(std::ptr::eq(AbiAbiAlias::get_descriptor(), &ABI_ABI_ALIAS_ENUM));
	}

	/// `IndexOutOfBoundsException` texts of the generated repeated getters (protobuf-java 3.25.3
	/// lists), default instances and the `files.proto` entry points.
	#[test]
	fn getters_and_defaults() {
		let t = AbiTargeting::parse_from_bytes(&hex("0a 02 08 03")).unwrap();
		let e = java_try(|| Ok(t.get_value(1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index 1 out of bounds for length 1");
		let e = java_try(|| Ok(t.get_alternatives(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
		assert_eq!(t.get_value(0).get_alias(), AbiAbiAlias::Arm64V8a);
		let l = LanguageTargeting::parse_from_bytes(&hex("0a 02 65 6e")).unwrap();
		let e = java_try(|| Ok(l.get_alternatives(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
		assert_eq!(l.get_value_bytes(0), b"en".to_vec());

		let d = ScreenDensity::get_default_instance();
		assert_eq!(d, ScreenDensity::parse_from_bytes(&[]).unwrap());
		assert_eq!(d.get_density_oneof_case(), ScreenDensityDensityOneofCase::DensityOneofNotSet);
		assert_eq!(d.get_density_alias(), ScreenDensityDensityAlias::DensityUnspecified);
		assert!(std::ptr::eq(ScreenDensity::get_descriptor(), &SCREEN_DENSITY));
		let s = SdkVersion::parse_from_bytes(&hex("0a 02 08 15")).unwrap();
		assert!(s.has_min());
		assert_eq!(s.get_min().get_value(), 21);
		assert_eq!(SdkVersion::get_default_instance().get_min(), Int32Value::get_default_instance());

		let m = Msg::parse_from_bytes(&NATIVE_DIRECTORY_TARGETING, &hex("0a 02 08 02 22 02 08 01")).unwrap();
		let n = NativeDirectoryTargeting::from(m.clone());
		assert_eq!(n.msg(), &m);
		assert_eq!(n.get_abi().get_alias(), AbiAbiAlias::ArmeabiV7a);
		assert_eq!(n.get_sanitizer().get_alias(), SanitizerSanitizerAlias::Hwaddress);
		assert_eq!(n.to_jstring().to_string(), "abi {\n  alias: ARMEABI_V7A\n}\nsanitizer {\n  alias: HWADDRESS\n}\n");
		assert_eq!(n.get_serialized_size(), 8);
		let a = AssetsDirectoryTargeting::parse_from_bytes(&hex("2a 06 1a 02 08 01 22 00")).unwrap();
		assert_eq!(a.get_device_tier().get_value(0).get_value(), 1);
		assert_eq!(a.get_device_tier().get_alternatives_count(), 1);
		assert!(!a.has_abi());
		assert_eq!(
			ApexImageTargeting::get_default_instance().get_multi_abi(),
			MultiAbiTargeting::get_default_instance()
		);
	}
}
