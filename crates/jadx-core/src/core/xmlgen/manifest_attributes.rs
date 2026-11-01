// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ManifestAttributes.java

// NOTE (guide gap): `org.w3c.dom.{Document, Node, NodeList, NamedNodeMap}` have no TYPES.tsv row
// and no `crate::java` type (same gap as `IJadxSecurity.parse_xml` and `AndroidManifestParser`).
// The code below calls the W3C DOM API 1:1 in snake_case through the assumed
// `crate::java::xml::dom` module (as `android_manifest_parser.rs` does):
// `Document::get_child_nodes(&self) -> NodeList`, `NodeList::get_length(&self) -> i32`,
// `NodeList::item(&self, i32) -> Option<Node>`, `Node::ELEMENT_NODE: i16`,
// `Node::get_node_type(&self) -> i16`, `Node::has_child_nodes(&self) -> bool`,
// `Node::get_child_nodes(&self) -> NodeList`, `Node::has_attributes(&self) -> bool`,
// `Node::get_attributes(&self) -> Option<NamedNodeMap>`, `Node::get_node_name(&self) -> JStr`,
// `Node::get_node_value(&self) -> Option<JStr>`, `NamedNodeMap::get_length(&self) -> i32`,
// `NamedNodeMap::item(&self, i32) -> Option<Node>`,
// `NamedNodeMap::get_named_item(&self, &JStr) -> Option<Node>`.
// NOTE (guide gap): no classpath-resource lookup (`Class.getResourceAsStream`) and no
// `Long.parseLong` exist in `crate::java`; both sites are `todo!`.

use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::core::utils::exceptions::jadx_runtime_exception::{new_string_throwable, JADX_RUNTIME_EXCEPTION};
use crate::core::xmlgen::entry::values_parser::ValuesParser;
use crate::core::xmlgen::i_res_table_parser::IResTableParser;
use crate::core::xmlgen::parser_constants::{ATTR_TYPE_ENUM, ATTR_TYPE_FLAGS};
use crate::ir::Shared;
use crate::java::exceptions::{java_try, throw, EXCEPTION, NUMBER_FORMAT_EXCEPTION};
use crate::java::io::InputStream;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::util::{HashMap, JavaEnum, LinkedHashMap};
use crate::java::xml::dom::{Document, NodeList, Node};
use crate::jthrow;

const ATTR_XML: &str = "/android/attrs.xml";
const MANIFEST_ATTR_XML: &str = "/android/attrs_manifest.xml";

/// Java `private enum MAttrType { ENUM, FLAG }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MAttrType {
	ENUM,
	FLAG,
}

impl JavaEnum for MAttrType {
	const VALUES: &'static [Self] = &[MAttrType::ENUM, MAttrType::FLAG];

	fn ordinal(self) -> usize {
		match self {
			MAttrType::ENUM => 0,
			MAttrType::FLAG => 1,
		}
	}
}

impl MAttrType {
	fn name(self) -> &'static str {
		match self {
			MAttrType::ENUM => "ENUM",
			MAttrType::FLAG => "FLAG",
		}
	}
}

/// Java `private static class MAttr`.
struct MAttr {
	type_: MAttrType,
	values: LinkedHashMap<i64, JStr>,
}

impl MAttr {
	fn new(type_: MAttrType) -> MAttr {
		MAttr { type_, values: LinkedHashMap::new() }
	}

	fn get_type(&self) -> MAttrType {
		self.type_
	}

	fn get_values(&self) -> &LinkedHashMap<i64, JStr> {
		&self.values
	}

	fn add_value(&mut self, key: i64, value: JStr) {
		self.values.insert(key, value);
	}

	/// Java `toString()`: `"[" + type + ", " + values + ']'` (`AbstractMap.toString` form).
	#[allow(dead_code)]
	fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("[");
		sb.append_str(self.type_.name());
		sb.append_str(", ");
		sb.append_str("{");
		let mut first = true;
		for (k, v) in self.values.iter() {
			if !first {
				sb.append_str(", ");
			}
			first = false;
			sb.append_str(&k.to_string());
			sb.append_str("=");
			sb.append(v);
		}
		sb.append_str("}");
		sb.append_char(']' as u16);
		sb.build()
	}
}

/// Java `public class ManifestAttributes`: load and store Android Manifest attributes
/// specification (TYPES.tsv: value, identity).
pub struct ManifestAttributes {
	security: Shared<dyn IJadxSecurity>,
	/// Map containing default Android resource attribute definitions.
	/// Keys are Android attribute names (e.g., "android:layout_width").
	attr_map: HashMap<JStr, MAttr>,
	app_attr_map: HashMap<JStr, MAttr>,
}

impl ManifestAttributes {
	/// Java `public ManifestAttributes(IJadxSecurity security)`.
	pub fn new(security: Shared<dyn IJadxSecurity>) -> ManifestAttributes {
		let mut this = ManifestAttributes { security, attr_map: HashMap::new(), app_attr_map: HashMap::new() };
		this.parse_all();
		this
	}

	fn parse_all(&mut self) {
		let doc = self.load_xml(ATTR_XML);
		self.parse(&doc);
		let doc = self.load_xml(MANIFEST_ATTR_XML);
		self.parse(&doc);
		tracing::debug!("Loaded android attributes count: {}", self.attr_map.len());
	}

	fn load_xml(&self, xml: &str) -> Document {
		let doc: Document;
		match java_try(|| {
			// JAVA: try (InputStream xmlStream = ManifestAttributes.class.getResourceAsStream(xml)) {
			let xml_stream: Option<Box<dyn InputStream>> = todo!(
				"ManifestAttributes.java:89: ManifestAttributes.class.getResourceAsStream(xml) needs a classpath resource lookup API (jadx-core/src/main/resources/android/attrs*.xml)"
			);
			let mut xml_stream = match xml_stream {
				None => jthrow!(JADX_RUNTIME_EXCEPTION, "{} not found in classpath", xml),
				Some(s) => s,
			};
			Ok(self.security.get().parse_xml(&mut *xml_stream))
		}) {
			Ok(d) => doc = d,
			Err(e) if e.is_instance_of(&EXCEPTION) => throw(new_string_throwable(
				Some(JStr::from(format!("Xml load error, file: {}", xml))),
				Some(e),
			)),
			Err(e) => throw(e),
		}
		doc
	}

	fn parse(&mut self, doc: &Document) {
		let node_list = doc.get_child_nodes();
		let mut count = 0;
		while count < node_list.get_length() {
			let node = node_list.item(count).expect("NPE: NodeList.item");
			if node.get_node_type() == Node::ELEMENT_NODE && node.has_child_nodes() {
				self.parse_attr_list(&node.get_child_nodes());
			}
			count += 1;
		}
	}

	fn parse_attr_list(&mut self, node_list: &NodeList) {
		let mut count = 0;
		while count < node_list.get_length() {
			let temp_node = node_list.item(count).expect("NPE: NodeList.item");
			if temp_node.get_node_type() == Node::ELEMENT_NODE
				&& temp_node.has_attributes()
				&& temp_node.has_child_nodes()
			{
				let mut name: Option<JStr> = None;
				let node_map = temp_node.get_attributes().expect("NPE: Node.getAttributes");
				let mut i = 0;
				while i < node_map.get_length() {
					let node = node_map.item(i).expect("NPE: NamedNodeMap.item");
					if node.get_node_name() == "name" {
						name = node.get_node_value();
						break;
					}
					i += 1;
				}
				match name {
					Some(name) if temp_node.get_node_name() == "attr" => {
						self.parse_values(name, &temp_node.get_child_nodes());
					}
					_ => {
						self.parse_attr_list(&temp_node.get_child_nodes());
					}
				}
			}
			count += 1;
		}
	}

	fn parse_values(&mut self, name: JStr, node_list: &NodeList) {
		// Java holds `MAttr attr` and mutates it after `attrMap.put`; here the key is kept and the
		// entry is re-fetched from the map for each mutation.
		let mut attr: Option<JStr> = None;
		let mut count = 0;
		while count < node_list.get_length() {
			let temp_node = node_list.item(count).expect("NPE: NodeList.item");
			if temp_node.get_node_type() == Node::ELEMENT_NODE && temp_node.has_attributes() {
				if attr.is_none() {
					let mut new_attr: Option<MAttr> = None;
					if temp_node.get_node_name() == "enum" {
						new_attr = Some(MAttr::new(MAttrType::ENUM));
					} else if temp_node.get_node_name() == "flag" {
						new_attr = Some(MAttr::new(MAttrType::FLAG));
					}
					let new_attr = match new_attr {
						None => return,
						Some(a) => a,
					};
					let key = JStr::from("android:").concat(&name);
					self.attr_map.insert(key.clone(), new_attr);
					attr = Some(key);
				}
				let attributes = temp_node.get_attributes().expect("NPE: Node.getAttributes");
				let name_node = attributes.get_named_item(&JStr::from("name"));
				if let Some(name_node) = name_node {
					let value_node = attributes.get_named_item(&JStr::from("value"));
					if let Some(value_node) = value_node {
						match java_try(|| {
							let key: i64;
							let mut node_value = value_node.get_node_value().expect("NPE: Node.getNodeValue");
							if node_value.starts_with(&JStr::from("0x")) {
								node_value = node_value.substring_from(2);
								key = todo!(
									"needs crate::java::<Long.parseLong(String, int)>: ManifestAttributes.java:156 Long.parseLong(nodeValue, 16) on {}",
									node_value
								);
							} else {
								key = todo!(
									"needs crate::java::<Long.parseLong(String)>: ManifestAttributes.java:158 Long.parseLong(nodeValue) on {}",
									node_value
								);
							}
							let attr_key = attr.as_ref().expect("NPE: attr");
							self.attr_map
								.get_mut(attr_key)
								.expect("NPE: attr")
								.add_value(key, name_node.get_node_value().expect("NPE: Node.getNodeValue"));
							Ok(())
						}) {
							Ok(()) => {}
							Err(e) if e.is_instance_of(&NUMBER_FORMAT_EXCEPTION) => {
								// JAVA: LOG.debug("Failed parse manifest number", e);
								tracing::debug!("Failed parse manifest number\n{}", e);
							}
							Err(e) => throw(e),
						}
					}
				}
			}
			count += 1;
		}
	}

	/// Java `public String decode(String attrName, long value)`; returns null when unknown.
	pub fn decode(&self, attr_name: &JStr, value: i64) -> Option<JStr> {
		let mut value = value;
		let mut attr = self.attr_map.get(attr_name);
		if attr.is_none() {
			let mut attr_name = attr_name.clone();
			let colon = JStr::from(":");
			if attr_name.contains(&colon) {
				// JAVA: attrName = attrName.split(":", 2)[1];
				attr_name = attr_name.substring_from(attr_name.index_of(&colon) + 1);
			}
			attr = self.app_attr_map.get(&attr_name);
			if attr.is_none() {
				return None;
			}
		}
		let attr = attr.expect("checked above");

		let attr_values_map = attr.get_values();
		if attr.get_type() == MAttrType::ENUM {
			return attr_values_map.get(&value).cloned();
		} else if attr.get_type() == MAttrType::FLAG {
			let mut flag_list: Vec<JStr> = Vec::new();
			let mut attr_keys: Vec<i64> = attr_values_map.keys().copied().collect();
			attr_keys.sort_by(|a, b| b.cmp(a)); // sort descending
			for key in attr_keys {
				let attr_value = attr_values_map.get(&key).cloned().expect("key from keySet");
				if value == key {
					flag_list.push(attr_value);
					break;
				} else if key != 0 && (value & key) == key {
					flag_list.push(attr_value);
					value ^= key;
				}
			}
			// JAVA: String.join("|", flagList)
			let mut sb = JStrBuilder::new();
			for (i, s) in flag_list.iter().enumerate() {
				if i > 0 {
					sb.append_char('|' as u16);
				}
				sb.append(s);
			}
			return Some(sb.build());
		}
		None
	}

	/// Java `public void updateAttributes(IResTableParser parser)`.
	pub fn update_attributes(&mut self, parser: &dyn IResTableParser) {
		self.app_attr_map.clear();

		let res_storage = parser.get_res_storage();
		// JAVA: new ValuesParser(parser.getStrings(), ..) shares the parser's BinaryXMLStrings object;
		// ValuesParser owns it by value (OWNERSHIP.tsv), so pass a clone. `vp` is local and never
		// calls `put`, so a snapshot of the strings/cache is observably identical here.
		let vp = ValuesParser::new(parser.get_strings().cloned(), res_storage.get_resources_names());

		for ri in res_storage.get_resources().iter() {
			let ri = ri.get();
			if ri.get_proto_value().is_some() {
				// Aapt proto decoder resolves attributes by itself.
				continue;
			}

			let named_values = ri.get_named_values();
			if ri.get_type_name() == "attr" && named_values.expect("NPE: ResourceEntry.namedValues").len() > 1 {
				let named_values = named_values.expect("NPE: ResourceEntry.namedValues");
				let first = &named_values[0];
				let attr_typ: MAttrType;
				let attr_type_val = first.get_raw_value().get_data() & 0xff0000;
				if attr_type_val == ATTR_TYPE_FLAGS {
					attr_typ = MAttrType::FLAG;
				} else if attr_type_val == ATTR_TYPE_ENUM {
					attr_typ = MAttrType::ENUM;
				} else {
					continue;
				}
				let mut attr = MAttr::new(attr_typ);
				let mut i = 1;
				while i < named_values.len() {
					let rv = &named_values[i];
					let value = vp.decode_name_ref(rv.get_name_ref()).expect("NPE: decodeNameRef returned null");
					attr.add_value(
						rv.get_raw_value().get_data() as i64,
						if value.starts_with(&JStr::from("id.")) { value.substring_from(3) } else { value },
					);
					i += 1;
				}
				self.app_attr_map.insert(ri.get_key_name().clone(), attr);
			}
		}
	}
}
