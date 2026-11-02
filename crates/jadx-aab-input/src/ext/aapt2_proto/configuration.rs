// Ported from aapt2-proto 9.2.1-15009934 Configuration.proto (com/android/aapt/ConfigurationOuterClass.java)
//
// `ConfigurationOuterClass.Configuration` (`aapt.pb.Configuration`, proto3) and its 15 nested enums
// (PORTING.md resolved question 19n): the `.proto` (verbatim copy in `proto/Configuration.proto`)
// transcribed into the static `CONFIGURATION` / `*_ENUM` tables of the schema-driven `protobuf`
// subset; `Configuration` is the typed wrapper with the generated getters. Field order is the
// declaration order of the `.proto` (`sdk_version_minor = 27` precedes `grammatical_gender = 26`),
// as in the compiled descriptor; TextFormat sorts by number.
//
// Each enum follows the generated `ProtocolMessageEnum`: the declared constants plus
// `UNRECOGNIZED` (last ordinal), `getNumber()` throwing `IllegalArgumentException("Can't get the
// number of an unknown enum value.")` for `UNRECOGNIZED`, `forNumber(int)` (`None` = null) and
// `X_VALUE` constants. The typed getter `getX()` maps a number with no constant (proto3 enums are
// open) to `UNRECOGNIZED`; `getXValue()` returns the raw number.

use std::fmt;

use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::io::InputStream;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JResult, JStr};
use jadx_java::jthrow;

use crate::ext::protobuf::message::{EnumDef, FieldDef, FieldType, Msg, MsgDef, Syntax};
use crate::ext::protobuf::text_format;

/// Java canonical name prefix of the nested enums (`Enum.valueOf` error text).
const ENUM_CANONICAL_PREFIX: &str = "com.android.aapt.ConfigurationOuterClass.Configuration.";

macro_rules! proto_enum {
	(
		$(#[$meta:meta])*
		$name:ident, $def:ident,
		[$(($variant:ident, $cname:literal, $vconst:ident, $num:literal)),* $(,)?]
	) => {
		/// Descriptor of the enum (`getDescriptor()`); open (proto3).
		pub static $def: EnumDef = EnumDef {
			name: stringify!($name),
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
					None => jthrow!(
						ILLEGAL_ARGUMENT_EXCEPTION,
						"No enum constant {}{}.{}",
						ENUM_CANONICAL_PREFIX,
						stringify!($name),
						name
					),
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

proto_enum!(
	/// `Configuration.LayoutDirection`.
	LayoutDirection, LAYOUT_DIRECTION_ENUM, [
	(LayoutDirectionUnset, "LAYOUT_DIRECTION_UNSET", LAYOUT_DIRECTION_UNSET_VALUE, 0),
	(LayoutDirectionLtr, "LAYOUT_DIRECTION_LTR", LAYOUT_DIRECTION_LTR_VALUE, 1),
	(LayoutDirectionRtl, "LAYOUT_DIRECTION_RTL", LAYOUT_DIRECTION_RTL_VALUE, 2),
]);

proto_enum!(
	/// `Configuration.ScreenLayoutSize`.
	ScreenLayoutSize, SCREEN_LAYOUT_SIZE_ENUM, [
	(ScreenLayoutSizeUnset, "SCREEN_LAYOUT_SIZE_UNSET", SCREEN_LAYOUT_SIZE_UNSET_VALUE, 0),
	(ScreenLayoutSizeSmall, "SCREEN_LAYOUT_SIZE_SMALL", SCREEN_LAYOUT_SIZE_SMALL_VALUE, 1),
	(ScreenLayoutSizeNormal, "SCREEN_LAYOUT_SIZE_NORMAL", SCREEN_LAYOUT_SIZE_NORMAL_VALUE, 2),
	(ScreenLayoutSizeLarge, "SCREEN_LAYOUT_SIZE_LARGE", SCREEN_LAYOUT_SIZE_LARGE_VALUE, 3),
	(ScreenLayoutSizeXlarge, "SCREEN_LAYOUT_SIZE_XLARGE", SCREEN_LAYOUT_SIZE_XLARGE_VALUE, 4),
]);

proto_enum!(
	/// `Configuration.ScreenLayoutLong`.
	ScreenLayoutLong, SCREEN_LAYOUT_LONG_ENUM, [
	(ScreenLayoutLongUnset, "SCREEN_LAYOUT_LONG_UNSET", SCREEN_LAYOUT_LONG_UNSET_VALUE, 0),
	(ScreenLayoutLongLong, "SCREEN_LAYOUT_LONG_LONG", SCREEN_LAYOUT_LONG_LONG_VALUE, 1),
	(ScreenLayoutLongNotlong, "SCREEN_LAYOUT_LONG_NOTLONG", SCREEN_LAYOUT_LONG_NOTLONG_VALUE, 2),
]);

proto_enum!(
	/// `Configuration.ScreenRound`.
	ScreenRound, SCREEN_ROUND_ENUM, [
	(ScreenRoundUnset, "SCREEN_ROUND_UNSET", SCREEN_ROUND_UNSET_VALUE, 0),
	(ScreenRoundRound, "SCREEN_ROUND_ROUND", SCREEN_ROUND_ROUND_VALUE, 1),
	(ScreenRoundNotround, "SCREEN_ROUND_NOTROUND", SCREEN_ROUND_NOTROUND_VALUE, 2),
]);

proto_enum!(
	/// `Configuration.WideColorGamut`.
	WideColorGamut, WIDE_COLOR_GAMUT_ENUM, [
	(WideColorGamutUnset, "WIDE_COLOR_GAMUT_UNSET", WIDE_COLOR_GAMUT_UNSET_VALUE, 0),
	(WideColorGamutWidecg, "WIDE_COLOR_GAMUT_WIDECG", WIDE_COLOR_GAMUT_WIDECG_VALUE, 1),
	(WideColorGamutNowidecg, "WIDE_COLOR_GAMUT_NOWIDECG", WIDE_COLOR_GAMUT_NOWIDECG_VALUE, 2),
]);

proto_enum!(
	/// `Configuration.Hdr`.
	Hdr, HDR_ENUM, [
	(HdrUnset, "HDR_UNSET", HDR_UNSET_VALUE, 0),
	(HdrHighdr, "HDR_HIGHDR", HDR_HIGHDR_VALUE, 1),
	(HdrLowdr, "HDR_LOWDR", HDR_LOWDR_VALUE, 2),
]);

proto_enum!(
	/// `Configuration.Orientation`.
	Orientation, ORIENTATION_ENUM, [
	(OrientationUnset, "ORIENTATION_UNSET", ORIENTATION_UNSET_VALUE, 0),
	(OrientationPort, "ORIENTATION_PORT", ORIENTATION_PORT_VALUE, 1),
	(OrientationLand, "ORIENTATION_LAND", ORIENTATION_LAND_VALUE, 2),
	(OrientationSquare, "ORIENTATION_SQUARE", ORIENTATION_SQUARE_VALUE, 3),
]);

proto_enum!(
	/// `Configuration.UiModeType`.
	UiModeType, UI_MODE_TYPE_ENUM, [
	(UiModeTypeUnset, "UI_MODE_TYPE_UNSET", UI_MODE_TYPE_UNSET_VALUE, 0),
	(UiModeTypeNormal, "UI_MODE_TYPE_NORMAL", UI_MODE_TYPE_NORMAL_VALUE, 1),
	(UiModeTypeDesk, "UI_MODE_TYPE_DESK", UI_MODE_TYPE_DESK_VALUE, 2),
	(UiModeTypeCar, "UI_MODE_TYPE_CAR", UI_MODE_TYPE_CAR_VALUE, 3),
	(UiModeTypeTelevision, "UI_MODE_TYPE_TELEVISION", UI_MODE_TYPE_TELEVISION_VALUE, 4),
	(UiModeTypeAppliance, "UI_MODE_TYPE_APPLIANCE", UI_MODE_TYPE_APPLIANCE_VALUE, 5),
	(UiModeTypeWatch, "UI_MODE_TYPE_WATCH", UI_MODE_TYPE_WATCH_VALUE, 6),
	(UiModeTypeVrheadset, "UI_MODE_TYPE_VRHEADSET", UI_MODE_TYPE_VRHEADSET_VALUE, 7),
]);

proto_enum!(
	/// `Configuration.UiModeNight`.
	UiModeNight, UI_MODE_NIGHT_ENUM, [
	(UiModeNightUnset, "UI_MODE_NIGHT_UNSET", UI_MODE_NIGHT_UNSET_VALUE, 0),
	(UiModeNightNight, "UI_MODE_NIGHT_NIGHT", UI_MODE_NIGHT_NIGHT_VALUE, 1),
	(UiModeNightNotnight, "UI_MODE_NIGHT_NOTNIGHT", UI_MODE_NIGHT_NOTNIGHT_VALUE, 2),
]);

proto_enum!(
	/// `Configuration.Touchscreen`.
	Touchscreen, TOUCHSCREEN_ENUM, [
	(TouchscreenUnset, "TOUCHSCREEN_UNSET", TOUCHSCREEN_UNSET_VALUE, 0),
	(TouchscreenNotouch, "TOUCHSCREEN_NOTOUCH", TOUCHSCREEN_NOTOUCH_VALUE, 1),
	(TouchscreenStylus, "TOUCHSCREEN_STYLUS", TOUCHSCREEN_STYLUS_VALUE, 2),
	(TouchscreenFinger, "TOUCHSCREEN_FINGER", TOUCHSCREEN_FINGER_VALUE, 3),
]);

proto_enum!(
	/// `Configuration.KeysHidden`.
	KeysHidden, KEYS_HIDDEN_ENUM, [
	(KeysHiddenUnset, "KEYS_HIDDEN_UNSET", KEYS_HIDDEN_UNSET_VALUE, 0),
	(KeysHiddenKeysexposed, "KEYS_HIDDEN_KEYSEXPOSED", KEYS_HIDDEN_KEYSEXPOSED_VALUE, 1),
	(KeysHiddenKeyshidden, "KEYS_HIDDEN_KEYSHIDDEN", KEYS_HIDDEN_KEYSHIDDEN_VALUE, 2),
	(KeysHiddenKeyssoft, "KEYS_HIDDEN_KEYSSOFT", KEYS_HIDDEN_KEYSSOFT_VALUE, 3),
]);

proto_enum!(
	/// `Configuration.Keyboard`.
	Keyboard, KEYBOARD_ENUM, [
	(KeyboardUnset, "KEYBOARD_UNSET", KEYBOARD_UNSET_VALUE, 0),
	(KeyboardNokeys, "KEYBOARD_NOKEYS", KEYBOARD_NOKEYS_VALUE, 1),
	(KeyboardQwerty, "KEYBOARD_QWERTY", KEYBOARD_QWERTY_VALUE, 2),
	(KeyboardTwelvekey, "KEYBOARD_TWELVEKEY", KEYBOARD_TWELVEKEY_VALUE, 3),
]);

proto_enum!(
	/// `Configuration.NavHidden`.
	NavHidden, NAV_HIDDEN_ENUM, [
	(NavHiddenUnset, "NAV_HIDDEN_UNSET", NAV_HIDDEN_UNSET_VALUE, 0),
	(NavHiddenNavexposed, "NAV_HIDDEN_NAVEXPOSED", NAV_HIDDEN_NAVEXPOSED_VALUE, 1),
	(NavHiddenNavhidden, "NAV_HIDDEN_NAVHIDDEN", NAV_HIDDEN_NAVHIDDEN_VALUE, 2),
]);

proto_enum!(
	/// `Configuration.Navigation`.
	Navigation, NAVIGATION_ENUM, [
	(NavigationUnset, "NAVIGATION_UNSET", NAVIGATION_UNSET_VALUE, 0),
	(NavigationNonav, "NAVIGATION_NONAV", NAVIGATION_NONAV_VALUE, 1),
	(NavigationDpad, "NAVIGATION_DPAD", NAVIGATION_DPAD_VALUE, 2),
	(NavigationTrackball, "NAVIGATION_TRACKBALL", NAVIGATION_TRACKBALL_VALUE, 3),
	(NavigationWheel, "NAVIGATION_WHEEL", NAVIGATION_WHEEL_VALUE, 4),
]);

proto_enum!(
	/// `Configuration.GrammaticalGender` (`GRAM_GENDER_USET` sic, as in the `.proto`).
	GrammaticalGender, GRAMMATICAL_GENDER_ENUM, [
	(GramGenderUset, "GRAM_GENDER_USET", GRAM_GENDER_USET_VALUE, 0),
	(GramGenderNeuter, "GRAM_GENDER_NEUTER", GRAM_GENDER_NEUTER_VALUE, 1),
	(GramGenderFeminine, "GRAM_GENDER_FEMININE", GRAM_GENDER_FEMININE_VALUE, 2),
	(GramGenderMasculine, "GRAM_GENDER_MASCULINE", GRAM_GENDER_MASCULINE_VALUE, 3),
]);

const fn scalar(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: None }
}

/// Descriptor of `aapt.pb.Configuration` (`Configuration.getDescriptor()`), fields in declaration
/// order.
pub static CONFIGURATION: MsgDef = MsgDef {
	name: "aapt.pb.Configuration",
	syntax: Syntax::Proto3,
	fields: &[
		scalar("mcc", 1, FieldType::UInt32),
		scalar("mnc", 2, FieldType::UInt32),
		scalar("locale", 3, FieldType::String),
		scalar("layout_direction", 4, FieldType::Enum(&LAYOUT_DIRECTION_ENUM)),
		scalar("screen_width", 5, FieldType::UInt32),
		scalar("screen_height", 6, FieldType::UInt32),
		scalar("screen_width_dp", 7, FieldType::UInt32),
		scalar("screen_height_dp", 8, FieldType::UInt32),
		scalar("smallest_screen_width_dp", 9, FieldType::UInt32),
		scalar("screen_layout_size", 10, FieldType::Enum(&SCREEN_LAYOUT_SIZE_ENUM)),
		scalar("screen_layout_long", 11, FieldType::Enum(&SCREEN_LAYOUT_LONG_ENUM)),
		scalar("screen_round", 12, FieldType::Enum(&SCREEN_ROUND_ENUM)),
		scalar("wide_color_gamut", 13, FieldType::Enum(&WIDE_COLOR_GAMUT_ENUM)),
		scalar("hdr", 14, FieldType::Enum(&HDR_ENUM)),
		scalar("orientation", 15, FieldType::Enum(&ORIENTATION_ENUM)),
		scalar("ui_mode_type", 16, FieldType::Enum(&UI_MODE_TYPE_ENUM)),
		scalar("ui_mode_night", 17, FieldType::Enum(&UI_MODE_NIGHT_ENUM)),
		scalar("density", 18, FieldType::UInt32),
		scalar("touchscreen", 19, FieldType::Enum(&TOUCHSCREEN_ENUM)),
		scalar("keys_hidden", 20, FieldType::Enum(&KEYS_HIDDEN_ENUM)),
		scalar("keyboard", 21, FieldType::Enum(&KEYBOARD_ENUM)),
		scalar("nav_hidden", 22, FieldType::Enum(&NAV_HIDDEN_ENUM)),
		scalar("navigation", 23, FieldType::Enum(&NAVIGATION_ENUM)),
		scalar("sdk_version", 24, FieldType::UInt32),
		scalar("sdk_version_minor", 27, FieldType::UInt32),
		scalar("grammatical_gender", 26, FieldType::Enum(&GRAMMATICAL_GENDER_ENUM)),
		scalar("product", 25, FieldType::String),
	],
	oneofs: &[],
};

/// `com.android.aapt.ConfigurationOuterClass.Configuration`: the requirements a device must have
/// for a resource to be matched and selected.
#[derive(Clone, Debug, PartialEq)]
pub struct Configuration {
	msg: Msg,
}

impl Configuration {
	pub const MCC_FIELD_NUMBER: i32 = 1;
	pub const MNC_FIELD_NUMBER: i32 = 2;
	pub const LOCALE_FIELD_NUMBER: i32 = 3;
	pub const LAYOUT_DIRECTION_FIELD_NUMBER: i32 = 4;
	pub const SCREEN_WIDTH_FIELD_NUMBER: i32 = 5;
	pub const SCREEN_HEIGHT_FIELD_NUMBER: i32 = 6;
	pub const SCREEN_WIDTH_DP_FIELD_NUMBER: i32 = 7;
	pub const SCREEN_HEIGHT_DP_FIELD_NUMBER: i32 = 8;
	pub const SMALLEST_SCREEN_WIDTH_DP_FIELD_NUMBER: i32 = 9;
	pub const SCREEN_LAYOUT_SIZE_FIELD_NUMBER: i32 = 10;
	pub const SCREEN_LAYOUT_LONG_FIELD_NUMBER: i32 = 11;
	pub const SCREEN_ROUND_FIELD_NUMBER: i32 = 12;
	pub const WIDE_COLOR_GAMUT_FIELD_NUMBER: i32 = 13;
	pub const HDR_FIELD_NUMBER: i32 = 14;
	pub const ORIENTATION_FIELD_NUMBER: i32 = 15;
	pub const UI_MODE_TYPE_FIELD_NUMBER: i32 = 16;
	pub const UI_MODE_NIGHT_FIELD_NUMBER: i32 = 17;
	pub const DENSITY_FIELD_NUMBER: i32 = 18;
	pub const TOUCHSCREEN_FIELD_NUMBER: i32 = 19;
	pub const KEYS_HIDDEN_FIELD_NUMBER: i32 = 20;
	pub const KEYBOARD_FIELD_NUMBER: i32 = 21;
	pub const NAV_HIDDEN_FIELD_NUMBER: i32 = 22;
	pub const NAVIGATION_FIELD_NUMBER: i32 = 23;
	pub const SDK_VERSION_FIELD_NUMBER: i32 = 24;
	pub const SDK_VERSION_MINOR_FIELD_NUMBER: i32 = 27;
	pub const GRAMMATICAL_GENDER_FIELD_NUMBER: i32 = 26;
	pub const PRODUCT_FIELD_NUMBER: i32 = 25;

	/// Wraps a parsed message of type `CONFIGURATION` (a `getX()` of a containing message, e.g.
	/// `Resources.ConfigValue.getConfig()`).
	pub fn from_msg(msg: Msg) -> Configuration {
		assert!(
			std::ptr::eq(msg.def(), &CONFIGURATION),
			"protobuf: {} is not aapt.pb.Configuration",
			msg.def().name
		);
		Configuration { msg }
	}

	/// The underlying schema-driven message.
	pub fn msg(&self) -> &Msg {
		&self.msg
	}

	/// `Configuration.getDescriptor()`.
	pub fn get_descriptor() -> &'static MsgDef {
		&CONFIGURATION
	}

	/// `Configuration.getDefaultInstance()`.
	pub fn get_default_instance() -> Configuration {
		Configuration { msg: Msg::default_instance(&CONFIGURATION) }
	}

	/// `Configuration.parseFrom(byte[])`.
	pub fn parse_from_bytes(data: &[u8]) -> JResult<Configuration> {
		Ok(Configuration { msg: Msg::parse_from_bytes(&CONFIGURATION, data)? })
	}

	/// `Configuration.parseFrom(InputStream)`.
	pub fn parse_from_input_stream(input: &mut dyn InputStream) -> JResult<Configuration> {
		Ok(Configuration { msg: Msg::parse_from_input_stream(&CONFIGURATION, input)? })
	}

	/// `toString()` = `TextFormat.printer().printToString(this)`.
	pub fn to_jstring(&self) -> JStr {
		text_format::print_to_string(&self.msg)
	}

	/// `getSerializedSize()`.
	pub fn get_serialized_size(&self) -> i32 {
		self.msg.get_serialized_size()
	}

	/// `getMcc()`: mobile country code.
	pub fn get_mcc(&self) -> i32 {
		self.msg.get_int(Self::MCC_FIELD_NUMBER)
	}

	/// `getMnc()`: mobile network code.
	pub fn get_mnc(&self) -> i32 {
		self.msg.get_int(Self::MNC_FIELD_NUMBER)
	}

	/// `getLocale()`: BCP-47 locale tag.
	pub fn get_locale(&self) -> JStr {
		self.msg.get_string(Self::LOCALE_FIELD_NUMBER)
	}

	/// `getLocaleBytes()`.
	pub fn get_locale_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::LOCALE_FIELD_NUMBER)
	}

	pub fn get_layout_direction_value(&self) -> i32 {
		self.msg.get_enum_value(Self::LAYOUT_DIRECTION_FIELD_NUMBER)
	}

	pub fn get_layout_direction(&self) -> LayoutDirection {
		LayoutDirection::for_number(self.get_layout_direction_value()).unwrap_or(LayoutDirection::Unrecognized)
	}

	pub fn get_screen_width(&self) -> i32 {
		self.msg.get_int(Self::SCREEN_WIDTH_FIELD_NUMBER)
	}

	pub fn get_screen_height(&self) -> i32 {
		self.msg.get_int(Self::SCREEN_HEIGHT_FIELD_NUMBER)
	}

	pub fn get_screen_width_dp(&self) -> i32 {
		self.msg.get_int(Self::SCREEN_WIDTH_DP_FIELD_NUMBER)
	}

	pub fn get_screen_height_dp(&self) -> i32 {
		self.msg.get_int(Self::SCREEN_HEIGHT_DP_FIELD_NUMBER)
	}

	pub fn get_smallest_screen_width_dp(&self) -> i32 {
		self.msg.get_int(Self::SMALLEST_SCREEN_WIDTH_DP_FIELD_NUMBER)
	}

	pub fn get_screen_layout_size_value(&self) -> i32 {
		self.msg.get_enum_value(Self::SCREEN_LAYOUT_SIZE_FIELD_NUMBER)
	}

	pub fn get_screen_layout_size(&self) -> ScreenLayoutSize {
		ScreenLayoutSize::for_number(self.get_screen_layout_size_value()).unwrap_or(ScreenLayoutSize::Unrecognized)
	}

	pub fn get_screen_layout_long_value(&self) -> i32 {
		self.msg.get_enum_value(Self::SCREEN_LAYOUT_LONG_FIELD_NUMBER)
	}

	pub fn get_screen_layout_long(&self) -> ScreenLayoutLong {
		ScreenLayoutLong::for_number(self.get_screen_layout_long_value()).unwrap_or(ScreenLayoutLong::Unrecognized)
	}

	pub fn get_screen_round_value(&self) -> i32 {
		self.msg.get_enum_value(Self::SCREEN_ROUND_FIELD_NUMBER)
	}

	pub fn get_screen_round(&self) -> ScreenRound {
		ScreenRound::for_number(self.get_screen_round_value()).unwrap_or(ScreenRound::Unrecognized)
	}

	pub fn get_wide_color_gamut_value(&self) -> i32 {
		self.msg.get_enum_value(Self::WIDE_COLOR_GAMUT_FIELD_NUMBER)
	}

	pub fn get_wide_color_gamut(&self) -> WideColorGamut {
		WideColorGamut::for_number(self.get_wide_color_gamut_value()).unwrap_or(WideColorGamut::Unrecognized)
	}

	pub fn get_hdr_value(&self) -> i32 {
		self.msg.get_enum_value(Self::HDR_FIELD_NUMBER)
	}

	pub fn get_hdr(&self) -> Hdr {
		Hdr::for_number(self.get_hdr_value()).unwrap_or(Hdr::Unrecognized)
	}

	pub fn get_orientation_value(&self) -> i32 {
		self.msg.get_enum_value(Self::ORIENTATION_FIELD_NUMBER)
	}

	pub fn get_orientation(&self) -> Orientation {
		Orientation::for_number(self.get_orientation_value()).unwrap_or(Orientation::Unrecognized)
	}

	pub fn get_ui_mode_type_value(&self) -> i32 {
		self.msg.get_enum_value(Self::UI_MODE_TYPE_FIELD_NUMBER)
	}

	pub fn get_ui_mode_type(&self) -> UiModeType {
		UiModeType::for_number(self.get_ui_mode_type_value()).unwrap_or(UiModeType::Unrecognized)
	}

	pub fn get_ui_mode_night_value(&self) -> i32 {
		self.msg.get_enum_value(Self::UI_MODE_NIGHT_FIELD_NUMBER)
	}

	pub fn get_ui_mode_night(&self) -> UiModeNight {
		UiModeNight::for_number(self.get_ui_mode_night_value()).unwrap_or(UiModeNight::Unrecognized)
	}

	/// `getDensity()`: screen density in dpi.
	pub fn get_density(&self) -> i32 {
		self.msg.get_int(Self::DENSITY_FIELD_NUMBER)
	}

	pub fn get_touchscreen_value(&self) -> i32 {
		self.msg.get_enum_value(Self::TOUCHSCREEN_FIELD_NUMBER)
	}

	pub fn get_touchscreen(&self) -> Touchscreen {
		Touchscreen::for_number(self.get_touchscreen_value()).unwrap_or(Touchscreen::Unrecognized)
	}

	pub fn get_keys_hidden_value(&self) -> i32 {
		self.msg.get_enum_value(Self::KEYS_HIDDEN_FIELD_NUMBER)
	}

	pub fn get_keys_hidden(&self) -> KeysHidden {
		KeysHidden::for_number(self.get_keys_hidden_value()).unwrap_or(KeysHidden::Unrecognized)
	}

	pub fn get_keyboard_value(&self) -> i32 {
		self.msg.get_enum_value(Self::KEYBOARD_FIELD_NUMBER)
	}

	pub fn get_keyboard(&self) -> Keyboard {
		Keyboard::for_number(self.get_keyboard_value()).unwrap_or(Keyboard::Unrecognized)
	}

	pub fn get_nav_hidden_value(&self) -> i32 {
		self.msg.get_enum_value(Self::NAV_HIDDEN_FIELD_NUMBER)
	}

	pub fn get_nav_hidden(&self) -> NavHidden {
		NavHidden::for_number(self.get_nav_hidden_value()).unwrap_or(NavHidden::Unrecognized)
	}

	pub fn get_navigation_value(&self) -> i32 {
		self.msg.get_enum_value(Self::NAVIGATION_FIELD_NUMBER)
	}

	pub fn get_navigation(&self) -> Navigation {
		Navigation::for_number(self.get_navigation_value()).unwrap_or(Navigation::Unrecognized)
	}

	pub fn get_sdk_version(&self) -> i32 {
		self.msg.get_int(Self::SDK_VERSION_FIELD_NUMBER)
	}

	pub fn get_sdk_version_minor(&self) -> i32 {
		self.msg.get_int(Self::SDK_VERSION_MINOR_FIELD_NUMBER)
	}

	pub fn get_grammatical_gender_value(&self) -> i32 {
		self.msg.get_enum_value(Self::GRAMMATICAL_GENDER_FIELD_NUMBER)
	}

	pub fn get_grammatical_gender(&self) -> GrammaticalGender {
		GrammaticalGender::for_number(self.get_grammatical_gender_value()).unwrap_or(GrammaticalGender::Unrecognized)
	}

	/// `getProduct()` (build-time only dimension).
	pub fn get_product(&self) -> JStr {
		self.msg.get_string(Self::PRODUCT_FIELD_NUMBER)
	}

	/// `getProductBytes()`.
	pub fn get_product_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PRODUCT_FIELD_NUMBER)
	}
}

impl From<Msg> for Configuration {
	fn from(msg: Msg) -> Configuration {
		Configuration::from_msg(msg)
	}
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

	/// `<hex input (- = empty)>\t<result>` as printed by `ConfGen.java` (aapt2-proto
	/// 9.2.1-15009934 + protobuf-java 3.25.3) for `Configuration.parseFrom(byte[])`; its
	/// `parseFrom(InputStream)` run printed the same for every case. A result is `ERR <exception>`
	/// or `OK ` + every getter in declaration order (`getXValue()` then `getX()` for enums),
	/// `getSerializedSize()` and `toString()`, comma-separated; strings quoted with `\`, `"`,
	/// newline and NUL escaped.
	const EXPECTED: &str = r#"
-	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",0,""
08b602 108402	OK 310,260,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",6,"mcc: 310\nmnc: 260\n"
1a06656e2d725553	OK 0,0,"en-rUS",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",8,"locale: \"en-rUS\"\n"
2002 5003 5801 6002 6801 7002 7802 800107 880101 980103 a00103 a80102 b00102 b80104 d00103	OK 0,0,"",2,LAYOUT_DIRECTION_RTL,0,0,0,0,0,3,SCREEN_LAYOUT_SIZE_LARGE,1,SCREEN_LAYOUT_LONG_LONG,2,SCREEN_ROUND_NOTROUND,1,WIDE_COLOR_GAMUT_WIDECG,2,HDR_LOWDR,2,ORIENTATION_LAND,7,UI_MODE_TYPE_VRHEADSET,1,UI_MODE_NIGHT_NIGHT,0,3,TOUCHSCREEN_FINGER,3,KEYS_HIDDEN_KEYSSOFT,2,KEYBOARD_QWERTY,2,NAV_HIDDEN_NAVHIDDEN,4,NAVIGATION_WHEEL,0,0,3,GRAM_GENDER_MASCULINE,"",38,"layout_direction: LAYOUT_DIRECTION_RTL\nscreen_layout_size: SCREEN_LAYOUT_SIZE_LARGE\nscreen_layout_long: SCREEN_LAYOUT_LONG_LONG\nscreen_round: SCREEN_ROUND_NOTROUND\nwide_color_gamut: WIDE_COLOR_GAMUT_WIDECG\nhdr: HDR_LOWDR\norientation: ORIENTATION_LAND\nui_mode_type: UI_MODE_TYPE_VRHEADSET\nui_mode_night: UI_MODE_NIGHT_NIGHT\ntouchscreen: TOUCHSCREEN_FINGER\nkeys_hidden: KEYS_HIDDEN_KEYSSOFT\nkeyboard: KEYBOARD_QWERTY\nnav_hidden: NAV_HIDDEN_NAVHIDDEN\nnavigation: NAVIGATION_WHEEL\ngrammatical_gender: GRAM_GENDER_MASCULINE\n"
2009 7863 d00105 8001ffffffff0f	OK 0,0,"",9,UNRECOGNIZED,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,99,UNRECOGNIZED,-1,UNRECOGNIZED,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,5,UNRECOGNIZED,"",19,"layout_direction: UNKNOWN_ENUM_VALUE_LayoutDirection_9\norientation: UNKNOWN_ENUM_VALUE_Orientation_99\nui_mode_type: UNKNOWN_ENUM_VALUE_UiModeType_-1\ngrammatical_gender: UNKNOWN_ENUM_VALUE_GrammaticalGender_5\n"
28e00f 30b009 38ffffffff0f 40d005 48d804 9001a003 c00121 d80101	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,2016,1200,-1,720,600,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,416,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,33,1,0,GRAM_GENDER_USET,"",28,"screen_width: 2016\nscreen_height: 1200\nscreen_width_dp: 4294967295\nscreen_height_dp: 720\nsmallest_screen_width_dp: 600\ndensity: 416\nsdk_version: 33\nsdk_version_minor: 1\n"
ca0106746162 6c6574	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"tablet",9,"product: \"tablet\"\n"
0800 2000 1a00 c00100	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",0,""
f00105 e00107	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",6,"28: 7\n30: 5\n"
0d01000000	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",5,"1: 0x00000001\n"
0801 0802	OK 2,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",2,"mcc: 2\n"
1a01ff	ERR com.google.protobuf.InvalidProtocolBufferException: Protocol message had invalid UTF-8.
08	ERR com.google.protobuf.InvalidProtocolBufferException: While parsing a protocol message, the input ended unexpectedly in the middle of a field.  This could mean either that the input has been truncated or that an embedded message misreported its own length.
ca0101c3	ERR com.google.protobuf.InvalidProtocolBufferException: Protocol message had invalid UTF-8.
900180808080 08	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,-2147483648,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",7,"density: 2147483648\n"
20ffffffffffffffffff01	OK 0,0,"",-1,UNRECOGNIZED,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",11,"layout_direction: UNKNOWN_ENUM_VALUE_LayoutDirection_-1\n"
1a02c3a9	OK 0,0,"é",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",4,"locale: \"\\303\\251\"\n"
08ffffffffffffffffff01	OK -1,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",6,"mcc: 4294967295\n"
d00102 c80101	OK 0,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,2,GRAM_GENDER_FEMININE,"",6,"grammatical_gender: GRAM_GENDER_FEMININE\n25: 1\n"
0805 0d01000000 0806	OK 6,0,"",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"",7,"mcc: 6\n1: 0x00000001\n"
08b602 108402 1a05667200434100 2001 2801 3002 3803 4004 4805 5002 5802 6001 6802 7001 7801 800104 880102 9001f001 980101 a00102 a80103 b00101 b80102 c0011c ca010174 d00101 d80102	ERR com.google.protobuf.InvalidProtocolBufferException: Protocol message contained an invalid tag (zero).
08b602 108402 1a0566722d4341 2001 2801 3002 3803 4004 4805 5002 5802 6001 6802 7001 7801 800104 880102 9001f001 980101 a00102 a80103 b00101 b80102 c0011c ca010174 d00101 d80102	OK 310,260,"fr-CA",1,LAYOUT_DIRECTION_LTR,1,2,3,4,5,2,SCREEN_LAYOUT_SIZE_NORMAL,2,SCREEN_LAYOUT_LONG_NOTLONG,1,SCREEN_ROUND_ROUND,2,WIDE_COLOR_GAMUT_NOWIDECG,1,HDR_HIGHDR,1,ORIENTATION_PORT,4,UI_MODE_TYPE_TELEVISION,2,UI_MODE_NIGHT_NOTNIGHT,240,1,TOUCHSCREEN_NOTOUCH,2,KEYS_HIDDEN_KEYSHIDDEN,3,KEYBOARD_TWELVEKEY,1,NAV_HIDDEN_NAVEXPOSED,2,NAVIGATION_DPAD,28,2,1,GRAM_GENDER_NEUTER,"t",75,"mcc: 310\nmnc: 260\nlocale: \"fr-CA\"\nlayout_direction: LAYOUT_DIRECTION_LTR\nscreen_width: 1\nscreen_height: 2\nscreen_width_dp: 3\nscreen_height_dp: 4\nsmallest_screen_width_dp: 5\nscreen_layout_size: SCREEN_LAYOUT_SIZE_NORMAL\nscreen_layout_long: SCREEN_LAYOUT_LONG_NOTLONG\nscreen_round: SCREEN_ROUND_ROUND\nwide_color_gamut: WIDE_COLOR_GAMUT_NOWIDECG\nhdr: HDR_HIGHDR\norientation: ORIENTATION_PORT\nui_mode_type: UI_MODE_TYPE_TELEVISION\nui_mode_night: UI_MODE_NIGHT_NOTNIGHT\ndensity: 240\ntouchscreen: TOUCHSCREEN_NOTOUCH\nkeys_hidden: KEYS_HIDDEN_KEYSHIDDEN\nkeyboard: KEYBOARD_TWELVEKEY\nnav_hidden: NAV_HIDDEN_NAVEXPOSED\nnavigation: NAVIGATION_DPAD\nsdk_version: 28\nproduct: \"t\"\ngrammatical_gender: GRAM_GENDER_NEUTER\nsdk_version_minor: 2\n"
1a03610062 ca01025c22	OK 0,0,"a\0b",0,LAYOUT_DIRECTION_UNSET,0,0,0,0,0,0,SCREEN_LAYOUT_SIZE_UNSET,0,SCREEN_LAYOUT_LONG_UNSET,0,SCREEN_ROUND_UNSET,0,WIDE_COLOR_GAMUT_UNSET,0,HDR_UNSET,0,ORIENTATION_UNSET,0,UI_MODE_TYPE_UNSET,0,UI_MODE_NIGHT_UNSET,0,0,TOUCHSCREEN_UNSET,0,KEYS_HIDDEN_UNSET,0,KEYBOARD_UNSET,0,NAV_HIDDEN_UNSET,0,NAVIGATION_UNSET,0,0,0,GRAM_GENDER_USET,"\\\"",10,"locale: \"a\\000b\"\nproduct: \"\\\\\\\"\"\n"
"#;

	fn esc(s: &str) -> String {
		s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\0', "\\0")
	}

	fn dump(c: &Configuration) -> String {
		let fields: Vec<String> = vec![
			c.get_mcc().to_string(),
			c.get_mnc().to_string(),
			format!("\"{}\"", esc(&c.get_locale().to_string())),
			c.get_layout_direction_value().to_string(),
			c.get_layout_direction().to_string(),
			c.get_screen_width().to_string(),
			c.get_screen_height().to_string(),
			c.get_screen_width_dp().to_string(),
			c.get_screen_height_dp().to_string(),
			c.get_smallest_screen_width_dp().to_string(),
			c.get_screen_layout_size_value().to_string(),
			c.get_screen_layout_size().to_string(),
			c.get_screen_layout_long_value().to_string(),
			c.get_screen_layout_long().to_string(),
			c.get_screen_round_value().to_string(),
			c.get_screen_round().to_string(),
			c.get_wide_color_gamut_value().to_string(),
			c.get_wide_color_gamut().to_string(),
			c.get_hdr_value().to_string(),
			c.get_hdr().to_string(),
			c.get_orientation_value().to_string(),
			c.get_orientation().to_string(),
			c.get_ui_mode_type_value().to_string(),
			c.get_ui_mode_type().to_string(),
			c.get_ui_mode_night_value().to_string(),
			c.get_ui_mode_night().to_string(),
			c.get_density().to_string(),
			c.get_touchscreen_value().to_string(),
			c.get_touchscreen().to_string(),
			c.get_keys_hidden_value().to_string(),
			c.get_keys_hidden().to_string(),
			c.get_keyboard_value().to_string(),
			c.get_keyboard().to_string(),
			c.get_nav_hidden_value().to_string(),
			c.get_nav_hidden().to_string(),
			c.get_navigation_value().to_string(),
			c.get_navigation().to_string(),
			c.get_sdk_version().to_string(),
			c.get_sdk_version_minor().to_string(),
			c.get_grammatical_gender_value().to_string(),
			c.get_grammatical_gender().to_string(),
			format!("\"{}\"", esc(&c.get_product().to_string())),
			c.get_serialized_size().to_string(),
			format!("\"{}\"", esc(&c.to_jstring().to_string())),
		];
		format!("OK {}", fields.join(","))
	}

	fn result(r: JResult<Configuration>) -> String {
		match r {
			Ok(c) => dump(&c),
			Err(e) => format!("ERR {}", e),
		}
	}

	fn cases() -> impl Iterator<Item = (&'static str, &'static str)> {
		EXPECTED.lines().filter(|l| !l.is_empty()).map(|l| l.split_once('\t').unwrap())
	}

	#[test]
	fn parse_from_bytes_matches_aapt2_proto() {
		for (hex, expected) in cases() {
			assert_eq!(result(Configuration::parse_from_bytes(&h(hex))), expected, "[{}]", hex);
		}
	}

	#[test]
	fn parse_from_input_stream_matches_aapt2_proto() {
		for (hex, expected) in cases() {
			let mut input = ByteArrayInputStream::new(h(hex).into_iter().map(|b| b as i8).collect());
			assert_eq!(result(Configuration::parse_from_input_stream(&mut input)), expected, "[{}]", hex);
		}
	}

	#[test]
	fn bytes_getters() {
		let c = Configuration::parse_from_bytes(&h("1a02c3a9 ca0101 74")).unwrap();
		assert_eq!(c.get_locale_bytes(), vec![0xc3, 0xa9]);
		assert_eq!(c.get_product_bytes(), b"t".to_vec());
	}

	#[test]
	fn default_instance() {
		let d = Configuration::get_default_instance();
		assert_eq!(d, Configuration::parse_from_bytes(&[]).unwrap());
		assert_eq!(d.get_serialized_size(), 0);
		assert_eq!(d.get_grammatical_gender(), GrammaticalGender::GramGenderUset);
		assert!(std::ptr::eq(Configuration::get_descriptor(), &CONFIGURATION));
		let m = Msg::parse_from_bytes(&CONFIGURATION, &h("08b602")).unwrap();
		let c = Configuration::from(m.clone());
		assert_eq!((c.get_mcc(), c.msg()), (310, &m));
	}

	/// Field names / numbers in descriptor order, as `Configuration.getDescriptor().getFields()`
	/// lists them in 9.2.1-15009934.
	#[test]
	fn descriptor_matches_aapt2_proto() {
		let got: Vec<String> = CONFIGURATION.fields.iter().map(|f| format!("{}={}", f.name, f.number)).collect();
		assert_eq!(
			got.join(","),
			"mcc=1,mnc=2,locale=3,layout_direction=4,screen_width=5,screen_height=6,screen_width_dp=7,\
			screen_height_dp=8,smallest_screen_width_dp=9,screen_layout_size=10,screen_layout_long=11,\
			screen_round=12,wide_color_gamut=13,hdr=14,orientation=15,ui_mode_type=16,ui_mode_night=17,\
			density=18,touchscreen=19,keys_hidden=20,keyboard=21,nav_hidden=22,navigation=23,sdk_version=24,\
			sdk_version_minor=27,grammatical_gender=26,product=25"
		);
	}

	/// Texts printed by the real `Configuration.Hdr` / `GrammaticalGender` (9.2.1-15009934).
	#[test]
	fn enums_match_aapt2_proto() {
		let e = java_try(|| Ok(Hdr::Unrecognized.get_number())).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IllegalArgumentException: Can't get the number of an unknown enum value.");
		let e = java_try(|| Ok(Hdr::value_of("NOPE"))).unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: No enum constant com.android.aapt.ConfigurationOuterClass.Configuration.Hdr.NOPE"
		);
		assert_eq!(Hdr::Unrecognized.ordinal(), 3);
		let names: Vec<&str> = GrammaticalGender::values().iter().map(|g| g.name()).collect();
		assert_eq!(
			format!("[{}]", names.join(", ")),
			"[GRAM_GENDER_USET, GRAM_GENDER_NEUTER, GRAM_GENDER_FEMININE, GRAM_GENDER_MASCULINE, UNRECOGNIZED]"
		);
		assert_eq!(Hdr::for_number(3), None);
		assert_eq!(Hdr::for_number(2), Some(Hdr::HdrLowdr));
		assert_eq!(Hdr::value_of("HDR_HIGHDR").get_number(), Hdr::HDR_HIGHDR_VALUE);
		assert_eq!(UiModeType::UiModeTypeVrheadset.get_number(), 7);
		assert_eq!(Navigation::Unrecognized.to_string(), "UNRECOGNIZED");
		assert!(std::ptr::eq(Orientation::get_descriptor(), &ORIENTATION_ENUM));
		assert_eq!(ORIENTATION_ENUM.find_value_by_number(3), Some("ORIENTATION_SQUARE"));
	}
}
