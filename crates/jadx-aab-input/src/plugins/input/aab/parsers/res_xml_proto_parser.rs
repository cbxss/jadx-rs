// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/parsers/ResXmlProtoParser.java

use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::i_code_writer::ICodeWriter;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::android::android_resources_map;
use jadx_core::core::utils::string_utils;
use jadx_core::core::xmlgen::parser_constants::ANDROID_NS_URL;
use jadx_core::core::xmlgen::xml_char;
use jadx_core::core::xmlgen::xml_deobf;
use jadx_core::core::xmlgen::xml_gen_utils;
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::InputStream;
use jadx_java::java::util::{HashMap, HashSet, Random};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::ext::aapt2_proto::resources::{XmlAttribute, XmlElement, XmlNamespace, XmlNode};
use crate::plugins::input::aab::parsers::common_proto_parser::CommonProtoParser;

/// Java `public class ResXmlProtoParser extends CommonProtoParser`.
/// TYPES.tsv: scope `value`, equality `identity`.
///
/// `rootNode`: OWNERSHIP.tsv `ResXmlProtoParser.rootNode` = `/*&RootNode param*/`, so it is not
/// stored; the constructor and `parse_input_stream` take `root` as a parameter.
pub struct ResXmlProtoParser {
	/// Java superclass `CommonProtoParser` (stateless; provides the inherited `parse(Item)`).
	base: CommonProtoParser,

	ns_map: Option<HashMap<JStr, JStr>>,
	tag_attr_deobf_names: HashMap<JStr, JStr>,

	writer: Option<Shared<dyn ICodeWriter>>,

	current_tag: Option<JStr>,
	app_package_name: Option<JStr>,
	is_pretty_print: bool,
}

impl ResXmlProtoParser {
	/// Java `public ResXmlProtoParser(RootNode rootNode)`.
	pub fn new(root: &RootNode) -> ResXmlProtoParser {
		let is_pretty_print = !root.get_args().is_skip_xml_pretty_print();
		ResXmlProtoParser {
			base: CommonProtoParser::new(),
			ns_map: None,
			tag_attr_deobf_names: HashMap::new(),
			writer: None,
			current_tag: None,
			app_package_name: None,
			is_pretty_print,
		}
	}

	/// Java field access `writer.<method>`; null → NullPointerException.
	fn writer(&self) -> Shared<dyn ICodeWriter> {
		self.writer.clone().expect("NullPointerException: ResXmlProtoParser.writer")
	}

	fn ns_map(&self) -> &HashMap<JStr, JStr> {
		self.ns_map.as_ref().expect("NullPointerException: ResXmlProtoParser.nsMap")
	}

	fn ns_map_mut(&mut self) -> &mut HashMap<JStr, JStr> {
		self.ns_map.as_mut().expect("NullPointerException: ResXmlProtoParser.nsMap")
	}

	/// Java `public synchronized ICodeInfo parse(InputStream inputStream) throws IOException`.
	pub fn parse_input_stream(
		&mut self,
		root: &RootNode,
		input_stream: &mut dyn InputStream,
	) -> JResult<Shared<dyn ICodeInfo>> {
		// JAVA: synchronized(this) — `&mut self` gives exclusive access.
		self.ns_map = Some(HashMap::new());
		self.writer = Some(root.make_code_writer());
		self.writer().get().add_string(&JStr::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>"));
		let node = self.decode_proto(input_stream)?;
		self.decode_xml_node(root, &node)?;
		self.ns_map = None;
		Ok(self.writer().get().finish())
	}

	/// Java `private void decode(XmlNode n) throws IOException`.
	fn decode_xml_node(&mut self, root: &RootNode, n: &XmlNode) -> JResult<()> {
		if n.has_source() {
			self.writer().get().attach_source_line_int(n.get_source().get_line_number());
		}
		self.writer().get().add_string(&string_utils::escape_xml(&n.get_text().trim()));
		if n.has_element() {
			self.decode_xml_element(root, &n.get_element())?;
		}
		Ok(())
	}

	/// Java `private void decode(XmlElement e) throws IOException`.
	fn decode_xml_element(&mut self, root: &RootNode, e: &XmlElement) -> JResult<()> {
		let mut tag = self.deobf_class_name(root, &e.get_name());
		tag = self.get_valid_tag_attribute_name(&tag);
		self.current_tag = Some(tag.clone());
		self.writer().get().start_line_char('<' as u16).add_string(&tag);

		self.decode_namespaces(e);
		self.decode_attributes(root, e);

		if e.get_child_count() > 0 {
			self.writer().get().add_char('>' as u16);
			self.writer().get().inc_indent();
			let mut i = 0;
			while i < e.get_child_count() {
				let old_ns_map: HashMap<JStr, JStr> = self.ns_map().clone();
				self.decode_xml_node(root, &e.get_child(i))?;
				self.ns_map = Some(old_ns_map);
				i += 1;
			}
			self.writer().get().dec_indent();
			self.writer().get().start_line_string(&JStr::from("</")).add_string(&tag).add_char('>' as u16);
		} else {
			self.writer().get().add_string(&JStr::from(" />"));
		}
		Ok(())
	}

	/// Java `private void decodeNamespaces(XmlElement e)`.
	fn decode_namespaces(&mut self, e: &XmlElement) {
		let ns_count = e.get_namespace_declaration_count();
		let new_line = ns_count != 1 && self.is_pretty_print;
		if ns_count > 0 {
			self.writer().get().add_char(' ' as u16);
		}
		let mut i = 0;
		while i < ns_count {
			self.decode_namespace(&e.get_namespace_declaration(i), new_line, i == ns_count - 1);
			i += 1;
		}
	}

	/// Java `private void decodeNamespace(XmlNamespace n, boolean newLine, boolean isLastElement)`.
	fn decode_namespace(&mut self, n: &XmlNamespace, new_line: bool, is_last_element: bool) {
		let prefix = n.get_prefix();
		let uri = n.get_uri();
		self.ns_map_mut().insert(uri.clone(), prefix.clone());
		self.writer()
			.get()
			.add_string(&JStr::from("xmlns:"))
			.add_string(&prefix)
			.add_string(&JStr::from("=\""))
			.add_string(&uri)
			.add_char('"' as u16);
		if is_last_element {
			return;
		}
		if new_line {
			self.writer().get().start_line().add_indent();
		} else {
			self.writer().get().add_char(' ' as u16);
		}
	}

	/// Java `private void decodeAttributes(XmlElement e)`.
	fn decode_attributes(&mut self, root: &RootNode, e: &XmlElement) {
		let attrs_count = e.get_attribute_count();
		let new_line = attrs_count != 1 && self.is_pretty_print;
		if attrs_count > 0 {
			self.writer().get().add_char(' ' as u16);
			if self.is_pretty_print {
				self.writer().get().start_line().add_indent();
			}
		}
		let mut attr_cache: HashSet<JStr> = HashSet::new();
		let mut i = 0;
		while i < attrs_count {
			self.decode_attribute(root, &e.get_attribute(i), &mut attr_cache, new_line, i == attrs_count - 1);
			i += 1;
		}
	}

	/// Java `private void decodeAttribute(XmlAttribute a, Set<String> attrCache, boolean newLine, boolean isLastElement)`.
	fn decode_attribute(
		&mut self,
		root: &RootNode,
		a: &XmlAttribute,
		attr_cache: &mut HashSet<JStr>,
		new_line: bool,
		is_last_element: bool,
	) {
		let name = self.get_attribute_full_name(a);
		if xml_deobf::is_duplicated_attr(&name, attr_cache) {
			return;
		}
		// JAVA: getAttributeValue returns null for a NULL_VALUE primitive; deobfClassName(null)
		// then NPEs inside XmlDeobf.deobfClassName (`potentialClassName.indexOf`).
		let raw_value = self
			.get_attribute_value(a)
			.expect("NullPointerException: XmlDeobf.deobfClassName potentialClassName");
		let value = self.deobf_class_name(root, &raw_value);
		self.writer()
			.get()
			.add_string(&name)
			.add_string(&JStr::from("=\""))
			.add_string(&string_utils::escape_xml(&value))
			.add_char('"' as u16);
		self.memorize_package_name(&name, &value);
		if is_last_element {
			return;
		}
		if new_line {
			self.writer().get().start_line().add_indent();
		} else {
			self.writer().get().add_char(' ' as u16);
		}
	}

	/// Java `private String getAttributeFullName(XmlAttribute a)`.
	fn get_attribute_full_name(&self, a: &XmlAttribute) -> JStr {
		let namespace_uri = a.get_namespace_uri();
		let mut namespace: Option<JStr> = None;
		if !namespace_uri.is_empty() {
			namespace = self.ns_map().get(&namespace_uri).cloned();
		}

		let mut attr_name = a.get_name();
		if attr_name.is_empty() {
			// some optimization tools clear the name because the Android platform doesn't need it
			let res_id = a.get_resource_id();
			let str = android_resources_map::get_res_name(res_id);
			if let Some(str) = str {
				namespace = self.ns_map().get(&JStr::from(ANDROID_NS_URL)).cloned();
				// cut type before /
				let type_end = str.index_of_char('/' as u16);
				if type_end != -1 {
					attr_name = str.substring_from(type_end + 1);
				} else {
					attr_name = str;
				}
			} else {
				attr_name = JStr::from("_unknown_");
			}
		}

		match namespace {
			Some(namespace) => {
				let mut sb = JStrBuilder::new();
				sb.append(&namespace).append_str(":").append(&attr_name);
				sb.build()
			}
			None => attr_name,
		}
	}

	/// Java `private String getAttributeValue(XmlAttribute a)`; `None` = Java null (from the
	/// inherited `parse(Item)` on a `NULL_VALUE` primitive).
	fn get_attribute_value(&self, a: &XmlAttribute) -> Option<JStr> {
		if !a.get_value().is_empty() {
			return Some(a.get_value());
		}
		self.base.parse_item(&a.get_compiled_item())
	}

	/// Java `private void memorizePackageName(String attrName, String attrValue)`.
	fn memorize_package_name(&mut self, attr_name: &JStr, attr_value: &JStr) {
		let is_manifest = matches!(&self.current_tag, Some(t) if *t == "manifest");
		if is_manifest && *attr_name == "package" {
			self.app_package_name = Some(attr_value.clone());
		}
	}

	/// Java `private String deobfClassName(String className)`.
	fn deobf_class_name(&self, root: &RootNode, class_name: &JStr) -> JStr {
		let new_name = xml_deobf::deobf_class_name(root, class_name, self.app_package_name.as_ref());
		if let Some(new_name) = new_name {
			return new_name;
		}
		class_name.clone()
	}

	/// Java `private String getValidTagAttributeName(String originalName)`.
	fn get_valid_tag_attribute_name(&mut self, original_name: &JStr) -> JStr {
		if xml_char::is_valid_name(original_name) {
			return original_name.clone();
		}
		if self.tag_attr_deobf_names.contains_key(original_name) {
			return self.tag_attr_deobf_names.get(original_name).cloned().expect("containsKey checked");
		}
		let mut generated: JStr;
		loop {
			generated = generate_tag_attr_name();
			// Java `while (tagAttrDeobfNames.containsValue(generated))`.
			if !self.tag_attr_deobf_names.values().any(|v| *v == generated) {
				break;
			}
		}
		self.tag_attr_deobf_names.insert(original_name.clone(), generated.clone());
		generated
	}

	/// Java `private XmlNode decodeProto(InputStream inputStream) throws IOException`.
	fn decode_proto(&self, input_stream: &mut dyn InputStream) -> JResult<XmlNode> {
		let data: Vec<i8> = xml_gen_utils::read_data(input_stream)?;
		// Java `XmlNode.parseFrom(byte[])`: same bit patterns as unsigned bytes.
		let bytes: Vec<u8> = data.iter().map(|b| *b as u8).collect();
		XmlNode::parse_from_bytes(&bytes)
	}
}

/// Java `private static String generateTagAttrName()`.
///
/// Java: `Random r = new Random();` then 6 times `sb.append((char) (r.nextInt(26) + 'a'))`.
fn generate_tag_attr_name() -> JStr {
	let length: i32 = 6;
	// JAVA-NONDET: `new Random()` seeds from `seedUniquifier() ^ System.nanoTime()`, so names
	// differ per run as in Java.
	let mut r = Random::new_unseeded();
	let mut sb = JStrBuilder::new();
	for _i in 1..=length {
		sb.append_char((r.next_int_bound(26) + 'a' as i32) as u16);
	}
	sb.build()
}
