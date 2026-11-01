// Ported from jadx-core/src/main/java/jadx/core/xmlgen/BinaryXMLParser.java

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::resources_loader;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::android::android_resources_map;
use crate::core::utils::exceptions::jadx_runtime_exception::{new_string_throwable, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::string_utils;
use crate::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use crate::core::xmlgen::common_binary_parser::CommonBinaryParser;
use crate::core::xmlgen::entry::values_parser::ValuesParser;
use crate::core::xmlgen::manifest_attributes::ManifestAttributes;
use crate::core::xmlgen::parser_constants::{
	is_res_internal_id, ANDROID_NS_URL, ANDROID_NS_VALUE, RES_NULL_TYPE, RES_STRING_POOL_TYPE, RES_XML_CDATA_TYPE,
	RES_XML_END_ELEMENT_TYPE, RES_XML_END_NAMESPACE_TYPE, RES_XML_RESOURCE_MAP_TYPE, RES_XML_START_ELEMENT_TYPE,
	RES_XML_START_NAMESPACE_TYPE, TYPE_REFERENCE,
};
use crate::core::xmlgen::parser_stream::ParserStream;
use crate::core::xmlgen::xml_char;
use crate::core::xmlgen::xml_deobf;
use crate::ir::{ClassId, Shared};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::fmt::int_to_hex_string;
use crate::java::io::InputStream;
use crate::java::util::{HashMap, HashSet};
use crate::java::{JResult, JStr, JStrBuilder};

// JAVA: `private static final Logger LOG` — replaced by `tracing::*!` with the same text.

/// Java `public class BinaryXMLParser extends CommonBinaryParser`.
/// TYPES.tsv: scope `value`, equality `identity`.
///
/// `rootNode`: OWNERSHIP.tsv `BinaryXMLParser.rootNode` = `/*&RootNode param*/`, so it is not
/// stored; every method that reads it takes `root` as a parameter.
///
/// `manifestAttributes`: shared with `RootNode.manifestAttributes` (`Shared<ManifestAttributes>`).
pub struct BinaryXMLParser<'a> {
	/// Java superclass `CommonBinaryParser` (holds `protected ParserStream is`).
	base: CommonBinaryParser<'a>,

	manifest_attributes: Shared<ManifestAttributes>,
	attr_new_line: bool,

	/// OWNERSHIP.tsv: `Option<HashMap<i32, JStr>>`; always set by the constructor.
	res_names: Option<HashMap<i32, JStr>>,
	ns_map: Option<HashMap<JStr, JStr>>,
	ns_map_generated: Option<HashSet<JStr>>,
	defined_namespaces: Option<HashSet<JStr>>,
	tag_attr_deobf_names: HashMap<JStr, JStr>,

	writer: Option<Shared<dyn ICodeWriter>>,
	strings: Option<BinaryXMLStrings>,
	current_tag: JStr,
	first_element: bool,
	values_parser: Option<ValuesParser>,
	is_last_end: bool,
	is_one_line: bool,
	namespace_depth: i32,
	resource_ids: Option<Box<[i32]>>,
	app_package_name: Option<JStr>,

	class_name_cache: Option<HashMap<JStr, ClassId>>,
}

impl<'a> BinaryXMLParser<'a> {
	/// Rust-only: rebinds the stream lifetime so a long-lived owner (Java `ResourcesLoader`
	/// caches the parser across `parse` calls) can store it as `BinaryXMLParser<'static>`.
	/// `parse` always resets `is` to `None` on return, so no borrowed stream is carried over;
	/// every other field is moved unchanged (same Java object state).
	pub fn detach(self) -> BinaryXMLParser<'static> {
		BinaryXMLParser {
			base: CommonBinaryParser::new(),
			manifest_attributes: self.manifest_attributes,
			attr_new_line: self.attr_new_line,
			res_names: self.res_names,
			ns_map: self.ns_map,
			ns_map_generated: self.ns_map_generated,
			defined_namespaces: self.defined_namespaces,
			tag_attr_deobf_names: self.tag_attr_deobf_names,
			writer: self.writer,
			strings: self.strings,
			current_tag: self.current_tag,
			first_element: self.first_element,
			values_parser: self.values_parser,
			is_last_end: self.is_last_end,
			is_one_line: self.is_one_line,
			namespace_depth: self.namespace_depth,
			resource_ids: self.resource_ids,
			app_package_name: self.app_package_name,
			class_name_cache: self.class_name_cache,
		}
	}

	/// Java `public BinaryXMLParser(RootNode rootNode)`.
	pub fn new(root: &mut RootNode) -> BinaryXMLParser<'a> {
		let manifest_attributes = root.init_manifest_attributes();
		let attr_new_line = !root.get_args().is_skip_xml_pretty_print();
		let res_names = match java_try(|| {
			let const_storage = root.get_const_values();
			Ok(const_storage.get_resources_names().clone())
		}) {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				throw(new_string_throwable(Some(JStr::from("BinaryXMLParser init error")), Some(e)))
			}
			Err(e) => throw(e),
		};
		BinaryXMLParser {
			base: CommonBinaryParser::new(),
			manifest_attributes,
			attr_new_line,
			res_names: Some(res_names),
			ns_map: None,
			ns_map_generated: None,
			defined_namespaces: None,
			tag_attr_deobf_names: HashMap::new(),
			writer: None,
			strings: None,
			current_tag: JStr::from("ERROR"),
			first_element: false,
			values_parser: None,
			is_last_end: true,
			is_one_line: true,
			namespace_depth: 0,
			resource_ids: None,
			app_package_name: None,
			class_name_cache: None,
		}
	}

	/// Java field access `is.<method>` (`CommonBinaryParser.is`); null → NullPointerException.
	fn is(&mut self) -> &mut ParserStream<'a> {
		self.base.is.as_mut().expect("NullPointerException: CommonBinaryParser.is")
	}

	/// Java field access `writer.<method>`; null → NullPointerException.
	fn writer(&self) -> Shared<dyn ICodeWriter> {
		self.writer.clone().expect("NullPointerException: BinaryXMLParser.writer")
	}

	fn ns_map(&self) -> &HashMap<JStr, JStr> {
		self.ns_map.as_ref().expect("NullPointerException: BinaryXMLParser.nsMap")
	}

	fn ns_map_mut(&mut self) -> &mut HashMap<JStr, JStr> {
		self.ns_map.as_mut().expect("NullPointerException: BinaryXMLParser.nsMap")
	}

	fn die(&self, message: &str) -> JResult<()> {
		self.base.die(&JStr::from(message))
	}

	/// Java `public synchronized ICodeInfo parse(InputStream inputStream) throws IOException`.
	/// The caller keeps the stream (as in Java); `is` borrows it only while `parse` runs.
	pub fn parse(&mut self, root: &mut RootNode, input_stream: &'a mut dyn InputStream) -> JResult<Shared<dyn ICodeInfo>> {
		// JAVA: synchronized(this)
		self.resource_ids = None;
		self.base.is = Some(ParserStream::new(Box::new(input_stream)));
		let result: JResult<Shared<dyn ICodeInfo>> = (|| {
			if !self.is_binary_xml()? {
				let is: &mut dyn InputStream = self.is();
				return resources_loader::load_to_code_writer_input_stream(is);
			}
			self.ns_map_generated = Some(HashSet::new());
			self.ns_map = Some(HashMap::new());
			self.defined_namespaces = Some(HashSet::new());
			self.writer = Some(root.make_code_writer());
			self.writer().get().add_string(&JStr::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>"));
			self.first_element = true;
			self.decode(root)?;
			self.ns_map = None;
			self.defined_namespaces = None;
			let code_info = self.writer().get().finish();
			self.class_name_cache = None; // reset class name cache
			Ok(code_info)
		})();
		// JAVA: `is` keeps the stream after return, but is never read outside parse.
		self.base.is = None;
		result
	}

	fn is_binary_xml(&mut self) -> JResult<bool> {
		self.is().mark(4);
		let _v = self.is().read_int16()?; // version
		let h = self.is().read_int16()?; // header size
		// Some APK Manifest.xml the version is 0
		if h == 0x0008 {
			return Ok(true);
		}
		self.is().reset()?;
		Ok(false)
	}

	pub(crate) fn decode(&mut self, root: &mut RootNode) -> JResult<()> {
		let size = self.is().read_int32()?;
		while self.is().get_pos() < size as i64 {
			let type_ = self.is().read_int16()?;
			match type_ {
				RES_NULL_TYPE => {
					// NullType is just doing nothing
				}
				RES_STRING_POOL_TYPE => {
					// JAVA: strings = parseStringPoolNoType();
					//       valuesParser = new ValuesParser(strings, resNames);
					// Java shares one `BinaryXMLStrings` object between the two. Here each holds a
					// clone: the string data is immutable after parsing, and the only mutable state
					// is the `cache`, filled by `get` (memoization of the same decoded value) or by
					// `put` (never called on these instances), so lookups return the same strings.
					let strings = self.base.parse_string_pool_no_type()?;
					self.values_parser = Some(ValuesParser::new(
						Some(strings.clone()),
						self.res_names.clone().expect("NullPointerException: BinaryXMLParser.resNames"),
					));
					self.strings = Some(strings);
				}
				RES_XML_RESOURCE_MAP_TYPE => {
					self.parse_resource_map()?;
				}
				RES_XML_START_NAMESPACE_TYPE => {
					self.parse_name_space()?;
				}
				RES_XML_CDATA_TYPE => {
					self.parse_c_data()?;
				}
				RES_XML_END_NAMESPACE_TYPE => {
					self.parse_name_space_end()?;
				}
				RES_XML_START_ELEMENT_TYPE => {
					self.parse_element(root)?;
				}
				RES_XML_END_ELEMENT_TYPE => {
					self.parse_element_end(root)?;
				}

				_ => {
					if self.namespace_depth == 0 {
						// skip padding on file end
						return Ok(());
					}
					let mut sb = JStrBuilder::new();
					sb.append_str("Type: 0x").append_str(&int_to_hex_string(type_)).append_str(" not yet implemented");
					self.base.die(&sb.build())?;
				}
			}
		}
		Ok(())
	}

	fn parse_resource_map(&mut self) -> JResult<()> {
		if self.is().read_int16()? != 0x8 {
			self.die("Header size of resmap is not 8!")?;
		}
		let size = self.is().read_int32()?;
		let len = size.wrapping_sub(8) / 4;
		let len_usize = usize::try_from(len).expect("NegativeArraySizeException");
		self.resource_ids = Some(vec![0i32; len_usize].into_boxed_slice());
		for i in 0..len {
			let v = self.is().read_int32()?;
			self.resource_ids.as_mut().expect("NullPointerException")[i as usize] = v;
		}
		Ok(())
	}

	fn parse_name_space(&mut self) -> JResult<()> {
		let header_size = self.is().read_int16()?;
		if header_size > 0x10 {
			tracing::warn!("Invalid namespace header");
		} else if header_size < 0x10 {
			self.die("NAMESPACE header is not 0x10 big")?;
		}
		let size = self.is().read_int32()?;
		if size > 0x18 {
			tracing::warn!("Invalid namespace size");
		} else if size < 0x18 {
			self.die("NAMESPACE header chunk is not 0x18 big")?;
		}

		let _begin_line_number = self.is().read_int32()?;
		let _comment = self.is().read_int32()?;
		let begin_prefix = self.is().read_int32()?;
		let begin_u_r_i = self.is().read_int32()?;
		self.is().skip(header_size.wrapping_sub(0x10) as i64)?;

		let ns_key = self.get_string(begin_u_r_i);
		let ns_value = self.get_string(begin_prefix);
		if string_utils::not_blank(Some(&ns_key)) && !self.ns_map().values().any(|v| *v == ns_value) {
			// Java `putIfAbsent`: values are never null, so "absent" is "key not present".
			if !self.ns_map().contains_key(&ns_key) {
				self.ns_map_mut().insert(ns_key, ns_value);
			}
		}
		self.namespace_depth = self.namespace_depth.wrapping_add(1);
		Ok(())
	}

	fn parse_name_space_end(&mut self) -> JResult<()> {
		let header_size = self.is().read_int16()?;
		if header_size > 0x10 {
			tracing::warn!("Invalid namespace end");
		} else if header_size < 0x10 {
			self.die("NAMESPACE end is not 0x10 big")?;
		}
		let data_size = self.is().read_int32()?;
		if data_size != 0x18 {
			tracing::warn!("Invalid namespace end size");
		}
		let _end_line_number = self.is().read_int32()?;
		let _comment = self.is().read_int32()?;
		let end_prefix = self.is().read_int32()?;
		let end_u_r_i = self.is().read_int32()?;
		self.is().skip(header_size.wrapping_sub(0x10) as i64)?;
		self.namespace_depth = self.namespace_depth.wrapping_sub(1);

		let ns_key = self.get_string(end_u_r_i);
		let ns_value = self.get_string(end_prefix);
		if string_utils::not_blank(Some(&ns_key)) && !self.ns_map().values().any(|v| *v == ns_value) {
			// Java `putIfAbsent`: values are never null, so "absent" is "key not present".
			if !self.ns_map().contains_key(&ns_key) {
				self.ns_map_mut().insert(ns_key, ns_value);
			}
		}
		Ok(())
	}

	fn parse_c_data(&mut self) -> JResult<()> {
		if self.is().read_int16()? != 0x10 {
			self.die("CDATA header is not 0x10")?;
		}
		if self.is().read_int32()? != 0x1C {
			self.die("CDATA header chunk is not 0x1C")?;
		}
		let line_number = self.is().read_int32()?;
		self.is().skip(4)?;

		let str_index = self.is().read_int32()?;
		let str = self.get_string(str_index);
		if !self.is_last_end {
			self.is_last_end = true;
			self.writer().get().add_char('>' as u16);
		}
		self.writer().get().attach_source_line_int(line_number);
		let escaped_str = string_utils::escape_xml(&str);
		self.writer().get().add_string(&escaped_str);

		let size: i64 = self.is().read_int16()? as i64;
		self.is().skip(size.wrapping_sub(2))?;
		Ok(())
	}

	fn parse_element(&mut self, root: &mut RootNode) -> JResult<()> {
		if self.first_element {
			self.first_element = false;
		} else {
			self.writer().get().inc_indent();
		}
		if self.is().read_int16()? != 0x10 {
			self.die("ELEMENT HEADER SIZE is not 0x10")?;
		}
		// TODO: Check element chunk size
		let start_pos: i64 = self.is().get_pos();
		let element_size = self.is().read_int32()?;
		let element_beg_line_number = self.is().read_int32()?;
		let _comment = self.is().read_int32()?;
		let _start_n_s = self.is().read_int32()?;
		let start_n_s_name = self.is().read_int32()?; // actually is elementName...
		if !self.is_last_end && !(self.current_tag == "ERROR") {
			self.writer().get().add_char('>' as u16);
		}
		self.is_one_line = true;
		self.is_last_end = false;
		let s = self.get_string(start_n_s_name);
		self.current_tag = self.deobf_class_name(root, &s);
		let tag = self.current_tag.clone();
		self.current_tag = self.get_valid_tag_attribute_name(&tag);
		self.writer().get().start_line_char('<' as u16).add_string(&self.current_tag);
		self.writer().get().attach_source_line_int(element_beg_line_number);
		let attribute_start = self.is().read_int16()?;
		if attribute_start != 0x14 {
			self.die("startNS's attributeStart is not 0x14")?;
		}
		let attribute_size = self.is().read_int16()?;
		if attribute_size < 0x14 {
			self.die("startNS's attributeSize is less than 0x14")?;
		}

		let attribute_count = self.is().read_int16()?;
		let _id_index = self.is().read_int16()?;
		let _class_index = self.is().read_int16()?;
		let _style_index = self.is().read_int16()?;
		let defined_len =
			self.defined_namespaces.as_ref().expect("NullPointerException: BinaryXMLParser.definedNamespaces").len();
		if self.current_tag == "manifest" || defined_len != self.ns_map().len() {
			// JAVA: iterates nsMap.entrySet() live; the body never modifies nsMap, so a snapshot
			// of the entries (same order) is equivalent.
			let entries: Vec<(JStr, JStr)> = self.ns_map().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
			for (entry_key, entry_value) in entries {
				let defined = self
					.defined_namespaces
					.as_mut()
					.expect("NullPointerException: BinaryXMLParser.definedNamespaces");
				if !defined.contains(&entry_key) {
					defined.add(entry_key.clone());
					let ns_value = self.get_valid_tag_attribute_name(&entry_value);
					let w = self.writer();
					let mut w = w.get();
					w.add_string(&JStr::from(" xmlns"));
					// JAVA: `nsValue != null` unreachable — getValidTagAttributeName never returns null.
					if !ns_value.trim().is_empty() {
						w.add_char(':' as u16);
						w.add_string(&ns_value);
					}
					w.add_string(&JStr::from("=\""))
						.add_string(&string_utils::escape_xml(&entry_key))
						.add_char('"' as u16);
				}
			}
		}
		let mut attr_cache: HashSet<JStr> = HashSet::new();
		let attr_new_line = attribute_count != 1 && self.attr_new_line;
		for i in 0..attribute_count {
			self.parse_attribute(root, i, attr_new_line, &mut attr_cache, attribute_size)?;
		}
		let end_pos: i64 = self.is().get_pos();
		if end_pos.wrapping_sub(start_pos).wrapping_add(0x4) < element_size as i64 {
			self.is().skip((element_size as i64).wrapping_sub(end_pos.wrapping_sub(start_pos).wrapping_add(0x4)))?;
		}
		Ok(())
	}

	fn parse_attribute(
		&mut self,
		root: &mut RootNode,
		_i: i32,
		new_line: bool,
		attr_cache: &mut HashSet<JStr>,
		attribute_size: i32,
	) -> JResult<()> {
		let attribute_n_s = self.is().read_int32()?;
		let attribute_name = self.is().read_int32()?;
		let _attribute_raw_value = self.is().read_int32()?;
		self.is().skip(3)?;
		let attr_val_data_type = self.is().read_int8()?;
		let attr_val_data = self.is().read_int32()?;

		self.is().skip(attribute_size.wrapping_sub(0x14) as i64)?;

		let mut short_ns_name: Option<JStr> = None;
		if attribute_n_s != -1 {
			short_ns_name = self.get_attribute_n_s(attribute_n_s, new_line);
		}
		let raw_attr_name = self.get_attribute_name(attribute_name);
		let attr_name = self.get_valid_tag_attribute_name(&raw_attr_name);
		let attr_full_name = match &short_ns_name {
			Some(short_ns_name) => {
				let mut sb = JStrBuilder::new();
				sb.append(short_ns_name).append_str(":").append(&attr_name);
				sb.build()
			}
			None => attr_name.clone(),
		};
		// do not dump duplicated values
		if xml_deobf::is_duplicated_attr(&attr_full_name, attr_cache) {
			return Ok(());
		}

		if new_line {
			self.writer().get().start_line().add_indent();
		} else {
			self.writer().get().add_char(' ' as u16);
		}
		self.writer().get().add_string(&attr_full_name).add_string(&JStr::from("=\""));
		let decoded_attr = self.manifest_attributes.get().decode(&attr_full_name, attr_val_data as i64);
		if let Some(mut decoded_attr) = decoded_attr {
			self.memorize_package_name(&attr_name, Some(&decoded_attr));
			if self.is_deobf_candidate_attr(&attr_full_name) {
				decoded_attr = self.deobf_class_name(root, &decoded_attr);
			}
			let writer = self.writer();
			self.attach_class_node(root, &writer, &attr_name, Some(&decoded_attr));
			self.writer().get().add_string(&string_utils::escape_xml(&decoded_attr));
		} else {
			self.decode_attribute(root, attribute_n_s, attr_val_data_type, attr_val_data, &attr_full_name);
		}
		if let Some(short_ns_name) = &short_ns_name {
			if *short_ns_name == "android" {
				if attr_name == "pathData" {
					root.get_gradle_info_storage_mut().set_vector_path_data(true);
				} else if attr_name == "fillType" {
					root.get_gradle_info_storage_mut().set_vector_fill_type(true);
				}
			}
		}
		self.writer().get().add_char('"' as u16);
		Ok(())
	}

	fn get_attribute_n_s(&mut self, attribute_n_s: i32, new_line: bool) -> Option<JStr> {
		let mut attr_url = self.get_string(attribute_n_s);
		// JAVA: `attrUrl == null` unreachable — getString never returns null.
		if attr_url.is_empty() {
			if is_res_internal_id(attribute_n_s) {
				return None;
			} else {
				attr_url = JStr::from(ANDROID_NS_URL);
			}
		}
		let mut attr_name = self.ns_map().get(&attr_url).cloned();
		if attr_name.is_none() {
			attr_name = Some(self.generate_name_for_n_s(&attr_url, new_line));
		}
		attr_name
	}

	fn generate_name_for_n_s(&mut self, attr_url: &JStr, new_line: bool) -> JStr {
		let attr_name: JStr;
		if *attr_url == ANDROID_NS_URL {
			attr_name = JStr::from(ANDROID_NS_VALUE);
			self.ns_map_mut().insert(JStr::from(ANDROID_NS_URL), attr_name.clone());
		} else {
			let mut i: i32 = 1;
			loop {
				let mut sb = JStrBuilder::new();
				sb.append_str("ns").append_str(&i.to_string());
				let candidate = sb.build();
				let generated =
					self.ns_map_generated.as_ref().expect("NullPointerException: BinaryXMLParser.nsMapGenerated");
				if !generated.contains(&candidate) && !self.ns_map().values().any(|v| *v == candidate) {
					self.ns_map_generated
						.as_mut()
						.expect("NullPointerException: BinaryXMLParser.nsMapGenerated")
						.add(candidate.clone());
					// do not add generated value to nsMap
					// because attrUrl might be used in a neighbor element, but never defined
					attr_name = candidate;
					break;
				}
				i = i.wrapping_add(1);
			}
		}
		if new_line {
			self.writer().get().start_line().add_indent();
		} else {
			self.writer().get().add_char(' ' as u16);
		}
		self.writer()
			.get()
			.add_string(&JStr::from("xmlns:"))
			.add_string(&attr_name)
			.add_string(&JStr::from("=\""))
			.add_string(attr_url)
			.add_string(&JStr::from("\" "));
		attr_name
	}

	fn get_attribute_name(&mut self, id: i32) -> JStr {
		// As the outcome of https://github.com/skylot/jadx/issues/1208
		// Android seems to favor entries from AndroidResMap and only if
		// there is no entry uses the values form the XML string pool
		if let Some(resource_ids) = &self.resource_ids {
			if 0 <= id && (id as i64) < resource_ids.len() as i64 {
				let res_id = resource_ids[id as usize];
				let str = android_resources_map::get_res_name(res_id);
				if let Some(str) = str {
					// cut type before /
					let type_end = str.index_of_char('/' as u16);
					if type_end != -1 {
						return str.substring_from(type_end.wrapping_add(1));
					}
					return str;
				}
			}
		}

		let str = self.get_string(id);
		// JAVA: `str == null` unreachable — getString never returns null.
		if str.is_empty() {
			let mut sb = JStrBuilder::new();
			sb.append_str("NOT_FOUND_0x").append_str(&int_to_hex_string(id));
			return sb.build();
		}
		str
	}

	fn get_string(&mut self, str_id: i32) -> JStr {
		let strings = self.strings.as_mut().expect("NullPointerException: BinaryXMLParser.strings");
		if 0 <= str_id && str_id < strings.size() {
			return strings.get(str_id);
		}
		let mut sb = JStrBuilder::new();
		sb.append_str("NOT_FOUND_STR_0x").append_str(&int_to_hex_string(str_id));
		sb.build()
	}

	fn decode_attribute(
		&mut self,
		root: &RootNode,
		_attribute_n_s: i32,
		attr_val_data_type: i32,
		attr_val_data: i32,
		attr_full_name: &JStr,
	) {
		if attr_val_data_type == TYPE_REFERENCE {
			// reference custom processing
			let res_name = self
				.res_names
				.as_ref()
				.expect("NullPointerException: BinaryXMLParser.resNames")
				.get(&attr_val_data)
				.cloned();
			if let Some(res_name) = res_name {
				let w = self.writer();
				let mut w = w.get();
				w.add_char('@' as u16);
				if res_name.starts_with(&JStr::from("id/")) {
					w.add_char('+' as u16);
				}
				w.add_string(&res_name);
			} else {
				let android_res_name = android_resources_map::get_res_name(attr_val_data);
				if let Some(android_res_name) = android_res_name {
					self.writer().get().add_string(&JStr::from("@android:")).add_string(&android_res_name);
				} else if attr_val_data == 0 {
					self.writer().get().add_string(&JStr::from("@null"));
				} else {
					self.writer()
						.get()
						.add_string(&JStr::from("0x"))
						.add_string(&JStr::from(int_to_hex_string(attr_val_data)));
				}
			}
		} else {
			let mut str: Option<JStr>;
			match java_try(|| {
				Ok(self
					.values_parser
					.as_mut()
					.expect("NullPointerException: BinaryXMLParser.valuesParser")
					.decode_value_int_int(attr_val_data_type, attr_val_data))
			}) {
				Ok(v) => str = v,
				Err(e) if e.is_instance_of(&JADX_RUNTIME_EXCEPTION) => {
					tracing::error!(error = %e, "Failed to decode attribute value of \"{}\"", attr_full_name);
					str = None;
				}
				// No checked exception can come out of the body; unchecked ones keep unwinding.
				Err(e) => throw(e),
			}
			self.memorize_package_name(attr_full_name, str.as_ref());
			if self.is_deobf_candidate_attr(attr_full_name) {
				// JAVA: deobfClassName(null) NPEs inside XmlDeobf.deobfClassName (indexOf on null).
				let s = str.as_ref().expect("NullPointerException: XmlDeobf.deobfClassName potentialClassName");
				str = Some(self.deobf_class_name(root, s));
			}
			let writer = self.writer();
			self.attach_class_node(root, &writer, attr_full_name, str.as_ref());
			let out = match &str {
				Some(s) => string_utils::escape_xml(s),
				None => JStr::from("null"),
			};
			self.writer().get().add_string(&out);
		}
	}

	fn parse_element_end(&mut self, root: &mut RootNode) -> JResult<()> {
		if self.is().read_int16()? != 0x10 {
			self.die("ELEMENT END header is not 0x10")?;
		}
		if self.is().read_int32()? != 0x18 {
			self.die("ELEMENT END header chunk is not 0x18 big")?;
		}
		let end_line_number = self.is().read_int32()?;
		let _comment = self.is().read_int32()?;
		let _element_n_s = self.is().read_int32()?;
		let element_name_id = self.is().read_int32()?;
		let s = self.get_string(element_name_id);
		let mut elem_name = self.deobf_class_name(root, &s);
		elem_name = self.get_valid_tag_attribute_name(&elem_name);
		if self.current_tag == elem_name && self.is_one_line && !self.is_last_end {
			self.writer().get().add_string(&JStr::from("/>"));
		} else {
			self.writer().get().start_line_string(&JStr::from("</"));
			self.writer().get().attach_source_line_int(end_line_number);
			// if (elementNS != -1) {
			// writer.add(getString(elementNS)).add(':');
			// }
			self.writer().get().add_string(&elem_name).add_char('>' as u16);
		}
		self.is_last_end = true;
		if self.writer().get().get_indent() != 0 {
			self.writer().get().dec_indent();
		}
		Ok(())
	}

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
			if !self.tag_attr_deobf_names.values().any(|v| *v == generated) {
				break;
			}
		}
		self.tag_attr_deobf_names.insert(original_name.clone(), generated.clone());
		generated
	}

	fn attach_class_node(
		&mut self,
		root: &RootNode,
		writer: &Shared<dyn ICodeWriter>,
		attr_full_name: &JStr,
		cls_name: Option<&JStr>,
	) {
		if !writer.get().is_metadata_supported() {
			return;
		}
		let cls_name = match cls_name {
			Some(c) if *attr_full_name == "android:name" => c,
			_ => return,
		};
		let cls_full_name: JStr;
		if cls_name.starts_with(&JStr::from(".")) {
			// Java string concat: a null appPackageName renders as "null".
			let mut sb = JStrBuilder::new();
			match &self.app_package_name {
				Some(p) => sb.append(p),
				None => sb.append_str("null"),
			};
			sb.append(cls_name);
			cls_full_name = sb.build();
		} else {
			cls_full_name = cls_name.clone();
		}
		if self.class_name_cache.is_none() {
			self.class_name_cache = Some(root.build_full_alias_class_cache());
		}
		let class_node = self.class_name_cache.as_ref().expect("set above").get(&cls_full_name).copied();
		if let Some(class_node) = class_node {
			writer.get().attach_annotation_i_code_annotation(Shared::new(CodeNodeRef::Class(class_node)).upcast(|a| a as _));
		}
	}

	fn deobf_class_name(&self, root: &RootNode, class_name: &JStr) -> JStr {
		let new_name = xml_deobf::deobf_class_name(root, class_name, self.app_package_name.as_ref());
		if let Some(new_name) = new_name {
			return new_name;
		}
		class_name.clone()
	}

	fn is_deobf_candidate_attr(&self, attr_full_name: &JStr) -> bool {
		*attr_full_name == "android:name"
	}

	fn memorize_package_name(&mut self, attr_full_name: &JStr, attr_value: Option<&JStr>) {
		if self.current_tag == "manifest" && *attr_full_name == "package" {
			self.app_package_name = attr_value.cloned();
		}
	}
}

/// Java `private static String generateTagAttrName()`.
///
/// Java: `Random r = new Random();` then 6 times `sb.append((char) (r.nextInt(26) + 'a'))`.
/// The seed is nondeterministic per call in Java (JAVA-NONDET), so the generated names vary
/// between runs.
fn generate_tag_attr_name() -> JStr {
	let length: i32 = 6;
	// JAVA-NONDET: `new Random()` seeds from `seedUniquifier() ^ System.nanoTime()`; the seed here
	// is drawn from a per-process random hasher, so names differ per run as in Java.
	let mut r = JavaRandom::new_unseeded();
	let mut sb = JStrBuilder::new();
	for _i in 1..=length {
		sb.append_char((r.next_int_bound(26) + 'a' as i32) as u16);
	}
	sb.build()
}

/// Minimal local equivalent of `java.util.Random` (same 48-bit LCG, `nextInt(int bound)`
/// algorithm); `crate::java::util` has no `Random` shim yet.
struct JavaRandom {
	seed: i64,
}

impl JavaRandom {
	const MULTIPLIER: i64 = 0x5DEECE66D;
	const ADDEND: i64 = 0xB;
	const MASK: i64 = (1i64 << 48) - 1;

	/// Java `new Random()`: nondeterministic seed, scrambled as in `Random(long seed)`.
	fn new_unseeded() -> JavaRandom {
		use std::hash::{BuildHasher, Hasher};
		use std::sync::atomic::{AtomicU64, Ordering};
		static COUNTER: AtomicU64 = AtomicU64::new(0);
		let mut h = std::collections::hash_map::RandomState::new().build_hasher();
		h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
		h.write_u128(
			std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()),
		);
		let seed = h.finish() as i64;
		JavaRandom { seed: (seed ^ Self::MULTIPLIER) & Self::MASK }
	}

	fn next(&mut self, bits: u32) -> i32 {
		self.seed = self.seed.wrapping_mul(Self::MULTIPLIER).wrapping_add(Self::ADDEND) & Self::MASK;
		((self.seed as u64) >> (48 - bits)) as i32
	}

	/// Java `nextInt(int bound)` for `bound > 0`.
	fn next_int_bound(&mut self, bound: i32) -> i32 {
		let mut r = self.next(31);
		let m = bound - 1;
		if bound & m == 0 {
			// i.e., bound is a power of 2
			r = ((bound as i64 * r as i64) >> 31) as i32;
		} else {
			let mut u = r;
			loop {
				r = u % bound;
				if u.wrapping_sub(r).wrapping_add(m) >= 0 {
					break;
				}
				u = self.next(31);
			}
		}
		r
	}
}
