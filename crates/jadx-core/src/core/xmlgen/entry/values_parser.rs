// Ported from jadx-core/src/main/java/jadx/core/xmlgen/entry/ValuesParser.java

use crate::core::utils::android::android_resources_map;
use crate::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use crate::core::xmlgen::entry::raw_value::RawValue;
use crate::core::xmlgen::entry::resource_entry::ResourceEntry;
use crate::core::xmlgen::parser_constants::{
	is_res_internal_id, ATTR_TYPE_ANY, TYPE_ATTRIBUTE, TYPE_DIMENSION, TYPE_DYNAMIC_ATTRIBUTE,
	TYPE_DYNAMIC_REFERENCE, TYPE_FLOAT, TYPE_FRACTION, TYPE_INT_BOOLEAN, TYPE_INT_COLOR_ARGB4,
	TYPE_INT_COLOR_ARGB8, TYPE_INT_COLOR_RGB4, TYPE_INT_COLOR_RGB8, TYPE_INT_DEC, TYPE_INT_HEX,
	TYPE_NULL, TYPE_REFERENCE, TYPE_STRING,
};
use crate::core::xmlgen::xml_gen_utils;
use crate::java::fmt::int_to_hex_string;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::util::HashMap;
use crate::java::JList;
use std::sync::Arc;

/// Java `ValuesParser extends ParserConstants`: the inherited constants are the module-level
/// constants of `parser_constants.rs`. TYPES.tsv: scope `value`, equality `identity`.
pub struct ValuesParser {
	/// OWNERSHIP.tsv: `ValuesParser.strings`, `BinaryXMLStrings`, final. Nullable: Java
	/// `ResTableBinaryParser.decodeFiles` can pass a null `strings`; NPE deferred to the dereference.
	strings: Option<BinaryXMLStrings>,
	/// OWNERSHIP.tsv: `ValuesParser.resMap`, `java_util::HashMap<i32, JStr>`, final.
	/// Java stores the caller's map reference (`BinaryXMLParser` passes its shared `resNames`);
	/// `Arc` keeps that sharing. Read-only here.
	res_map: Arc<HashMap<i32, JStr>>,
}

/// Java `List<String>.toString()` (`AbstractCollection.toString`): `[a, b]`, null elements as `null`.
fn str_list_to_jstring(list: &JList<Option<JStr>>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char('[' as u16);
	let mut first = true;
	for e in list.iter() {
		if !first {
			sb.append_str(", ");
		}
		first = false;
		match e {
			Some(s) => sb.append(s),
			None => sb.append_str("null"),
		};
	}
	sb.append_char(']' as u16);
	sb.build()
}

/// Java string concatenation of a nullable `String` (`null` renders as `"null"`).
fn append_nullable(sb: &mut JStrBuilder, s: &Option<JStr>) {
	match s {
		Some(s) => sb.append(s),
		None => sb.append_str("null"),
	};
}

impl ValuesParser {
	/// Java `public ValuesParser(BinaryXMLStrings strings, Map<Integer, String> resMap)`.
	pub fn new(strings: Option<BinaryXMLStrings>, res_map: Arc<HashMap<i32, JStr>>) -> ValuesParser {
		ValuesParser { strings, res_map }
	}

	/// Java `@Nullable getSimpleValueString(ResourceEntry ri)`.
	pub fn get_simple_value_string(&mut self, ri: &ResourceEntry) -> Option<JStr> {
		let proto_value = ri.get_proto_value();
		if let Some(proto_value) = proto_value {
			return proto_value.get_value().cloned();
		}
		let simple_value = ri.get_simple_value();
		let Some(simple_value) = simple_value else {
			return None;
		};
		self.decode_value_raw_value(simple_value)
	}

	/// Java `@Nullable getValueString(ResourceEntry ri)`.
	pub fn get_value_string(&mut self, ri: &ResourceEntry) -> Option<JStr> {
		let proto_value = ri.get_proto_value();
		if let Some(proto_value) = proto_value {
			if let Some(v) = proto_value.get_value() {
				return Some(v.clone());
			}
			let values = proto_value
				.get_named_values()
				.expect("NPE: ProtoValue.getNamedValues() is null");
			let mut str_list: JList<Option<JStr>> = JList::with_capacity(values.len());
			for value in values {
				match value.get_name() {
					None => str_list.add(value.get_value().cloned()),
					Some(name) => {
						let mut sb = JStrBuilder::new();
						sb.append(name);
						sb.append_char('=' as u16);
						append_nullable(&mut sb, &value.get_value().cloned());
						str_list.add(Some(sb.build()));
					}
				}
			}
			return Some(str_list_to_jstring(&str_list));
		}
		let simple_value = ri.get_simple_value();
		if let Some(simple_value) = simple_value {
			return self.decode_value_raw_value(simple_value);
		}
		let named_values = ri
			.get_named_values()
			.expect("NPE: ResourceEntry.getNamedValues() is null");
		let mut str_list: JList<Option<JStr>> = JList::with_capacity(named_values.len());
		for value in named_values {
			let name_str = self.decode_name_ref(value.get_name_ref());
			let value_str = self.decode_value_raw_value(value.get_raw_value());
			match name_str {
				None => str_list.add(value_str),
				Some(name_str) => {
					let mut sb = JStrBuilder::new();
					sb.append(&name_str);
					sb.append_char('=' as u16);
					append_nullable(&mut sb, &value_str);
					str_list.add(Some(sb.build()));
				}
			}
		}
		Some(str_list_to_jstring(&str_list))
	}

	/// Java `@Nullable decodeValue(RawValue value)`.
	pub fn decode_value_raw_value(&mut self, value: &RawValue) -> Option<JStr> {
		let data_type = value.get_data_type();
		let data = value.get_data();
		self.decode_value_int_int(data_type, data)
	}

	/// Java `@Nullable decodeValue(int dataType, int data)`.
	pub fn decode_value_int_int(&mut self, data_type: i32, data: i32) -> Option<JStr> {
		match data_type {
			TYPE_NULL => None,
			TYPE_STRING => Some(self.strings.as_mut().expect("NPE: ValuesParser.strings").get(data)),
			TYPE_INT_DEC => Some(JStr::from(data.to_string())),
			TYPE_INT_HEX => Some(JStr::from(format!("0x{}", int_to_hex_string(data)))),
			TYPE_INT_BOOLEAN => Some(JStr::from(if data == 0 { "false" } else { "true" })),
			TYPE_FLOAT => Some(xml_gen_utils::float_to_string(f32::from_bits(data as u32))),
			// Java `String.format("#%08x", data)`: `%x` on an int prints its two's-complement bits.
			TYPE_INT_COLOR_ARGB8 => Some(JStr::from(format!("#{:08x}", data as u32))),
			TYPE_INT_COLOR_RGB8 => Some(JStr::from(format!("#{:06x}", (data & 0xFFFFFF) as u32))),
			TYPE_INT_COLOR_ARGB4 => Some(JStr::from(format!("#{:04x}", (data & 0xFFFF) as u32))),
			TYPE_INT_COLOR_RGB4 => Some(JStr::from(format!("#{:03x}", (data & 0xFFF) as u32))),

			TYPE_DYNAMIC_REFERENCE | TYPE_REFERENCE => {
				let ri = self.res_map.get(&data).cloned();
				match ri {
					None => {
						let android_ri = android_resources_map::get_res_name(data);
						if let Some(android_ri) = android_ri {
							let mut sb = JStrBuilder::new();
							sb.append_str("@android:");
							sb.append(&android_ri);
							return Some(sb.build());
						}
						if data == 0 {
							return Some(JStr::from("0"));
						}
						Some(JStr::from(format!("?unknown_ref: {}", int_to_hex_string(data))))
					}
					Some(ri) => {
						let mut sb = JStrBuilder::new();
						sb.append_char('@' as u16);
						sb.append(&ri);
						Some(sb.build())
					}
				}
			}

			TYPE_ATTRIBUTE => {
				let ri = self.res_map.get(&data).cloned();
				match ri {
					None => {
						let android_ri = android_resources_map::get_res_name(data);
						if let Some(android_ri) = android_ri {
							let mut sb = JStrBuilder::new();
							sb.append_str("?android:");
							sb.append(&android_ri);
							return Some(sb.build());
						}
						Some(JStr::from(format!("?unknown_attr_ref: {}", int_to_hex_string(data))))
					}
					Some(ri) => {
						let mut sb = JStrBuilder::new();
						sb.append_char('?' as u16);
						sb.append(&ri);
						Some(sb.build())
					}
				}
			}

			TYPE_DIMENSION => Some(xml_gen_utils::decode_complex(data, false)),
			TYPE_FRACTION => Some(xml_gen_utils::decode_complex(data, true)),
			TYPE_DYNAMIC_ATTRIBUTE => {
				tracing::warn!("Data type TYPE_DYNAMIC_ATTRIBUTE not yet supported: {}", data);
				Some(JStr::from(format!("  TYPE_DYNAMIC_ATTRIBUTE: {}", data)))
			}

			_ => {
				tracing::warn!("Unknown data type: 0x{} {}", int_to_hex_string(data_type), data);
				Some(JStr::from(format!("  ?0x{} {}", int_to_hex_string(data_type), data)))
			}
		}
	}

	/// Java `decodeNameRef(int nameRef)`; returns null when the internal id's low bits are 0.
	pub fn decode_name_ref(&self, name_ref: i32) -> Option<JStr> {
		let mut r#ref = name_ref;
		if is_res_internal_id(name_ref) {
			r#ref = name_ref & ATTR_TYPE_ANY;
			if r#ref == 0 {
				return None;
			}
		}
		let ri = self.res_map.get(&r#ref);
		if let Some(ri) = ri {
			return Some(ri.replace(&JStr::from("/"), &JStr::from(".")));
		} else {
			let android_ri = android_resources_map::get_res_name(r#ref);
			if let Some(android_ri) = android_ri {
				let mut sb = JStrBuilder::new();
				sb.append_str("android:");
				sb.append(&android_ri.replace(&JStr::from("/"), &JStr::from(".")));
				return Some(sb.build());
			}
		}
		Some(JStr::from(format!("?0x{}", int_to_hex_string(name_ref))))
	}
}
