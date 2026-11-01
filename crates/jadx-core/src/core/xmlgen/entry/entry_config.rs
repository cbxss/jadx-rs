// Ported from jadx-core/src/main/java/jadx/core/xmlgen/entry/EntryConfig.java

use std::fmt;

use crate::java::{JStr, JStrBuilder, JavaHash};

/// Original source code can be found
/// <a href=
/// "https://raw.githubusercontent.com/iBotPeaches/Apktool/master/brut.apktool/apktool-lib/src/main/java/brut/androlib/res/data/ResConfigFlags.java">here</a>
#[derive(Debug)]
pub struct EntryConfig {
	pub mcc: i16,
	pub mnc: i16,

	pub language: Box<[u16]>,
	pub region: Box<[u16]>,

	pub orientation: i8,
	pub touchscreen: i8,
	pub density: i32,

	pub keyboard: i8,
	pub navigation: i8,
	pub input_flags: i8,
	pub grammatical_inflection: i8,

	pub screen_width: i16,
	pub screen_height: i16,

	pub sdk_version: i16,

	pub screen_layout: i8,
	pub ui_mode: i8,
	pub smallest_screen_width_dp: i16,

	pub screen_width_dp: i16,
	pub screen_height_dp: i16,

	locale_script: Option<Box<[u16]>>,
	locale_variant: Option<Box<[u16]>>,

	screen_layout2: i8,
	color_mode: i8,

	pub is_invalid: bool,

	m_qualifiers: JStr,

	size: i32,
}

impl EntryConfig {
	#[allow(clippy::too_many_arguments)]
	pub fn new(
		mcc: i16,
		mnc: i16,
		language: Box<[u16]>,
		region: Box<[u16]>,
		mut orientation: i8,
		mut touchscreen: i8,
		mut density: i32,
		mut keyboard: i8,
		mut navigation: i8,
		input_flags: i8,
		grammatical_inflection: i8,
		screen_width: i16,
		screen_height: i16,
		sdk_version: i16,
		screen_layout: i8,
		ui_mode: i8,
		smallest_screen_width_dp: i16,
		screen_width_dp: i16,
		screen_height_dp: i16,
		mut locale_script: Option<Box<[u16]>>,
		mut locale_variant: Option<Box<[u16]>>,
		screen_layout2: i8,
		color_mode: i8,
		mut is_invalid: bool,
		size: i32,
	) -> EntryConfig {
		if orientation < 0 || orientation > 3 {
			tracing::warn!("Invalid orientation value: {}", orientation);
			orientation = 0;
			is_invalid = true;
		}
		if touchscreen < 0 || touchscreen > 3 {
			tracing::warn!("Invalid touchscreen value: {}", touchscreen);
			touchscreen = 0;
			is_invalid = true;
		}
		if density < -1 {
			tracing::warn!("Invalid density value: {}", density);
			density = 0;
			is_invalid = true;
		}
		if keyboard < 0 || keyboard > 3 {
			tracing::warn!("Invalid keyboard value: {}", keyboard);
			keyboard = 0;
			is_invalid = true;
		}
		if navigation < 0 || navigation > 4 {
			tracing::warn!("Invalid navigation value: {}", navigation);
			navigation = 0;
			is_invalid = true;
		}

		if locale_script.as_ref().is_some_and(|s| s.len() != 0) {
			if locale_script.as_ref().unwrap()[0] == 0 {
				locale_script = None;
			}
		} else {
			locale_script = None;
		}

		if locale_variant.as_ref().is_some_and(|s| s.len() != 0) {
			if locale_variant.as_ref().unwrap()[0] == 0 {
				locale_variant = None;
			}
		} else {
			locale_variant = None;
		}

		let mut this = EntryConfig {
			mcc,
			mnc,
			language,
			region,
			orientation,
			touchscreen,
			density,
			keyboard,
			navigation,
			input_flags,
			grammatical_inflection,
			screen_width,
			screen_height,
			sdk_version,
			screen_layout,
			ui_mode,
			smallest_screen_width_dp,
			screen_width_dp,
			screen_height_dp,
			locale_script,
			locale_variant,
			screen_layout2,
			color_mode,
			is_invalid,
			// assigned below (Java: field still null until generateQualifiers returns)
			m_qualifiers: JStr::new(),
			size,
		};
		this.m_qualifiers = this.generate_qualifiers();
		this
	}

	pub fn get_qualifiers(&self) -> JStr {
		self.m_qualifiers.clone()
	}

	fn generate_qualifiers(&self) -> JStr {
		let mut ret = JStrBuilder::new();
		if self.mcc != 0 {
			ret.append_str("-mcc").append_str(&format!("{:03}", self.mcc));
			if self.mnc as i32 != MNC_ZERO {
				if self.mnc != 0 {
					ret.append_str("-mnc");
					if self.size <= 32 {
						if self.mnc > 0 && self.mnc < 10 {
							ret.append_str(&format!("{:02}", self.mnc));
						} else {
							ret.append_str(&format!("{:03}", self.mnc));
						}
					} else {
						ret.append_str(&self.mnc.to_string());
					}
				}
			} else {
				ret.append_str("-mnc00");
			}
		} else if self.mnc != 0 {
			ret.append_str("-mnc").append_str(&self.mnc.to_string());
		}
		ret.append(&self.get_locale_string());

		match self.grammatical_inflection {
			GRAMMATICAL_GENDER_NEUTER => {
				ret.append_str("-neuter");
			}
			GRAMMATICAL_GENDER_FEMININE => {
				ret.append_str("-feminine");
			}
			GRAMMATICAL_GENDER_MASCULINE => {
				ret.append_str("-masculine");
			}
			_ => {}
		}

		match (self.screen_layout as i32) & (MASK_LAYOUTDIR as i32) {
			v if v == SCREENLAYOUT_LAYOUTDIR_RTL as i32 => {
				ret.append_str("-ldrtl");
			}
			v if v == SCREENLAYOUT_LAYOUTDIR_LTR as i32 => {
				ret.append_str("-ldltr");
			}
			_ => {}
		}
		if self.smallest_screen_width_dp != 0 {
			ret.append_str("-sw").append_str(&self.smallest_screen_width_dp.to_string()).append_str("dp");
		}
		if self.screen_width_dp != 0 {
			ret.append_str("-w").append_str(&self.screen_width_dp.to_string()).append_str("dp");
		}
		if self.screen_height_dp != 0 {
			ret.append_str("-h").append_str(&self.screen_height_dp.to_string()).append_str("dp");
		}
		match (self.screen_layout as i32) & (MASK_SCREENSIZE as i32) {
			v if v == SCREENSIZE_SMALL as i32 => {
				ret.append_str("-small");
			}
			v if v == SCREENSIZE_NORMAL as i32 => {
				ret.append_str("-normal");
			}
			v if v == SCREENSIZE_LARGE as i32 => {
				ret.append_str("-large");
			}
			v if v == SCREENSIZE_XLARGE as i32 => {
				ret.append_str("-xlarge");
			}
			_ => {}
		}
		match (self.screen_layout as i32) & (MASK_SCREENLONG as i32) {
			v if v == SCREENLONG_YES as i32 => {
				ret.append_str("-long");
			}
			v if v == SCREENLONG_NO as i32 => {
				ret.append_str("-notlong");
			}
			_ => {}
		}
		match (self.screen_layout2 as i32) & (MASK_SCREENROUND as i32) {
			v if v == SCREENLAYOUT_ROUND_NO as i32 => {
				ret.append_str("-notround");
			}
			v if v == SCREENLAYOUT_ROUND_YES as i32 => {
				ret.append_str("-round");
			}
			_ => {}
		}
		match (self.color_mode as i32) & (COLOR_HDR_MASK as i32) {
			v if v == COLOR_HDR_YES as i32 => {
				ret.append_str("-highdr");
			}
			v if v == COLOR_HDR_NO as i32 => {
				ret.append_str("-lowdr");
			}
			_ => {}
		}
		match (self.color_mode as i32) & (COLOR_WIDE_MASK as i32) {
			v if v == COLOR_WIDE_YES as i32 => {
				ret.append_str("-widecg");
			}
			v if v == COLOR_WIDE_NO as i32 => {
				ret.append_str("-nowidecg");
			}
			_ => {}
		}
		match self.orientation {
			ORIENTATION_PORT => {
				ret.append_str("-port");
			}
			ORIENTATION_LAND => {
				ret.append_str("-land");
			}
			ORIENTATION_SQUARE => {
				ret.append_str("-square");
			}
			_ => {}
		}
		match (self.ui_mode as i32) & (MASK_UI_MODE_TYPE as i32) {
			v if v == UI_MODE_TYPE_CAR as i32 => {
				ret.append_str("-car");
			}
			v if v == UI_MODE_TYPE_DESK as i32 => {
				ret.append_str("-desk");
			}
			v if v == UI_MODE_TYPE_TELEVISION as i32 => {
				ret.append_str("-television");
			}
			v if v == UI_MODE_TYPE_SMALLUI as i32 => {
				ret.append_str("-smallui");
			}
			v if v == UI_MODE_TYPE_MEDIUMUI as i32 => {
				ret.append_str("-mediumui");
			}
			v if v == UI_MODE_TYPE_LARGEUI as i32 => {
				ret.append_str("-largeui");
			}
			v if v == UI_MODE_TYPE_GODZILLAUI as i32 => {
				ret.append_str("-godzillaui");
			}
			v if v == UI_MODE_TYPE_HUGEUI as i32 => {
				ret.append_str("-hugeui");
			}
			v if v == UI_MODE_TYPE_APPLIANCE as i32 => {
				ret.append_str("-appliance");
			}
			v if v == UI_MODE_TYPE_WATCH as i32 => {
				ret.append_str("-watch");
			}
			v if v == UI_MODE_TYPE_VR_HEADSET as i32 => {
				ret.append_str("-vrheadset");
			}
			_ => {}
		}
		match (self.ui_mode as i32) & (MASK_UI_MODE_NIGHT as i32) {
			v if v == UI_MODE_NIGHT_YES as i32 => {
				ret.append_str("-night");
			}
			v if v == UI_MODE_NIGHT_NO as i32 => {
				ret.append_str("-notnight");
			}
			_ => {}
		}
		match self.density {
			DENSITY_DEFAULT => {}
			DENSITY_LOW => {
				ret.append_str("-ldpi");
			}
			DENSITY_MEDIUM => {
				ret.append_str("-mdpi");
			}
			DENSITY_HIGH => {
				ret.append_str("-hdpi");
			}
			DENSITY_TV => {
				ret.append_str("-tvdpi");
			}
			DENSITY_XHIGH => {
				ret.append_str("-xhdpi");
			}
			DENSITY_XXHIGH => {
				ret.append_str("-xxhdpi");
			}
			DENSITY_XXXHIGH => {
				ret.append_str("-xxxhdpi");
			}
			DENSITY_ANY => {
				ret.append_str("-anydpi");
			}
			DENSITY_NONE => {
				ret.append_str("-nodpi");
			}
			_ => {
				ret.append_char('-' as u16).append_str(&self.density.to_string()).append_str("dpi");
			}
		}
		match self.touchscreen {
			TOUCHSCREEN_NOTOUCH => {
				ret.append_str("-notouch");
			}
			TOUCHSCREEN_STYLUS => {
				ret.append_str("-stylus");
			}
			TOUCHSCREEN_FINGER => {
				ret.append_str("-finger");
			}
			_ => {}
		}
		match (self.input_flags as i32) & (MASK_KEYSHIDDEN as i32) {
			v if v == KEYSHIDDEN_NO as i32 => {
				ret.append_str("-keysexposed");
			}
			v if v == KEYSHIDDEN_YES as i32 => {
				ret.append_str("-keyshidden");
			}
			v if v == KEYSHIDDEN_SOFT as i32 => {
				ret.append_str("-keyssoft");
			}
			_ => {}
		}
		match self.keyboard {
			KEYBOARD_NOKEYS => {
				ret.append_str("-nokeys");
			}
			KEYBOARD_QWERTY => {
				ret.append_str("-qwerty");
			}
			KEYBOARD_12KEY => {
				ret.append_str("-12key");
			}
			_ => {}
		}
		match (self.input_flags as i32) & (MASK_NAVHIDDEN as i32) {
			v if v == NAVHIDDEN_NO as i32 => {
				ret.append_str("-navexposed");
			}
			v if v == NAVHIDDEN_YES as i32 => {
				ret.append_str("-navhidden");
			}
			_ => {}
		}
		match self.navigation {
			NAVIGATION_NONAV => {
				ret.append_str("-nonav");
			}
			NAVIGATION_DPAD => {
				ret.append_str("-dpad");
			}
			NAVIGATION_TRACKBALL => {
				ret.append_str("-trackball");
			}
			NAVIGATION_WHEEL => {
				ret.append_str("-wheel");
			}
			_ => {}
		}
		if self.screen_width != 0 && self.screen_height != 0 {
			if self.screen_width > self.screen_height {
				ret.append_str(&format!("-{}x{}", self.screen_width, self.screen_height));
			} else {
				ret.append_str(&format!("-{}x{}", self.screen_height, self.screen_width));
			}
		}
		if self.sdk_version > 0 && self.sdk_version >= self.get_natural_sdk_version_requirement() {
			ret.append_str("-v").append_str(&self.sdk_version.to_string());
		}
		if self.is_invalid {
			// Java: ret.append("-ERR").append(sErrCounter++); (static int, post-increment)
			ret.append_str("-ERR");
			todo!("EntryConfig.java:408: static sErrCounter needs a RootNode field (no OWNERSHIP.tsv row) or a process static");
		}

		ret.build()
	}

	fn get_natural_sdk_version_requirement(&self) -> i16 {
		if (self.ui_mode as i32) & (MASK_UI_MODE_TYPE as i32) == UI_MODE_TYPE_VR_HEADSET as i32
			|| (self.color_mode as i32) & (COLOR_WIDE_MASK as i32) != 0
			|| ((self.color_mode as i32) & (COLOR_HDR_MASK as i32) != 0)
		{
			return SDK_OREO as i16;
		}
		if (self.screen_layout2 as i32) & (MASK_SCREENROUND as i32) != 0 {
			return SDK_MNC as i16;
		}
		if self.density == DENSITY_ANY {
			return SDK_LOLLIPOP as i16;
		}
		if self.smallest_screen_width_dp != 0 || self.screen_width_dp != 0 || self.screen_height_dp != 0 {
			return SDK_HONEYCOMB_MR2 as i16;
		}
		if (self.ui_mode as i32) & ((MASK_UI_MODE_TYPE as i32) | (MASK_UI_MODE_NIGHT as i32)) != UI_MODE_NIGHT_ANY as i32 {
			return SDK_FROYO as i16;
		}
		if (self.screen_layout as i32) & ((MASK_SCREENSIZE as i32) | (MASK_SCREENLONG as i32)) != SCREENSIZE_ANY as i32
			|| self.density != DENSITY_DEFAULT
		{
			return SDK_DONUT as i16;
		}
		0
	}

	fn get_locale_string(&self) -> JStr {
		let mut sb = JStrBuilder::new();

		// check for old style non BCP47 tags
		// allows values-xx-rXX, values-xx, values-xxx-rXX
		// denies values-xxx, anything else
		if self.locale_variant.is_none()
			&& self.locale_script.is_none()
			&& (self.region[0] != 0 || self.language[0] != 0)
			&& self.region.len() != 3
		{
			sb.append_char('-' as u16).append(&JStr::from_utf16(&self.language));
			if self.region[0] != 0 {
				sb.append_str("-r").append(&JStr::from_utf16(&self.region));
			}
		} else {
			// BCP47
			if self.language[0] == 0 && self.region[0] == 0 {
				return sb.build(); // early return, no language or region
			}
			sb.append_str("-b+");
			if self.language[0] != 0 {
				sb.append(&JStr::from_utf16(&self.language));
			}
			if let Some(locale_script) = &self.locale_script {
				if locale_script.len() == 4 {
					sb.append_char('+' as u16).append(&JStr::from_utf16(locale_script));
				}
			}
			if (self.region.len() == 2 || self.region.len() == 3) && self.region[0] != 0 {
				sb.append_char('+' as u16).append(&JStr::from_utf16(&self.region));
			}
			if let Some(locale_variant) = &self.locale_variant {
				if locale_variant.len() >= 5 {
					sb.append_char('+' as u16).append(&self.to_upper(locale_variant));
				}
			}
		}
		sb.build()
	}

	fn to_upper(&self, character: &[u16]) -> JStr {
		let mut sb = JStrBuilder::new();
		for &ch in character {
			let _ = ch;
			todo!("EntryConfig.java:473: needs crate::java::Character::to_upper_case(u16): Character.toUpperCase(char) simple case mapping");
		}
		sb.build()
	}

	pub fn to_jstring(&self) -> JStr {
		if !self.get_qualifiers().is_empty() {
			self.get_qualifiers()
		} else {
			JStr::from("[DEFAULT]")
		}
	}
}

impl fmt::Display for EntryConfig {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}

crate::java_to_string_no_cx!(EntryConfig);

/// Java `equals`: same class and equal `mQualifiers`.
impl PartialEq for EntryConfig {
	fn eq(&self, other: &Self) -> bool {
		self.m_qualifiers == other.m_qualifiers
	}
}

impl Eq for EntryConfig {}

impl JavaHash for EntryConfig {
	fn java_hash(&self) -> i32 {
		let mut hash: i32 = 17;
		hash = 31i32.wrapping_mul(hash).wrapping_add(self.m_qualifiers.java_hash());
		hash
	}
}

// TODO: Dirty static hack. This counter should be a part of ResPackage,
// but it would be hard right now and this feature is very rarely used.
// JAVA: private static int sErrCounter = 0; → unported (see todo! in generate_qualifiers; guide gap)

pub const SDK_BASE: i8 = 1;
pub const SDK_BASE_1_1: i8 = 2;
pub const SDK_CUPCAKE: i8 = 3;
pub const SDK_DONUT: i8 = 4;
pub const SDK_ECLAIR: i8 = 5;
pub const SDK_ECLAIR_0_1: i8 = 6;
pub const SDK_ECLAIR_MR1: i8 = 7;
pub const SDK_FROYO: i8 = 8;
pub const SDK_GINGERBREAD: i8 = 9;
pub const SDK_GINGERBREAD_MR1: i8 = 10;
pub const SDK_HONEYCOMB: i8 = 11;
pub const SDK_HONEYCOMB_MR1: i8 = 12;
pub const SDK_HONEYCOMB_MR2: i8 = 13;
pub const SDK_ICE_CREAM_SANDWICH: i8 = 14;
pub const SDK_ICE_CREAM_SANDWICH_MR1: i8 = 15;
pub const SDK_JELLY_BEAN: i8 = 16;
pub const SDK_JELLY_BEAN_MR1: i8 = 17;
pub const SDK_JELLY_BEAN_MR2: i8 = 18;
pub const SDK_KITKAT: i8 = 19;
pub const SDK_LOLLIPOP: i8 = 21;
pub const SDK_LOLLIPOP_MR1: i8 = 22;
pub const SDK_MNC: i8 = 23;
pub const SDK_NOUGAT: i8 = 24;
pub const SDK_NOUGAT_MR1: i8 = 25;
pub const SDK_OREO: i8 = 26;
pub const SDK_OREO_MR1: i8 = 27;
pub const SDK_P: i8 = 28;

pub const ORIENTATION_ANY: i8 = 0;
pub const ORIENTATION_PORT: i8 = 1;
pub const ORIENTATION_LAND: i8 = 2;
pub const ORIENTATION_SQUARE: i8 = 3;

pub const TOUCHSCREEN_ANY: i8 = 0;
pub const TOUCHSCREEN_NOTOUCH: i8 = 1;
pub const TOUCHSCREEN_STYLUS: i8 = 2;
pub const TOUCHSCREEN_FINGER: i8 = 3;

pub const DENSITY_DEFAULT: i32 = 0;
pub const DENSITY_LOW: i32 = 120;
pub const DENSITY_MEDIUM: i32 = 160;
pub const DENSITY_400: i32 = 190;
pub const DENSITY_TV: i32 = 213;
pub const DENSITY_HIGH: i32 = 240;
pub const DENSITY_XHIGH: i32 = 320;
pub const DENSITY_XXHIGH: i32 = 480;
pub const DENSITY_XXXHIGH: i32 = 640;
pub const DENSITY_ANY: i32 = 0xFFFE;
pub const DENSITY_NONE: i32 = 0xFFFF;

pub const MNC_ZERO: i32 = -1;

pub const MASK_LAYOUTDIR: i16 = 0xc0;
pub const SCREENLAYOUT_LAYOUTDIR_ANY: i16 = 0x00;
pub const SCREENLAYOUT_LAYOUTDIR_LTR: i16 = 0x40;
pub const SCREENLAYOUT_LAYOUTDIR_RTL: i16 = 0x80;
pub const SCREENLAYOUT_LAYOUTDIR_SHIFT: i16 = 0x06;

pub const MASK_SCREENROUND: i16 = 0x03;
pub const SCREENLAYOUT_ROUND_ANY: i16 = 0;
pub const SCREENLAYOUT_ROUND_NO: i16 = 0x1;
pub const SCREENLAYOUT_ROUND_YES: i16 = 0x2;

pub const KEYBOARD_ANY: i8 = 0;
pub const KEYBOARD_NOKEYS: i8 = 1;
pub const KEYBOARD_QWERTY: i8 = 2;
pub const KEYBOARD_12KEY: i8 = 3;

pub const NAVIGATION_ANY: i8 = 0;
pub const NAVIGATION_NONAV: i8 = 1;
pub const NAVIGATION_DPAD: i8 = 2;
pub const NAVIGATION_TRACKBALL: i8 = 3;
pub const NAVIGATION_WHEEL: i8 = 4;

pub const MASK_KEYSHIDDEN: i8 = 0x3;
pub const KEYSHIDDEN_ANY: i8 = 0x0;
pub const KEYSHIDDEN_NO: i8 = 0x1;
pub const KEYSHIDDEN_YES: i8 = 0x2;
pub const KEYSHIDDEN_SOFT: i8 = 0x3;

pub const MASK_NAVHIDDEN: i8 = 0xc;
pub const NAVHIDDEN_ANY: i8 = 0x0;
pub const NAVHIDDEN_NO: i8 = 0x4;
pub const NAVHIDDEN_YES: i8 = 0x8;

pub const MASK_SCREENSIZE: i8 = 0x0f;
pub const SCREENSIZE_ANY: i8 = 0x00;
pub const SCREENSIZE_SMALL: i8 = 0x01;
pub const SCREENSIZE_NORMAL: i8 = 0x02;
pub const SCREENSIZE_LARGE: i8 = 0x03;
pub const SCREENSIZE_XLARGE: i8 = 0x04;

pub const MASK_SCREENLONG: i8 = 0x30;
pub const SCREENLONG_ANY: i8 = 0x00;
pub const SCREENLONG_NO: i8 = 0x10;
pub const SCREENLONG_YES: i8 = 0x20;

pub const MASK_UI_MODE_TYPE: i8 = 0x0f;
pub const UI_MODE_TYPE_ANY: i8 = 0x00;
pub const UI_MODE_TYPE_NORMAL: i8 = 0x01;
pub const UI_MODE_TYPE_DESK: i8 = 0x02;
pub const UI_MODE_TYPE_CAR: i8 = 0x03;
pub const UI_MODE_TYPE_TELEVISION: i8 = 0x04;
pub const UI_MODE_TYPE_APPLIANCE: i8 = 0x05;
pub const UI_MODE_TYPE_WATCH: i8 = 0x06;
pub const UI_MODE_TYPE_VR_HEADSET: i8 = 0x07;

// start - miui
pub const UI_MODE_TYPE_GODZILLAUI: i8 = 0x0b;
pub const UI_MODE_TYPE_SMALLUI: i8 = 0x0c;
pub const UI_MODE_TYPE_MEDIUMUI: i8 = 0x0d;
pub const UI_MODE_TYPE_LARGEUI: i8 = 0x0e;
pub const UI_MODE_TYPE_HUGEUI: i8 = 0x0f;
// end - miui

pub const MASK_UI_MODE_NIGHT: i8 = 0x30;
pub const UI_MODE_NIGHT_ANY: i8 = 0x00;
pub const UI_MODE_NIGHT_NO: i8 = 0x10;
pub const UI_MODE_NIGHT_YES: i8 = 0x20;

pub const COLOR_HDR_MASK: i8 = 0xC;
pub const COLOR_HDR_NO: i8 = 0x4;
pub const COLOR_HDR_SHIFT: i8 = 0x2;
pub const COLOR_HDR_UNDEFINED: i8 = 0x0;
pub const COLOR_HDR_YES: i8 = 0x8;

pub const COLOR_UNDEFINED: i8 = 0x0;

pub const COLOR_WIDE_UNDEFINED: i8 = 0x0;
pub const COLOR_WIDE_NO: i8 = 0x1;
pub const COLOR_WIDE_YES: i8 = 0x2;
pub const COLOR_WIDE_MASK: i8 = 0x3;

pub const GRAMMATICAL_GENDER_ANY: i8 = 0;
pub const GRAMMATICAL_GENDER_NEUTER: i8 = 1;
pub const GRAMMATICAL_GENDER_FEMININE: i8 = 2;
pub const GRAMMATICAL_GENDER_MASCULINE: i8 = 3;
