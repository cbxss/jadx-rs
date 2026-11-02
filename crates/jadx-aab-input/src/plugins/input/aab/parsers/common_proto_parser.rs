// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/parsers/CommonProtoParser.java

use jadx_core::core::xmlgen::entry::entry_config::EntryConfig;
use jadx_core::core::xmlgen::entry::proto_value::ProtoValue;
use jadx_core::core::xmlgen::xml_gen_utils;
use jadx_java::java::fmt::{float_to_string, int_to_hex_string};
use jadx_java::java::JStr;

use crate::ext::aapt2_proto::configuration::Configuration;
use crate::ext::aapt2_proto::resources::{
	Array, Attribute, CompoundValue, CompoundValueValueCase, Item, Plural, PrimitiveOneofValueCase, Style,
	Styleable,
};

// JAVA: `extends ParserConstants` — ParserConstants has no instance state (its constants are
// module-level items in jadx_core::core::xmlgen::parser_constants), so no base field is needed.

/// Java: `public class CommonProtoParser extends ParserConstants`. No instance fields; the
/// subclasses `ResTableProtoParser` / `ResXmlProtoParser` hold one and call its `parse_*` methods
/// (Java's inherited `protected` methods).
#[derive(Clone, Debug, Default)]
pub struct CommonProtoParser;

impl CommonProtoParser {
	pub fn new() -> CommonProtoParser {
		CommonProtoParser
	}

	/// Java `protected ProtoValue parse(Resources.Style s)`.
	pub fn parse_style(&self, s: &Style) -> ProtoValue {
		let mut named_values: Vec<ProtoValue> = Vec::with_capacity(s.get_entry_count().max(0) as usize);
		let parent_name = s.get_parent().get_name();
		let parent: Option<JStr> = if parent_name.is_empty() {
			None
		} else {
			Some(JStr::from("@").concat(&parent_name))
		};
		let mut i = 0;
		while i < s.get_entry_count() {
			let entry = s.get_entry(i);
			let name = entry.get_key().get_name();
			let value = self.parse_item(&entry.get_item());
			let mut pv = ProtoValue::new_string(value);
			pv.set_name(name);
			named_values.push(pv);
			i += 1;
		}
		let mut result = ProtoValue::new();
		result.set_named_values(named_values).set_parent(parent);
		result
	}

	/// Java `protected ProtoValue parse(Resources.Styleable s)`.
	pub fn parse_styleable(&self, s: &Styleable) -> ProtoValue {
		let mut named_values: Vec<ProtoValue> = Vec::with_capacity(s.get_entry_count().max(0) as usize);
		let mut i = 0;
		while i < s.get_entry_count() {
			let e = s.get_entry(i);
			named_values.push(ProtoValue::new_string(Some(JStr::from("@").concat(&e.get_attr().get_name()))));
			i += 1;
		}
		let mut result = ProtoValue::new();
		result.set_named_values(named_values);
		result
	}

	/// Java `protected ProtoValue parse(Resources.Array a)`.
	pub fn parse_array(&self, a: &Array) -> ProtoValue {
		let mut named_values: Vec<ProtoValue> = Vec::with_capacity(a.get_element_count().max(0) as usize);
		let mut i = 0;
		while i < a.get_element_count() {
			let e = a.get_element(i);
			let value = self.parse_item(&e.get_item());
			named_values.push(ProtoValue::new_string(value));
			i += 1;
		}
		let mut result = ProtoValue::new();
		result.set_named_values(named_values);
		result
	}

	/// Java `protected ProtoValue parse(Resources.Attribute a)`.
	pub fn parse_attribute(&self, a: &Attribute) -> ProtoValue {
		let format = xml_gen_utils::get_attr_type_as_string(a.get_format_flags());
		let mut named_values: Vec<ProtoValue> = Vec::with_capacity(a.get_symbol_count().max(0) as usize);
		let mut i = 0;
		while i < a.get_symbol_count() {
			let s = a.get_symbol(i);
			let type_ = s.get_type();
			let name = s.get_name().get_name();
			let value = JStr::from(s.get_value().to_string());
			let mut pv = ProtoValue::new_string(Some(value));
			pv.set_name(name).set_type(type_);
			named_values.push(pv);
			i += 1;
		}
		let mut result = ProtoValue::new_string(format);
		result.set_named_values(named_values);
		result
	}

	/// Java `protected ProtoValue parse(Resources.Plural p)`.
	pub fn parse_plural(&self, p: &Plural) -> ProtoValue {
		let mut named_values: Vec<ProtoValue> = Vec::with_capacity(p.get_entry_count().max(0) as usize);
		let mut i = 0;
		while i < p.get_entry_count() {
			let e = p.get_entry(i);
			let name = JStr::from(e.get_arity().name());
			let value = self.parse_item(&e.get_item());
			let mut pv = ProtoValue::new_string(value);
			pv.set_name(name);
			named_values.push(pv);
			i += 1;
		}
		let mut result = ProtoValue::new();
		result.set_named_values(named_values);
		result
	}

	/// Java `protected ProtoValue parse(Resources.CompoundValue c)`.
	pub fn parse_compound_value(&self, c: &CompoundValue) -> ProtoValue {
		match c.get_value_case() {
			CompoundValueValueCase::Style => self.parse_style(&c.get_style()),
			CompoundValueValueCase::Styleable => self.parse_styleable(&c.get_styleable()),
			CompoundValueValueCase::Array => self.parse_array(&c.get_array()),
			CompoundValueValueCase::Attr => self.parse_attribute(&c.get_attr()),
			CompoundValueValueCase::Plural => self.parse_plural(&c.get_plural()),
			_ => ProtoValue::new_string(Some(JStr::from("Unresolved value"))),
		}
	}

	/// Java `protected String parse(ConfigurationOuterClass.Configuration c)`.
	pub fn parse_configuration(&self, c: &Configuration) -> JStr {
		// Java `c.getLocale().toCharArray()`: UTF-16 units.
		let mut language: Box<[u16]> = c.get_locale().as_utf16().into();
		if language.len() == 0 {
			language = Box::new([0u16]);
		}
		let mcc = c.get_mcc() as i16;
		let mnc = c.get_mnc() as i16;
		let orientation = c.get_orientation_value() as i8;
		let screen_width = c.get_screen_width() as i16;
		let screen_height = c.get_screen_height() as i16;
		let screen_width_dp = c.get_screen_width_dp() as i16;
		let screen_height_dp = c.get_screen_height_dp() as i16;
		let smallest_screen_width_dp = c.get_smallest_screen_width_dp() as i16;
		let sdk_version = c.get_sdk_version() as i16;
		let keyboard = c.get_keyboard_value() as i8;
		let touchscreen = c.get_touchscreen_value() as i8;
		let density = c.get_density();
		let screen_layout = c.get_screen_layout_long_value() as i8;
		let color_mode = (c.get_hdr_value() | c.get_wide_color_gamut_value()) as i8;
		let screen_layout2 = (c.get_layout_direction_value() | c.get_screen_round_value()) as i8;
		let navigation = c.get_navigation_value() as i8;
		let input_flags = (c.get_keys_hidden_value() | c.get_nav_hidden_value()) as i8;
		let grammatical_inflection = c.get_grammatical_gender_value() as i8;
		let size = c.get_serialized_size();
		let ui_mode = (c.get_ui_mode_night_value() | c.get_ui_mode_type_value()) as i8;

		let _ = c.get_screen_layout_size(); // unknown field
		let _ = c.get_product(); // unknown field

		EntryConfig::new(
			mcc,
			mnc,
			language,
			Box::new([0u16]),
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
			Some(Box::new([0u16])),
			Some(Box::new([0u16])),
			screen_layout2,
			color_mode,
			false,
			size,
		)
		.get_qualifiers()
	}

	/// Java `protected String parse(Resources.Item i)`; null (`None`) for a `NULL_VALUE` primitive.
	pub fn parse_item(&self, i: &Item) -> Option<JStr> {
		if i.has_raw_str() {
			return Some(i.get_raw_str().get_value());
		}
		if i.has_str() {
			return Some(i.get_str().get_value());
		}
		if i.has_styled_str() {
			return Some(i.get_styled_str().get_value());
		}
		if i.has_prim() {
			let prim = i.get_prim();
			return match prim.get_oneof_value_case() {
				PrimitiveOneofValueCase::NullValue => None,
				PrimitiveOneofValueCase::IntDecimalValue => {
					Some(JStr::from(prim.get_int_decimal_value().to_string()))
				}
				PrimitiveOneofValueCase::IntHexadecimalValue => {
					Some(JStr::from(int_to_hex_string(prim.get_int_hexadecimal_value())))
				}
				PrimitiveOneofValueCase::BooleanValue => {
					Some(JStr::from(if prim.get_boolean_value() { "true" } else { "false" }))
				}
				PrimitiveOneofValueCase::FloatValue => Some(JStr::from(float_to_string(prim.get_float_value()))),
				// Java `String.format("#%0Nx", int)`: two's complement hex for negatives.
				PrimitiveOneofValueCase::ColorArgb4Value => {
					Some(JStr::from(format!("#{:04x}", prim.get_color_argb4_value() as u32)))
				}
				PrimitiveOneofValueCase::ColorArgb8Value => {
					Some(JStr::from(format!("#{:08x}", prim.get_color_argb8_value() as u32)))
				}
				PrimitiveOneofValueCase::ColorRgb4Value => {
					Some(JStr::from(format!("#{:03x}", prim.get_color_rgb4_value() as u32)))
				}
				PrimitiveOneofValueCase::ColorRgb8Value => {
					Some(JStr::from(format!("#{:06x}", prim.get_color_rgb8_value() as u32)))
				}
				PrimitiveOneofValueCase::DimensionValue => {
					Some(xml_gen_utils::decode_complex(prim.get_dimension_value(), false))
				}
				// JAVA: FRACTION_VALUE reads getDimensionValue() (kept as in Java).
				PrimitiveOneofValueCase::FractionValue => {
					Some(xml_gen_utils::decode_complex(prim.get_dimension_value(), true))
				}
				// JAVA: `case EMPTY_VALUE: default:`
				PrimitiveOneofValueCase::EmptyValue => Some(JStr::from("")),
				_ => Some(JStr::from("")),
			};
		}
		if i.has_ref() {
			let r#ref = i.get_ref();
			let mut value = r#ref.get_name();
			if value.is_empty() {
				value = JStr::from(format!("id/{}", r#ref.get_id()));
			}
			return Some(JStr::from("@").concat(&value));
		}
		if i.has_file() {
			return Some(i.get_file().get_path());
		}
		Some(JStr::from(""))
	}
}
