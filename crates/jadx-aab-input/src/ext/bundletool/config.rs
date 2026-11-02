// Ported from bundletool 1.18.3 config.proto (com/android/bundle/Config.java)
//
// All 21 messages and 10 nested enums of `config.proto` (`android.bundle`, proto3; verbatim copy in
// `proto/config.proto`), PORTING.md resolved question 19n: the `.proto` transcribed into the static
// `MsgDef` / `EnumDef` tables of the schema-driven `protobuf` subset (fields in declaration order,
// checked against `Config.getDescriptor()` of bundletool-1.18.3.jar: same names, numbers, types;
// `CollapsedResourceNames` declares `no_collapse_resource_types = 4` before
// `deduplicate_resource_entries = 3`), and one typed wrapper per message with the generated
// getters. Rust names concatenate the Java nested class names inside `Config`
// (`Config.ResourceOptimizations.ResourceTypeAndName` → `ResourceOptimizationsResourceTypeAndName`,
// `Config.SplitDimension.Value` → `SplitDimensionValue`).
//
// Each enum follows the generated `ProtocolMessageEnum`: the declared constants plus
// `UNRECOGNIZED` (last ordinal), `getNumber()` throwing `IllegalArgumentException("Can't get the
// number of an unknown enum value.")` for `UNRECOGNIZED`, `forNumber(int)` (`None` = null) and
// `X_VALUE` constants. The typed getter `getX()` maps a number with no constant (proto3 enums are
// open) to `UNRECOGNIZED`; `getXValue()` returns the raw number.
//
// jadx-aab-input only calls `BundleConfig.parseFrom(InputStream)` + `toString()`
// (`ProtoBundleConfigResContainerFactory`); every message of the file is still parsed in full.

use std::fmt;

use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::io::InputStream;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JResult, JStr};
use jadx_java::jthrow;

use crate::ext::protobuf::message::{EnumDef, FieldDef, FieldType, Msg, MsgDef, Syntax};
use crate::ext::protobuf::text_format;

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

// ---------------------------------------------------------------------------------------------
// Enums

proto_enum!(
	/// `Config.BundleConfig.BundleType`.
	BundleConfigBundleType, BUNDLE_CONFIG_BUNDLE_TYPE_ENUM, "BundleType", "com.android.bundle.Config.BundleConfig.BundleType", [
	(Regular, "REGULAR", REGULAR_VALUE, 0),
	(Apex, "APEX", APEX_VALUE, 1),
	(AssetOnly, "ASSET_ONLY", ASSET_ONLY_VALUE, 2),
]);

proto_enum!(
	/// `Config.Compression.AssetModuleCompression`.
	CompressionAssetModuleCompression, COMPRESSION_ASSET_MODULE_COMPRESSION_ENUM, "AssetModuleCompression",
	"com.android.bundle.Config.Compression.AssetModuleCompression", [
	(Unspecified, "UNSPECIFIED", UNSPECIFIED_VALUE, 0),
	(Uncompressed, "UNCOMPRESSED", UNCOMPRESSED_VALUE, 1),
	(Compressed, "COMPRESSED", COMPRESSED_VALUE, 2),
]);

proto_enum!(
	/// `Config.Compression.ApkCompressionAlgorithm`.
	CompressionApkCompressionAlgorithm, COMPRESSION_APK_COMPRESSION_ALGORITHM_ENUM, "ApkCompressionAlgorithm",
	"com.android.bundle.Config.Compression.ApkCompressionAlgorithm", [
	(DefaultApkCompressionAlgorithm, "DEFAULT_APK_COMPRESSION_ALGORITHM", DEFAULT_APK_COMPRESSION_ALGORITHM_VALUE, 0),
	(P7zip, "P7ZIP", P7ZIP_VALUE, 1),
]);

proto_enum!(
	/// `Config.Optimizations.InjectMinSdkSetting`.
	OptimizationsInjectMinSdkSetting, OPTIMIZATIONS_INJECT_MIN_SDK_SETTING_ENUM, "InjectMinSdkSetting",
	"com.android.bundle.Config.Optimizations.InjectMinSdkSetting", [
	(Unspecified, "UNSPECIFIED", UNSPECIFIED_VALUE, 0),
	(Disabled, "DISABLED", DISABLED_VALUE, 1),
	(Enabled, "ENABLED", ENABLED_VALUE, 2),
]);

proto_enum!(
	/// `Config.ResourceOptimizations.SparseEncoding` (number 1, formerly `ENFORCED`, is reserved).
	ResourceOptimizationsSparseEncoding, RESOURCE_OPTIMIZATIONS_SPARSE_ENCODING_ENUM, "SparseEncoding",
	"com.android.bundle.Config.ResourceOptimizations.SparseEncoding", [
	(Unspecified, "UNSPECIFIED", UNSPECIFIED_VALUE, 0),
	(VariantForSdk32, "VARIANT_FOR_SDK_32", VARIANT_FOR_SDK_32_VALUE, 2),
	(Disabled, "DISABLED", DISABLED_VALUE, 3),
]);

proto_enum!(
	/// `Config.UncompressNativeLibraries.PageAlignment`.
	UncompressNativeLibrariesPageAlignment, UNCOMPRESS_NATIVE_LIBRARIES_PAGE_ALIGNMENT_ENUM, "PageAlignment",
	"com.android.bundle.Config.UncompressNativeLibraries.PageAlignment", [
	(PageAlignmentUnspecified, "PAGE_ALIGNMENT_UNSPECIFIED", PAGE_ALIGNMENT_UNSPECIFIED_VALUE, 0),
	(PageAlignment4k, "PAGE_ALIGNMENT_4K", PAGE_ALIGNMENT_4K_VALUE, 1),
	(PageAlignment16k, "PAGE_ALIGNMENT_16K", PAGE_ALIGNMENT_16K_VALUE, 2),
	(PageAlignment64k, "PAGE_ALIGNMENT_64K", PAGE_ALIGNMENT_64K_VALUE, 3),
]);

proto_enum!(
	/// `Config.UncompressDexFiles.UncompressedDexTargetSdk` (number 2 is reserved).
	UncompressDexFilesUncompressedDexTargetSdk, UNCOMPRESS_DEX_FILES_UNCOMPRESSED_DEX_TARGET_SDK_ENUM,
	"UncompressedDexTargetSdk", "com.android.bundle.Config.UncompressDexFiles.UncompressedDexTargetSdk", [
	(Unspecified, "UNSPECIFIED", UNSPECIFIED_VALUE, 0),
	(Sdk31, "SDK_31", SDK_31_VALUE, 1),
	(Sdk33, "SDK_33", SDK_33_VALUE, 3),
]);

proto_enum!(
	/// `Config.StandaloneConfig.DexMergingStrategy`.
	StandaloneConfigDexMergingStrategy, STANDALONE_CONFIG_DEX_MERGING_STRATEGY_ENUM, "DexMergingStrategy",
	"com.android.bundle.Config.StandaloneConfig.DexMergingStrategy", [
	(MergeIfNeeded, "MERGE_IF_NEEDED", MERGE_IF_NEEDED_VALUE, 0),
	(NeverMerge, "NEVER_MERGE", NEVER_MERGE_VALUE, 1),
]);

proto_enum!(
	/// `Config.StandaloneConfig.FeatureModulesMode`.
	StandaloneConfigFeatureModulesMode, STANDALONE_CONFIG_FEATURE_MODULES_MODE_ENUM, "FeatureModulesMode",
	"com.android.bundle.Config.StandaloneConfig.FeatureModulesMode", [
	(FusedFeatureModules, "FUSED_FEATURE_MODULES", FUSED_FEATURE_MODULES_VALUE, 0),
	(SeparateFeatureModules, "SEPARATE_FEATURE_MODULES", SEPARATE_FEATURE_MODULES_VALUE, 1),
]);

proto_enum!(
	/// `Config.SplitDimension.Value` (number 5 is not declared; `DEVICE_TIER` is deprecated).
	SplitDimensionValue, SPLIT_DIMENSION_VALUE_ENUM, "Value", "com.android.bundle.Config.SplitDimension.Value", [
	(UnspecifiedValue, "UNSPECIFIED_VALUE", UNSPECIFIED_VALUE_VALUE, 0),
	(Abi, "ABI", ABI_VALUE, 1),
	(ScreenDensity, "SCREEN_DENSITY", SCREEN_DENSITY_VALUE, 2),
	(Language, "LANGUAGE", LANGUAGE_VALUE, 3),
	(TextureCompressionFormat, "TEXTURE_COMPRESSION_FORMAT", TEXTURE_COMPRESSION_FORMAT_VALUE, 4),
	(DeviceTier, "DEVICE_TIER", DEVICE_TIER_VALUE, 6),
	(CountrySet, "COUNTRY_SET", COUNTRY_SET_VALUE, 7),
	(AiModelVersion, "AI_MODEL_VERSION", AI_MODEL_VERSION_VALUE, 8),
	(DeviceGroup, "DEVICE_GROUP", DEVICE_GROUP_VALUE, 9),
]);

// ---------------------------------------------------------------------------------------------
// Descriptors

const fn field(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: None }
}

const fn repeated(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: true, oneof: None }
}

const fn proto3(name: &'static str, fields: &'static [FieldDef]) -> MsgDef {
	MsgDef { name, syntax: Syntax::Proto3, fields, oneofs: &[] }
}

/// `android.bundle.BundleConfig`.
pub static BUNDLE_CONFIG: MsgDef = proto3(
	"android.bundle.BundleConfig",
	&[
		field("bundletool", 1, FieldType::Message(&BUNDLETOOL)),
		field("optimizations", 2, FieldType::Message(&OPTIMIZATIONS)),
		field("compression", 3, FieldType::Message(&COMPRESSION)),
		field("master_resources", 4, FieldType::Message(&MASTER_RESOURCES)),
		field("apex_config", 5, FieldType::Message(&APEX_CONFIG)),
		repeated("unsigned_embedded_apk_config", 6, FieldType::Message(&UNSIGNED_EMBEDDED_APK_CONFIG)),
		field("asset_modules_config", 7, FieldType::Message(&ASSET_MODULES_CONFIG)),
		field("type", 8, FieldType::Enum(&BUNDLE_CONFIG_BUNDLE_TYPE_ENUM)),
		field("locales", 9, FieldType::Message(&LOCALES)),
	],
);

/// `android.bundle.Bundletool` (field 1 is reserved).
pub static BUNDLETOOL: MsgDef = proto3("android.bundle.Bundletool", &[field("version", 2, FieldType::String)]);

/// `android.bundle.Compression`.
pub static COMPRESSION: MsgDef = proto3(
	"android.bundle.Compression",
	&[
		repeated("uncompressed_glob", 1, FieldType::String),
		field(
			"install_time_asset_module_default_compression",
			2,
			FieldType::Enum(&COMPRESSION_ASSET_MODULE_COMPRESSION_ENUM),
		),
		field("apk_compression_algorithm", 3, FieldType::Enum(&COMPRESSION_APK_COMPRESSION_ALGORITHM_ENUM)),
	],
);

/// `android.bundle.MasterResources`.
pub static MASTER_RESOURCES: MsgDef = proto3(
	"android.bundle.MasterResources",
	&[repeated("resource_ids", 1, FieldType::Int32), repeated("resource_names", 2, FieldType::String)],
);

/// `android.bundle.Optimizations`.
pub static OPTIMIZATIONS: MsgDef = proto3(
	"android.bundle.Optimizations",
	&[
		field("splits_config", 1, FieldType::Message(&SPLITS_CONFIG)),
		field("uncompress_native_libraries", 2, FieldType::Message(&UNCOMPRESS_NATIVE_LIBRARIES)),
		field("uncompress_dex_files", 3, FieldType::Message(&UNCOMPRESS_DEX_FILES)),
		field("standalone_config", 4, FieldType::Message(&STANDALONE_CONFIG)),
		field("resource_optimizations", 5, FieldType::Message(&RESOURCE_OPTIMIZATIONS)),
		field("store_archive", 6, FieldType::Message(&STORE_ARCHIVE)),
		field("inject_min_sdk", 7, FieldType::Bool),
		field("inject_min_sdk_setting", 8, FieldType::Enum(&OPTIMIZATIONS_INJECT_MIN_SDK_SETTING_ENUM)),
	],
);

/// `android.bundle.ResourceOptimizations`.
pub static RESOURCE_OPTIMIZATIONS: MsgDef = proto3(
	"android.bundle.ResourceOptimizations",
	&[
		field("sparse_encoding", 1, FieldType::Enum(&RESOURCE_OPTIMIZATIONS_SPARSE_ENCODING_ENUM)),
		field(
			"collapsed_resource_names",
			2,
			FieldType::Message(&RESOURCE_OPTIMIZATIONS_COLLAPSED_RESOURCE_NAMES),
		),
	],
);

/// `android.bundle.ResourceOptimizations.ResourceTypeAndName`.
pub static RESOURCE_OPTIMIZATIONS_RESOURCE_TYPE_AND_NAME: MsgDef = proto3(
	"android.bundle.ResourceOptimizations.ResourceTypeAndName",
	&[field("type", 1, FieldType::String), field("name", 2, FieldType::String)],
);

/// `android.bundle.ResourceOptimizations.CollapsedResourceNames` (declaration order: field 4
/// before field 3).
pub static RESOURCE_OPTIMIZATIONS_COLLAPSED_RESOURCE_NAMES: MsgDef = proto3(
	"android.bundle.ResourceOptimizations.CollapsedResourceNames",
	&[
		field("collapse_resource_names", 1, FieldType::Bool),
		repeated(
			"no_collapse_resources",
			2,
			FieldType::Message(&RESOURCE_OPTIMIZATIONS_RESOURCE_TYPE_AND_NAME),
		),
		repeated("no_collapse_resource_types", 4, FieldType::String),
		field("deduplicate_resource_entries", 3, FieldType::Bool),
	],
);

/// `android.bundle.UncompressNativeLibraries`.
pub static UNCOMPRESS_NATIVE_LIBRARIES: MsgDef = proto3(
	"android.bundle.UncompressNativeLibraries",
	&[
		field("enabled", 1, FieldType::Bool),
		field("alignment", 2, FieldType::Enum(&UNCOMPRESS_NATIVE_LIBRARIES_PAGE_ALIGNMENT_ENUM)),
	],
);

/// `android.bundle.UncompressDexFiles`.
pub static UNCOMPRESS_DEX_FILES: MsgDef = proto3(
	"android.bundle.UncompressDexFiles",
	&[
		field("enabled", 1, FieldType::Bool),
		field(
			"uncompressed_dex_target_sdk",
			2,
			FieldType::Enum(&UNCOMPRESS_DEX_FILES_UNCOMPRESSED_DEX_TARGET_SDK_ENUM),
		),
	],
);

/// `android.bundle.StoreArchive`.
pub static STORE_ARCHIVE: MsgDef = proto3("android.bundle.StoreArchive", &[field("enabled", 1, FieldType::Bool)]);

/// `android.bundle.Locales`.
pub static LOCALES: MsgDef = proto3("android.bundle.Locales", &[field("inject_locale_config", 1, FieldType::Bool)]);

/// `android.bundle.SplitsConfig`.
pub static SPLITS_CONFIG: MsgDef =
	proto3("android.bundle.SplitsConfig", &[repeated("split_dimension", 1, FieldType::Message(&SPLIT_DIMENSION))]);

/// `android.bundle.StandaloneConfig`.
pub static STANDALONE_CONFIG: MsgDef = proto3(
	"android.bundle.StandaloneConfig",
	&[
		repeated("split_dimension", 1, FieldType::Message(&SPLIT_DIMENSION)),
		field("strip_64_bit_libraries", 2, FieldType::Bool),
		field("dex_merging_strategy", 3, FieldType::Enum(&STANDALONE_CONFIG_DEX_MERGING_STRATEGY_ENUM)),
		field("feature_modules_mode", 4, FieldType::Enum(&STANDALONE_CONFIG_FEATURE_MODULES_MODE_ENUM)),
	],
);

/// `android.bundle.SplitDimension`.
pub static SPLIT_DIMENSION: MsgDef = proto3(
	"android.bundle.SplitDimension",
	&[
		field("value", 1, FieldType::Enum(&SPLIT_DIMENSION_VALUE_ENUM)),
		field("negate", 2, FieldType::Bool),
		field("suffix_stripping", 3, FieldType::Message(&SUFFIX_STRIPPING)),
	],
);

/// `android.bundle.SuffixStripping`.
pub static SUFFIX_STRIPPING: MsgDef = proto3(
	"android.bundle.SuffixStripping",
	&[field("enabled", 1, FieldType::Bool), field("default_suffix", 2, FieldType::String)],
);

/// `android.bundle.ApexConfig`.
pub static APEX_CONFIG: MsgDef = proto3(
	"android.bundle.ApexConfig",
	&[
		repeated("apex_embedded_apk_config", 1, FieldType::Message(&APEX_EMBEDDED_APK_CONFIG)),
		repeated("supported_abi_set", 2, FieldType::Message(&SUPPORTED_ABI_SET)),
	],
);

/// `android.bundle.SupportedAbiSet`.
pub static SUPPORTED_ABI_SET: MsgDef =
	proto3("android.bundle.SupportedAbiSet", &[repeated("abi", 1, FieldType::String)]);

/// `android.bundle.ApexEmbeddedApkConfig`.
pub static APEX_EMBEDDED_APK_CONFIG: MsgDef = proto3(
	"android.bundle.ApexEmbeddedApkConfig",
	&[field("package_name", 1, FieldType::String), field("path", 2, FieldType::String)],
);

/// `android.bundle.UnsignedEmbeddedApkConfig`.
pub static UNSIGNED_EMBEDDED_APK_CONFIG: MsgDef =
	proto3("android.bundle.UnsignedEmbeddedApkConfig", &[field("path", 1, FieldType::String)]);

/// `android.bundle.AssetModulesConfig`.
pub static ASSET_MODULES_CONFIG: MsgDef = proto3(
	"android.bundle.AssetModulesConfig",
	&[repeated("app_version", 1, FieldType::Int64), field("asset_version_tag", 2, FieldType::String)],
);

// ---------------------------------------------------------------------------------------------
// Messages

proto_message!(
	/// `com.android.bundle.Config.BundleConfig`.
	BundleConfig, BUNDLE_CONFIG, "android.bundle.BundleConfig"
);

impl BundleConfig {
	pub const BUNDLETOOL_FIELD_NUMBER: i32 = 1;
	pub const OPTIMIZATIONS_FIELD_NUMBER: i32 = 2;
	pub const COMPRESSION_FIELD_NUMBER: i32 = 3;
	pub const MASTER_RESOURCES_FIELD_NUMBER: i32 = 4;
	pub const APEX_CONFIG_FIELD_NUMBER: i32 = 5;
	pub const UNSIGNED_EMBEDDED_APK_CONFIG_FIELD_NUMBER: i32 = 6;
	pub const ASSET_MODULES_CONFIG_FIELD_NUMBER: i32 = 7;
	pub const TYPE_FIELD_NUMBER: i32 = 8;
	pub const LOCALES_FIELD_NUMBER: i32 = 9;

	message_getters!(get_bundletool, has_bundletool, Bundletool, BUNDLETOOL_FIELD_NUMBER);
	message_getters!(get_optimizations, has_optimizations, Optimizations, OPTIMIZATIONS_FIELD_NUMBER);
	message_getters!(get_compression, has_compression, Compression, COMPRESSION_FIELD_NUMBER);
	message_getters!(get_master_resources, has_master_resources, MasterResources, MASTER_RESOURCES_FIELD_NUMBER);
	message_getters!(get_apex_config, has_apex_config, ApexConfig, APEX_CONFIG_FIELD_NUMBER);
	repeated_message_getters!(
		get_unsigned_embedded_apk_config_list,
		get_unsigned_embedded_apk_config_count,
		get_unsigned_embedded_apk_config,
		UnsignedEmbeddedApkConfig,
		UNSIGNED_EMBEDDED_APK_CONFIG_FIELD_NUMBER
	);
	message_getters!(
		get_asset_modules_config,
		has_asset_modules_config,
		AssetModulesConfig,
		ASSET_MODULES_CONFIG_FIELD_NUMBER
	);
	enum_getters!(get_type, get_type_value, BundleConfigBundleType, TYPE_FIELD_NUMBER);
	message_getters!(get_locales, has_locales, Locales, LOCALES_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.Bundletool`.
	Bundletool, BUNDLETOOL, "android.bundle.Bundletool"
);

impl Bundletool {
	pub const VERSION_FIELD_NUMBER: i32 = 2;

	string_getters!(get_version, get_version_bytes, VERSION_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.Compression`.
	Compression, COMPRESSION, "android.bundle.Compression"
);

impl Compression {
	pub const UNCOMPRESSED_GLOB_FIELD_NUMBER: i32 = 1;
	pub const INSTALL_TIME_ASSET_MODULE_DEFAULT_COMPRESSION_FIELD_NUMBER: i32 = 2;
	pub const APK_COMPRESSION_ALGORITHM_FIELD_NUMBER: i32 = 3;

	repeated_string_getters!(
		get_uncompressed_glob_list,
		get_uncompressed_glob_count,
		get_uncompressed_glob,
		get_uncompressed_glob_bytes,
		UNCOMPRESSED_GLOB_FIELD_NUMBER
	);
	enum_getters!(
		get_install_time_asset_module_default_compression,
		get_install_time_asset_module_default_compression_value,
		CompressionAssetModuleCompression,
		INSTALL_TIME_ASSET_MODULE_DEFAULT_COMPRESSION_FIELD_NUMBER
	);
	enum_getters!(
		get_apk_compression_algorithm,
		get_apk_compression_algorithm_value,
		CompressionApkCompressionAlgorithm,
		APK_COMPRESSION_ALGORITHM_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.MasterResources`: resources to keep in the master split.
	MasterResources, MASTER_RESOURCES, "android.bundle.MasterResources"
);

impl MasterResources {
	pub const RESOURCE_IDS_FIELD_NUMBER: i32 = 1;
	pub const RESOURCE_NAMES_FIELD_NUMBER: i32 = 2;

	pub fn get_resource_ids_list(&self) -> Vec<i32> {
		self.msg.get_int_list(Self::RESOURCE_IDS_FIELD_NUMBER)
	}

	pub fn get_resource_ids_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::RESOURCE_IDS_FIELD_NUMBER)
	}

	pub fn get_resource_ids(&self, index: i32) -> i32 {
		self.msg.get_int_at(Self::RESOURCE_IDS_FIELD_NUMBER, index)
	}

	repeated_string_getters!(
		get_resource_names_list,
		get_resource_names_count,
		get_resource_names,
		get_resource_names_bytes,
		RESOURCE_NAMES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.Optimizations`.
	Optimizations, OPTIMIZATIONS, "android.bundle.Optimizations"
);

impl Optimizations {
	pub const SPLITS_CONFIG_FIELD_NUMBER: i32 = 1;
	pub const UNCOMPRESS_NATIVE_LIBRARIES_FIELD_NUMBER: i32 = 2;
	pub const UNCOMPRESS_DEX_FILES_FIELD_NUMBER: i32 = 3;
	pub const STANDALONE_CONFIG_FIELD_NUMBER: i32 = 4;
	pub const RESOURCE_OPTIMIZATIONS_FIELD_NUMBER: i32 = 5;
	pub const STORE_ARCHIVE_FIELD_NUMBER: i32 = 6;
	pub const INJECT_MIN_SDK_FIELD_NUMBER: i32 = 7;
	pub const INJECT_MIN_SDK_SETTING_FIELD_NUMBER: i32 = 8;

	message_getters!(get_splits_config, has_splits_config, SplitsConfig, SPLITS_CONFIG_FIELD_NUMBER);
	message_getters!(
		get_uncompress_native_libraries,
		has_uncompress_native_libraries,
		UncompressNativeLibraries,
		UNCOMPRESS_NATIVE_LIBRARIES_FIELD_NUMBER
	);
	message_getters!(
		get_uncompress_dex_files,
		has_uncompress_dex_files,
		UncompressDexFiles,
		UNCOMPRESS_DEX_FILES_FIELD_NUMBER
	);
	message_getters!(get_standalone_config, has_standalone_config, StandaloneConfig, STANDALONE_CONFIG_FIELD_NUMBER);
	message_getters!(
		get_resource_optimizations,
		has_resource_optimizations,
		ResourceOptimizations,
		RESOURCE_OPTIMIZATIONS_FIELD_NUMBER
	);
	message_getters!(get_store_archive, has_store_archive, StoreArchive, STORE_ARCHIVE_FIELD_NUMBER);
	// `getInjectMinSdk()` is `@Deprecated` (use `inject_min_sdk_setting`)
	bool_getter!(get_inject_min_sdk, INJECT_MIN_SDK_FIELD_NUMBER);
	enum_getters!(
		get_inject_min_sdk_setting,
		get_inject_min_sdk_setting_value,
		OptimizationsInjectMinSdkSetting,
		INJECT_MIN_SDK_SETTING_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.ResourceOptimizations`.
	ResourceOptimizations, RESOURCE_OPTIMIZATIONS, "android.bundle.ResourceOptimizations"
);

impl ResourceOptimizations {
	pub const SPARSE_ENCODING_FIELD_NUMBER: i32 = 1;
	pub const COLLAPSED_RESOURCE_NAMES_FIELD_NUMBER: i32 = 2;

	enum_getters!(
		get_sparse_encoding,
		get_sparse_encoding_value,
		ResourceOptimizationsSparseEncoding,
		SPARSE_ENCODING_FIELD_NUMBER
	);
	message_getters!(
		get_collapsed_resource_names,
		has_collapsed_resource_names,
		ResourceOptimizationsCollapsedResourceNames,
		COLLAPSED_RESOURCE_NAMES_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.ResourceOptimizations.ResourceTypeAndName`: pair of resource type
	/// and name, like `layout/foo`.
	ResourceOptimizationsResourceTypeAndName,
	RESOURCE_OPTIMIZATIONS_RESOURCE_TYPE_AND_NAME,
	"android.bundle.ResourceOptimizations.ResourceTypeAndName"
);

impl ResourceOptimizationsResourceTypeAndName {
	pub const TYPE_FIELD_NUMBER: i32 = 1;
	pub const NAME_FIELD_NUMBER: i32 = 2;

	string_getters!(get_type, get_type_bytes, TYPE_FIELD_NUMBER);
	string_getters!(get_name, get_name_bytes, NAME_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.ResourceOptimizations.CollapsedResourceNames`.
	ResourceOptimizationsCollapsedResourceNames,
	RESOURCE_OPTIMIZATIONS_COLLAPSED_RESOURCE_NAMES,
	"android.bundle.ResourceOptimizations.CollapsedResourceNames"
);

impl ResourceOptimizationsCollapsedResourceNames {
	pub const COLLAPSE_RESOURCE_NAMES_FIELD_NUMBER: i32 = 1;
	pub const NO_COLLAPSE_RESOURCES_FIELD_NUMBER: i32 = 2;
	pub const NO_COLLAPSE_RESOURCE_TYPES_FIELD_NUMBER: i32 = 4;
	pub const DEDUPLICATE_RESOURCE_ENTRIES_FIELD_NUMBER: i32 = 3;

	bool_getter!(get_collapse_resource_names, COLLAPSE_RESOURCE_NAMES_FIELD_NUMBER);
	repeated_message_getters!(
		get_no_collapse_resources_list,
		get_no_collapse_resources_count,
		get_no_collapse_resources,
		ResourceOptimizationsResourceTypeAndName,
		NO_COLLAPSE_RESOURCES_FIELD_NUMBER
	);
	repeated_string_getters!(
		get_no_collapse_resource_types_list,
		get_no_collapse_resource_types_count,
		get_no_collapse_resource_types,
		get_no_collapse_resource_types_bytes,
		NO_COLLAPSE_RESOURCE_TYPES_FIELD_NUMBER
	);
	bool_getter!(get_deduplicate_resource_entries, DEDUPLICATE_RESOURCE_ENTRIES_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.UncompressNativeLibraries`.
	UncompressNativeLibraries, UNCOMPRESS_NATIVE_LIBRARIES, "android.bundle.UncompressNativeLibraries"
);

impl UncompressNativeLibraries {
	pub const ENABLED_FIELD_NUMBER: i32 = 1;
	pub const ALIGNMENT_FIELD_NUMBER: i32 = 2;

	bool_getter!(get_enabled, ENABLED_FIELD_NUMBER);
	enum_getters!(get_alignment, get_alignment_value, UncompressNativeLibrariesPageAlignment, ALIGNMENT_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.UncompressDexFiles`.
	UncompressDexFiles, UNCOMPRESS_DEX_FILES, "android.bundle.UncompressDexFiles"
);

impl UncompressDexFiles {
	pub const ENABLED_FIELD_NUMBER: i32 = 1;
	pub const UNCOMPRESSED_DEX_TARGET_SDK_FIELD_NUMBER: i32 = 2;

	bool_getter!(get_enabled, ENABLED_FIELD_NUMBER);
	enum_getters!(
		get_uncompressed_dex_target_sdk,
		get_uncompressed_dex_target_sdk_value,
		UncompressDexFilesUncompressedDexTargetSdk,
		UNCOMPRESSED_DEX_TARGET_SDK_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.StoreArchive`.
	StoreArchive, STORE_ARCHIVE, "android.bundle.StoreArchive"
);

impl StoreArchive {
	pub const ENABLED_FIELD_NUMBER: i32 = 1;

	bool_getter!(get_enabled, ENABLED_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.Locales`.
	Locales, LOCALES, "android.bundle.Locales"
);

impl Locales {
	pub const INJECT_LOCALE_CONFIG_FIELD_NUMBER: i32 = 1;

	bool_getter!(get_inject_locale_config, INJECT_LOCALE_CONFIG_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.SplitsConfig`: optimization configuration of split APKs.
	SplitsConfig, SPLITS_CONFIG, "android.bundle.SplitsConfig"
);

impl SplitsConfig {
	pub const SPLIT_DIMENSION_FIELD_NUMBER: i32 = 1;

	repeated_message_getters!(
		get_split_dimension_list,
		get_split_dimension_count,
		get_split_dimension,
		SplitDimension,
		SPLIT_DIMENSION_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.StandaloneConfig`: optimization configuration of standalone APKs.
	StandaloneConfig, STANDALONE_CONFIG, "android.bundle.StandaloneConfig"
);

impl StandaloneConfig {
	pub const SPLIT_DIMENSION_FIELD_NUMBER: i32 = 1;
	pub const STRIP_64_BIT_LIBRARIES_FIELD_NUMBER: i32 = 2;
	pub const DEX_MERGING_STRATEGY_FIELD_NUMBER: i32 = 3;
	pub const FEATURE_MODULES_MODE_FIELD_NUMBER: i32 = 4;

	repeated_message_getters!(
		get_split_dimension_list,
		get_split_dimension_count,
		get_split_dimension,
		SplitDimension,
		SPLIT_DIMENSION_FIELD_NUMBER
	);
	bool_getter!(get_strip64_bit_libraries, STRIP_64_BIT_LIBRARIES_FIELD_NUMBER);
	enum_getters!(
		get_dex_merging_strategy,
		get_dex_merging_strategy_value,
		StandaloneConfigDexMergingStrategy,
		DEX_MERGING_STRATEGY_FIELD_NUMBER
	);
	enum_getters!(
		get_feature_modules_mode,
		get_feature_modules_mode_value,
		StandaloneConfigFeatureModulesMode,
		FEATURE_MODULES_MODE_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.SplitDimension`.
	SplitDimension, SPLIT_DIMENSION, "android.bundle.SplitDimension"
);

impl SplitDimension {
	pub const VALUE_FIELD_NUMBER: i32 = 1;
	pub const NEGATE_FIELD_NUMBER: i32 = 2;
	pub const SUFFIX_STRIPPING_FIELD_NUMBER: i32 = 3;

	enum_getters!(get_value, get_value_value, SplitDimensionValue, VALUE_FIELD_NUMBER);
	bool_getter!(get_negate, NEGATE_FIELD_NUMBER);
	message_getters!(get_suffix_stripping, has_suffix_stripping, SuffixStripping, SUFFIX_STRIPPING_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.SuffixStripping`.
	SuffixStripping, SUFFIX_STRIPPING, "android.bundle.SuffixStripping"
);

impl SuffixStripping {
	pub const ENABLED_FIELD_NUMBER: i32 = 1;
	pub const DEFAULT_SUFFIX_FIELD_NUMBER: i32 = 2;

	bool_getter!(get_enabled, ENABLED_FIELD_NUMBER);
	string_getters!(get_default_suffix, get_default_suffix_bytes, DEFAULT_SUFFIX_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.ApexConfig`: configuration for processing APEX bundles.
	ApexConfig, APEX_CONFIG, "android.bundle.ApexConfig"
);

impl ApexConfig {
	pub const APEX_EMBEDDED_APK_CONFIG_FIELD_NUMBER: i32 = 1;
	pub const SUPPORTED_ABI_SET_FIELD_NUMBER: i32 = 2;

	repeated_message_getters!(
		get_apex_embedded_apk_config_list,
		get_apex_embedded_apk_config_count,
		get_apex_embedded_apk_config,
		ApexEmbeddedApkConfig,
		APEX_EMBEDDED_APK_CONFIG_FIELD_NUMBER
	);
	repeated_message_getters!(
		get_supported_abi_set_list,
		get_supported_abi_set_count,
		get_supported_abi_set,
		SupportedAbiSet,
		SUPPORTED_ABI_SET_FIELD_NUMBER
	);
}

proto_message!(
	/// `com.android.bundle.Config.SupportedAbiSet`: ABIs a single APEX image must support.
	SupportedAbiSet, SUPPORTED_ABI_SET, "android.bundle.SupportedAbiSet"
);

impl SupportedAbiSet {
	pub const ABI_FIELD_NUMBER: i32 = 1;

	repeated_string_getters!(get_abi_list, get_abi_count, get_abi, get_abi_bytes, ABI_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.ApexEmbeddedApkConfig`.
	ApexEmbeddedApkConfig, APEX_EMBEDDED_APK_CONFIG, "android.bundle.ApexEmbeddedApkConfig"
);

impl ApexEmbeddedApkConfig {
	pub const PACKAGE_NAME_FIELD_NUMBER: i32 = 1;
	pub const PATH_FIELD_NUMBER: i32 = 2;

	string_getters!(get_package_name, get_package_name_bytes, PACKAGE_NAME_FIELD_NUMBER);
	string_getters!(get_path, get_path_bytes, PATH_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.UnsignedEmbeddedApkConfig`.
	UnsignedEmbeddedApkConfig, UNSIGNED_EMBEDDED_APK_CONFIG, "android.bundle.UnsignedEmbeddedApkConfig"
);

impl UnsignedEmbeddedApkConfig {
	pub const PATH_FIELD_NUMBER: i32 = 1;

	string_getters!(get_path, get_path_bytes, PATH_FIELD_NUMBER);
}

proto_message!(
	/// `com.android.bundle.Config.AssetModulesConfig`.
	AssetModulesConfig, ASSET_MODULES_CONFIG, "android.bundle.AssetModulesConfig"
);

impl AssetModulesConfig {
	pub const APP_VERSION_FIELD_NUMBER: i32 = 1;
	pub const ASSET_VERSION_TAG_FIELD_NUMBER: i32 = 2;

	pub fn get_app_version_list(&self) -> Vec<i64> {
		self.msg.get_long_list(Self::APP_VERSION_FIELD_NUMBER)
	}

	pub fn get_app_version_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::APP_VERSION_FIELD_NUMBER)
	}

	pub fn get_app_version(&self, index: i32) -> i64 {
		self.msg.get_long_at(Self::APP_VERSION_FIELD_NUMBER, index)
	}

	string_getters!(get_asset_version_tag, get_asset_version_tag_bytes, ASSET_VERSION_TAG_FIELD_NUMBER);
}

#[cfg(test)]
mod tests {
	use super::*;

	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::io::ByteArrayInputStream;

	fn h(s: &str) -> Vec<u8> {
		if s == "-" {
			return Vec::new();
		}
		let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
		(0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
	}

	/// `<hex input (- = empty)>\t<result>` as printed by `testdata/ConfigGen.java` (bundletool 1.18.3
	/// + protobuf-java 3.25.3) for `BundleConfig.parseFrom(byte[])` over `testdata/config_cases.txt`;
	/// its `parseFrom(InputStream)` run printed the same file. A result is `ERR <exception>` or `OK `
	/// + every getter reachable from `BundleConfig` (depth first, `hasX()` before a message's
	/// getters, `getXValue()` before `getX()`), `getSerializedSize()` and `toString()`,
	/// comma-separated; strings quoted with `\`, `"`, newline and NUL escaped; lists `[a;b]`,
	/// tuples `(a,b)`.
	const EXPECTED: &str = include_str!("testdata/config_expected.txt");

	fn esc(s: &str) -> String {
		s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\0', "\\0")
	}

	fn q(s: JStr) -> String {
		format!("\"{}\"", esc(&s.to_string()))
	}

	fn strs(l: Vec<JStr>) -> String {
		format!("[{}]", l.into_iter().map(q).collect::<Vec<_>>().join(";"))
	}

	fn list<T: ToString>(l: Vec<T>) -> String {
		format!("[{}]", l.iter().map(T::to_string).collect::<Vec<_>>().join(";"))
	}

	fn dims(l: Vec<SplitDimension>) -> String {
		list(
			l.iter()
				.map(|d| {
					format!(
						"({},{},{},{},{},{})",
						d.get_value_value(),
						d.get_value(),
						d.get_negate(),
						d.has_suffix_stripping(),
						d.get_suffix_stripping().get_enabled(),
						q(d.get_suffix_stripping().get_default_suffix())
					)
				})
				.collect(),
		)
	}

	fn dump(b: &BundleConfig) -> String {
		let mut f: Vec<String> = Vec::new();
		f.push(b.has_bundletool().to_string());
		f.push(q(b.get_bundletool().get_version()));
		f.push(b.has_optimizations().to_string());
		let o = b.get_optimizations();
		f.push(o.has_splits_config().to_string());
		f.push(dims(o.get_splits_config().get_split_dimension_list()));
		let unl = o.get_uncompress_native_libraries();
		f.push(o.has_uncompress_native_libraries().to_string());
		f.push(unl.get_enabled().to_string());
		f.push(unl.get_alignment_value().to_string());
		f.push(unl.get_alignment().to_string());
		let udf = o.get_uncompress_dex_files();
		f.push(o.has_uncompress_dex_files().to_string());
		f.push(udf.get_enabled().to_string());
		f.push(udf.get_uncompressed_dex_target_sdk_value().to_string());
		f.push(udf.get_uncompressed_dex_target_sdk().to_string());
		let sc = o.get_standalone_config();
		f.push(o.has_standalone_config().to_string());
		f.push(dims(sc.get_split_dimension_list()));
		f.push(sc.get_strip64_bit_libraries().to_string());
		f.push(sc.get_dex_merging_strategy_value().to_string());
		f.push(sc.get_dex_merging_strategy().to_string());
		f.push(sc.get_feature_modules_mode_value().to_string());
		f.push(sc.get_feature_modules_mode().to_string());
		let ro = o.get_resource_optimizations();
		f.push(o.has_resource_optimizations().to_string());
		f.push(ro.get_sparse_encoding_value().to_string());
		f.push(ro.get_sparse_encoding().to_string());
		let c = ro.get_collapsed_resource_names();
		f.push(ro.has_collapsed_resource_names().to_string());
		f.push(c.get_collapse_resource_names().to_string());
		f.push(list(
			c.get_no_collapse_resources_list()
				.iter()
				.map(|r| format!("({},{})", q(r.get_type()), q(r.get_name())))
				.collect(),
		));
		f.push(strs(c.get_no_collapse_resource_types_list()));
		f.push(c.get_deduplicate_resource_entries().to_string());
		f.push(o.has_store_archive().to_string());
		f.push(o.get_store_archive().get_enabled().to_string());
		f.push(o.get_inject_min_sdk().to_string());
		f.push(o.get_inject_min_sdk_setting_value().to_string());
		f.push(o.get_inject_min_sdk_setting().to_string());
		let cm = b.get_compression();
		f.push(b.has_compression().to_string());
		f.push(strs(cm.get_uncompressed_glob_list()));
		f.push(cm.get_install_time_asset_module_default_compression_value().to_string());
		f.push(cm.get_install_time_asset_module_default_compression().to_string());
		f.push(cm.get_apk_compression_algorithm_value().to_string());
		f.push(cm.get_apk_compression_algorithm().to_string());
		f.push(b.has_master_resources().to_string());
		f.push(list(b.get_master_resources().get_resource_ids_list()));
		f.push(strs(b.get_master_resources().get_resource_names_list()));
		let ac = b.get_apex_config();
		f.push(b.has_apex_config().to_string());
		f.push(list(
			ac.get_apex_embedded_apk_config_list()
				.iter()
				.map(|e| format!("({},{})", q(e.get_package_name()), q(e.get_path())))
				.collect(),
		));
		f.push(list(ac.get_supported_abi_set_list().into_iter().map(|s| strs(s.get_abi_list())).collect()));
		f.push(list(b.get_unsigned_embedded_apk_config_list().into_iter().map(|u| q(u.get_path())).collect()));
		f.push(b.has_asset_modules_config().to_string());
		f.push(list(b.get_asset_modules_config().get_app_version_list()));
		f.push(q(b.get_asset_modules_config().get_asset_version_tag()));
		f.push(b.get_type_value().to_string());
		f.push(b.get_type().to_string());
		f.push(b.has_locales().to_string());
		f.push(b.get_locales().get_inject_locale_config().to_string());
		f.push(b.get_serialized_size().to_string());
		f.push(q(b.to_jstring()));
		format!("OK {}", f.join(","))
	}

	fn result(r: JResult<BundleConfig>) -> String {
		match r {
			Ok(b) => dump(&b),
			Err(e) => format!("ERR {}", e),
		}
	}

	fn cases() -> impl Iterator<Item = (&'static str, &'static str)> {
		EXPECTED.lines().filter(|l| !l.is_empty()).map(|l| l.split_once('\t').unwrap())
	}

	#[test]
	fn parse_from_bytes_matches_bundletool() {
		for (hex, expected) in cases() {
			assert_eq!(result(BundleConfig::parse_from_bytes(&h(hex))), expected, "[{}]", hex);
		}
	}

	#[test]
	fn parse_from_input_stream_matches_bundletool() {
		for (hex, expected) in cases() {
			let mut input = ByteArrayInputStream::new(h(hex).into_iter().map(|b| b as i8).collect());
			assert_eq!(result(BundleConfig::parse_from_input_stream(&mut input)), expected, "[{}]", hex);
		}
	}

	/// The full sample of `testdata/config_cases.txt` (built with the 1.18.3 builders): the
	/// indexed / bytes getters not covered by the dump.
	#[test]
	fn indexed_getters() {
		let line = EXPECTED.lines().nth(1).unwrap();
		let b = BundleConfig::parse_from_bytes(&h(line.split_once('\t').unwrap().0)).unwrap();
		assert_eq!(b.get_unsigned_embedded_apk_config_count(), 2);
		assert_eq!(b.get_unsigned_embedded_apk_config(0).get_path_bytes(), b"assets/a.apk".to_vec());
		let o = b.get_optimizations();
		assert_eq!(o.get_splits_config().get_split_dimension_count(), 4);
		assert_eq!(
			o.get_splits_config().get_split_dimension(3).get_value(),
			SplitDimensionValue::TextureCompressionFormat
		);
		assert_eq!(o.get_standalone_config().get_split_dimension(0).get_value(), SplitDimensionValue::Abi);
		let c = o.get_resource_optimizations().get_collapsed_resource_names();
		assert_eq!(c.get_no_collapse_resources_count(), 1);
		assert_eq!(c.get_no_collapse_resources(0).get_name_bytes(), b"app_name".to_vec());
		assert_eq!(c.get_no_collapse_resources(0).get_type_bytes(), b"string".to_vec());
		assert_eq!(c.get_no_collapse_resource_types_count(), 2);
		assert_eq!(c.get_no_collapse_resource_types(1).to_string(), "xml");
		assert_eq!(c.get_no_collapse_resource_types_bytes(0), b"raw".to_vec());
		let cm = b.get_compression();
		assert_eq!(cm.get_uncompressed_glob_count(), 2);
		assert_eq!(cm.get_uncompressed_glob(1).to_string(), "assets/**/*.bin");
		assert_eq!(cm.get_uncompressed_glob_bytes(0), b"res/raw/**".to_vec());
		let mr = b.get_master_resources();
		assert_eq!((mr.get_resource_ids_count(), mr.get_resource_ids(0), mr.get_resource_ids(1)), (2, 0x7f010000, -1));
		assert_eq!((mr.get_resource_names_count(), mr.get_resource_names(0).to_string()), (1, "string/foo".to_string()));
		assert_eq!(mr.get_resource_names_bytes(0), b"string/foo".to_vec());
		let ac = b.get_apex_config();
		assert_eq!(ac.get_apex_embedded_apk_config_count(), 1);
		assert_eq!(ac.get_apex_embedded_apk_config(0).get_package_name_bytes(), b"com.x".to_vec());
		assert_eq!(ac.get_apex_embedded_apk_config(0).get_path_bytes(), b"app/X.apk".to_vec());
		assert_eq!(ac.get_supported_abi_set_count(), 2);
		assert_eq!(ac.get_supported_abi_set(0).get_abi_count(), 2);
		assert_eq!(ac.get_supported_abi_set(0).get_abi(1).to_string(), "x86_64");
		assert_eq!(ac.get_supported_abi_set(0).get_abi_bytes(0), b"arm64-v8a".to_vec());
		assert_eq!(ac.get_supported_abi_set(1).get_abi_count(), 0);
		let am = b.get_asset_modules_config();
		assert_eq!((am.get_app_version_count(), am.get_app_version(1)), (2, 10000000000));
		assert_eq!(am.get_asset_version_tag_bytes(), b"v1".to_vec());
		assert_eq!(b.get_bundletool().get_version_bytes(), b"1.18.3".to_vec());
		let ss = o.get_splits_config().get_split_dimension(3).get_suffix_stripping();
		assert_eq!(ss.get_default_suffix_bytes(), b"etc1".to_vec());
		assert_eq!(b.get_type(), BundleConfigBundleType::AssetOnly);
	}

	/// `IndexOutOfBoundsException` texts printed by the real generated getters (3.25.3 lists).
	#[test]
	fn index_out_of_bounds() {
		let b = BundleConfig::parse_from_bytes(&h("2206 0a0207080809 2a02 1200")).unwrap();
		let e = java_try(|| Ok(b.get_master_resources().get_resource_ids(3))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index:3, Size:3");
		let e = java_try(|| Ok(b.get_unsigned_embedded_apk_config(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
		let e = java_try(|| Ok(b.get_apex_config().get_supported_abi_set(1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index 1 out of bounds for length 1");
		let e = java_try(|| Ok(b.get_master_resources().get_resource_names(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
	}

	#[test]
	fn default_instances() {
		let d = BundleConfig::get_default_instance();
		assert_eq!(d, BundleConfig::parse_from_bytes(&[]).unwrap());
		assert_eq!(d.get_serialized_size(), 0);
		assert_eq!(d.to_jstring().to_string(), "");
		assert_eq!(d.get_type(), BundleConfigBundleType::Regular);
		assert!(std::ptr::eq(BundleConfig::get_descriptor(), &BUNDLE_CONFIG));
		assert_eq!(d.get_optimizations(), Optimizations::get_default_instance());
		assert_eq!(SplitDimension::get_default_instance().get_value(), SplitDimensionValue::UnspecifiedValue);
		let m = Msg::parse_from_bytes(&BUNDLETOOL, &h("1203 312e30")).unwrap();
		let t = Bundletool::from(m.clone());
		assert_eq!((t.get_version().to_string(), t.msg()), ("1.0".to_string(), &m));
		assert_eq!(t.to_jstring().to_string(), "version: \"1.0\"\n");
		assert_eq!(t.get_serialized_size(), 5);
	}

	/// Field names / numbers in descriptor order, as `Config.getDescriptor().getMessageTypes()`
	/// (and nested types) list them in bundletool 1.18.3.
	#[test]
	fn descriptors_match_bundletool() {
		let defs: &[&MsgDef] = &[
			&BUNDLE_CONFIG,
			&BUNDLETOOL,
			&COMPRESSION,
			&MASTER_RESOURCES,
			&OPTIMIZATIONS,
			&RESOURCE_OPTIMIZATIONS,
			&RESOURCE_OPTIMIZATIONS_RESOURCE_TYPE_AND_NAME,
			&RESOURCE_OPTIMIZATIONS_COLLAPSED_RESOURCE_NAMES,
			&UNCOMPRESS_NATIVE_LIBRARIES,
			&UNCOMPRESS_DEX_FILES,
			&STORE_ARCHIVE,
			&LOCALES,
			&SPLITS_CONFIG,
			&STANDALONE_CONFIG,
			&SPLIT_DIMENSION,
			&SUFFIX_STRIPPING,
			&APEX_CONFIG,
			&SUPPORTED_ABI_SET,
			&APEX_EMBEDDED_APK_CONFIG,
			&UNSIGNED_EMBEDDED_APK_CONFIG,
			&ASSET_MODULES_CONFIG,
		];
		let got: Vec<String> = defs
			.iter()
			.map(|d| {
				let fields: Vec<String> = d
					.fields
					.iter()
					.map(|f| format!("{}={}{}", f.name, f.number, if f.repeated { "*" } else { "" }))
					.collect();
				format!("{}:{}", d.name.trim_start_matches("android.bundle."), fields.join(","))
			})
			.collect();
		assert_eq!(
			got,
			[
				"BundleConfig:bundletool=1,optimizations=2,compression=3,master_resources=4,apex_config=5,\
				unsigned_embedded_apk_config=6*,asset_modules_config=7,type=8,locales=9",
				"Bundletool:version=2",
				"Compression:uncompressed_glob=1*,install_time_asset_module_default_compression=2,apk_compression_algorithm=3",
				"MasterResources:resource_ids=1*,resource_names=2*",
				"Optimizations:splits_config=1,uncompress_native_libraries=2,uncompress_dex_files=3,standalone_config=4,\
				resource_optimizations=5,store_archive=6,inject_min_sdk=7,inject_min_sdk_setting=8",
				"ResourceOptimizations:sparse_encoding=1,collapsed_resource_names=2",
				"ResourceOptimizations.ResourceTypeAndName:type=1,name=2",
				"ResourceOptimizations.CollapsedResourceNames:collapse_resource_names=1,no_collapse_resources=2*,\
				no_collapse_resource_types=4*,deduplicate_resource_entries=3",
				"UncompressNativeLibraries:enabled=1,alignment=2",
				"UncompressDexFiles:enabled=1,uncompressed_dex_target_sdk=2",
				"StoreArchive:enabled=1",
				"Locales:inject_locale_config=1",
				"SplitsConfig:split_dimension=1*",
				"StandaloneConfig:split_dimension=1*,strip_64_bit_libraries=2,dex_merging_strategy=3,feature_modules_mode=4",
				"SplitDimension:value=1,negate=2,suffix_stripping=3",
				"SuffixStripping:enabled=1,default_suffix=2",
				"ApexConfig:apex_embedded_apk_config=1*,supported_abi_set=2*",
				"SupportedAbiSet:abi=1*",
				"ApexEmbeddedApkConfig:package_name=1,path=2",
				"UnsignedEmbeddedApkConfig:path=1",
				"AssetModulesConfig:app_version=1*,asset_version_tag=2",
			]
		);
	}

	/// Texts printed by the real `Config.SplitDimension.Value` / `BundleConfig.BundleType`
	/// (bundletool 1.18.3).
	#[test]
	fn enums_match_bundletool() {
		let e = java_try(|| Ok(SplitDimensionValue::Unrecognized.get_number())).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IllegalArgumentException: Can't get the number of an unknown enum value.");
		let e = java_try(|| Ok(SplitDimensionValue::value_of("NOPE"))).unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: No enum constant com.android.bundle.Config.SplitDimension.Value.NOPE"
		);
		assert_eq!(SplitDimensionValue::Unrecognized.ordinal(), 9);
		assert_eq!(SplitDimensionValue::DeviceTier.ordinal(), 5);
		let names: Vec<&str> = SplitDimensionValue::values().iter().map(|v| v.name()).collect();
		assert_eq!(
			format!("[{}]", names.join(", ")),
			"[UNSPECIFIED_VALUE, ABI, SCREEN_DENSITY, LANGUAGE, TEXTURE_COMPRESSION_FORMAT, DEVICE_TIER, COUNTRY_SET, \
			AI_MODEL_VERSION, DEVICE_GROUP, UNRECOGNIZED]"
		);
		assert_eq!(SplitDimensionValue::for_number(5), None);
		assert_eq!(SplitDimensionValue::for_number(9), Some(SplitDimensionValue::DeviceGroup));
		assert_eq!(ResourceOptimizationsSparseEncoding::for_number(1), None);
		assert_eq!(UncompressDexFilesUncompressedDexTargetSdk::for_number(2), None);
		assert_eq!(BundleConfigBundleType::value_of("UNRECOGNIZED"), BundleConfigBundleType::Unrecognized);
		assert_eq!(BundleConfigBundleType::value_of("APEX").get_number(), BundleConfigBundleType::APEX_VALUE);
		assert_eq!(UncompressNativeLibrariesPageAlignment::PageAlignment64k.get_number(), 3);
		assert_eq!(CompressionApkCompressionAlgorithm::P7zip.to_string(), "P7ZIP");
		assert!(std::ptr::eq(
			StandaloneConfigFeatureModulesMode::get_descriptor(),
			&STANDALONE_CONFIG_FEATURE_MODULES_MODE_ENUM
		));
		assert_eq!(BUNDLE_CONFIG_BUNDLE_TYPE_ENUM.name, "BundleType");
		assert_eq!(SPLIT_DIMENSION_VALUE_ENUM.find_value_by_number(6), Some("DEVICE_TIER"));
	}
}
