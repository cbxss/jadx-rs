// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResXmlGen.java

use std::sync::LazyLock;

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::simple_code_writer::SimpleCodeWriter;
use crate::api::jadx_args::JadxArgs;
use crate::core::utils::string_utils;
use crate::core::xmlgen::entry::proto_value::ProtoValue;
use crate::core::xmlgen::entry::raw_named_value::RawNamedValue;
use crate::core::xmlgen::entry::resource_entry::ResourceEntry;
use crate::core::xmlgen::entry::values_parser::ValuesParser;
use crate::core::xmlgen::manifest_attributes::ManifestAttributes;
use crate::core::xmlgen::parser_constants;
use crate::core::xmlgen::parser_constants::{PLURALS_MAP, TYPE_REFERENCE};
use crate::core::xmlgen::res_container;
use crate::core::xmlgen::res_container::ResContainer;
use crate::core::xmlgen::resource_storage::ResourceStorage;
use crate::core::xmlgen::string_formatted_check;
use crate::core::xmlgen::xml_gen_utils;
use crate::ir::Shared;
use crate::java::exceptions::{java_try, throw, NUMBER_FORMAT_EXCEPTION};
use crate::java::lang::Integer;
use crate::java::JavaThrowable;
use crate::java::util::{HashMap, HashSet};
use crate::java::{JList, JStr, JStrBuilder};

/// Skip only file based resource type
/// (lookup-only `HashSet`, never iterated)
static SKIP_RES_TYPES: LazyLock<HashSet<JStr>> = LazyLock::new(|| {
	let mut set = HashSet::new();
	for s in [
		"anim",
		"animator",
		"font",
		"id", // skip id type, it is usually auto generated when used this syntax "@+id/my_id"
		"interpolator",
		"layout",
		"menu",
		"mipmap",
		"navigation",
		"raw",
		"transition",
		"xml",
	] {
		set.add(JStr::from(s));
	}
	set
});

/// Java `public class ResXmlGen`. TYPES.tsv: scope `value`, equality `identity`.
///
/// OWNERSHIP.tsv marks all three fields `borrowed?`: the only constructor call
/// (ResTableBinaryParser.java:105) passes its own `resStorage` (used again right after for
/// `XmlGenUtils.makeXmlDump`) and `root.initManifestAttributes()` (owned by `RootNode`), and
/// `ResXmlGen` only reads them, so they are borrowed for `'a`. `vp` is borrowed `&mut` because
/// `ValuesParser::decode_value_*` take `&mut self` (BinaryXMLStrings caches on `get`), so the
/// methods that reach it take `&mut self`.
pub struct ResXmlGen<'a> {
	res_storage: &'a ResourceStorage,
	vp: &'a mut ValuesParser,
	manifest_attributes: &'a ManifestAttributes,
}

impl<'a> ResXmlGen<'a> {
	pub fn new(
		res_storage: &'a ResourceStorage,
		vp: &'a mut ValuesParser,
		manifest_attributes: &'a ManifestAttributes,
	) -> ResXmlGen<'a> {
		ResXmlGen {
			res_storage,
			vp,
			manifest_attributes,
		}
	}

	pub fn make_resources_xml(&mut self, args: &JadxArgs) -> JList<ResContainer> {
		// JAVA: Map<String, ICodeWriter> holding `new SimpleCodeWriter(args)`; the concrete type is
		// kept so the writer methods dispatch statically (see guide_gaps on ICodeWriter dyn use).
		// Iteration order of this HashMap only feeds `files`, which is sorted below.
		let mut cont_map: HashMap<JStr, SimpleCodeWriter> = HashMap::new();
		// copy the `&'a` out so iterating it does not hold a borrow of `self` across `add_value(&mut self)`
		let res_storage: &'a ResourceStorage = self.res_storage;
		for ri_handle in res_storage.get_resources() {
			let ri = ri_handle.get();
			if SKIP_RES_TYPES.contains(ri.get_type_name()) {
				continue;
			}
			let fn_ = self.get_file_name(&ri);
			if cont_map.get(&fn_).is_none() {
				let mut cw = SimpleCodeWriter::new_jadx_args(args);
				cw.add_string(&JStr::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>"));
				cw.start_line_string(&JStr::from("<resources>"));
				cw.inc_indent();
				cont_map.insert(fn_.clone(), cw);
			}
			let cw = cont_map.get_mut(&fn_).expect("cw was just put");
			self.add_value(cw, &ri);
		}

		let mut files: JList<ResContainer> = JList::with_capacity(cont_map.len());
		for (key, content) in cont_map.iter_mut() {
			let file_name: JStr = key.clone();
			content.dec_indent();
			content.start_line_string(&JStr::from("</resources>"));
			let code_info: Shared<dyn ICodeInfo> = content.finish();
			files.add(res_container::text_resource(file_name, code_info));
		}
		// Collections.sort -> ResContainer.compareTo (stable)
		files.sort_by(|a, b| a.cmp(b));
		files
	}

	fn add_value<W: ICodeWriter + ?Sized>(&mut self, cw: &mut W, ri: &ResourceEntry) {
		if ri.get_proto_value().is_some() {
			let proto_value: &ProtoValue = ri.get_proto_value().expect("checked above");
			if proto_value.get_value().is_some() && proto_value.get_named_values().is_none() {
				self.add_simple_value(
					cw,
					ri.get_type_name(),
					ri.get_type_name(),
					Some(&JStr::from("name")),
					Some(ri.get_key_name()),
					proto_value.get_value(),
				);
			} else {
				cw.start_line();
				cw.add_char(b'<' as u16).add_string(ri.get_type_name()).add_char(b' ' as u16);
				let item_tag = JStr::from("item");
				cw.add_string(&JStr::from("name=\"")).add_string(ri.get_key_name()).add_char(b'"' as u16);
				if *ri.get_type_name() == "attr" && proto_value.get_value().is_some() {
					cw.add_string(&JStr::from(" format=\""))
						.add_string(proto_value.get_value().expect("checked above"))
						.add_char(b'"' as u16);
				}
				if let Some(parent) = proto_value.get_parent() {
					cw.add_string(&JStr::from(" parent=\"")).add_string(parent).add_char(b'"' as u16);
				}
				cw.add_string(&JStr::from(">"));

				cw.inc_indent();
				for value in proto_value.get_named_values().expect("NPE: protoValue.getNamedValues()") {
					self.add_proto_item(cw, &item_tag, ri.get_type_name(), value);
				}
				cw.dec_indent();
				cw.start_line().add_string(&JStr::from("</")).add_string(ri.get_type_name()).add_char(b'>' as u16);
			}
		} else if ri.get_simple_value().is_some() {
			let value_str: Option<JStr> = self
				.vp
				.decode_value_raw_value(ri.get_simple_value().expect("checked above"));
			self.add_simple_value(
				cw,
				ri.get_type_name(),
				ri.get_type_name(),
				Some(&JStr::from("name")),
				Some(ri.get_key_name()),
				value_str.as_ref(),
			);
		} else {
			let mut skip_named_values = false;
			cw.start_line();
			cw.add_char(b'<' as u16).add_string(ri.get_type_name()).add_string(&JStr::from(" name=\""));
			let mut item_tag = JStr::from("item");
			if *ri.get_type_name() == "attr" && !ri.get_named_values().expect("NPE: ri.getNamedValues()").is_empty() {
				let named_values: &[RawNamedValue] = ri.get_named_values().expect("checked above");
				cw.add_string(ri.get_key_name());
				let type_: i32 = named_values[0].get_raw_value().get_data();
				if (type_ & parser_constants::ATTR_TYPE_ENUM) != 0 {
					item_tag = JStr::from("enum");
				} else if (type_ & parser_constants::ATTR_TYPE_FLAGS) != 0 {
					item_tag = JStr::from("flag");
				}
				let format_value: Option<JStr> = xml_gen_utils::get_attr_type_as_string(type_);
				if let Some(format_value) = &format_value {
					cw.add_string(&JStr::from("\" format=\"")).add_string(format_value);
				}
				if named_values.len() > 1 {
					for rv in named_values {
						if rv.get_name_ref() == parser_constants::ATTR_MIN {
							cw.add_string(&JStr::from("\" min=\""))
								.add_string(&JStr::from(rv.get_raw_value().get_data().to_string()));
							skip_named_values = true;
						}
					}
				}
			} else {
				cw.add_string(ri.get_key_name());
			}
			if *ri.get_type_name() == "style" || ri.get_parent_ref() != 0 {
				cw.add_string(&JStr::from("\" parent=\""));
				if ri.get_parent_ref() != 0 {
					let parent: Option<JStr> = self.vp.decode_value_int_int(TYPE_REFERENCE, ri.get_parent_ref());
					// JAVA: cw.add(null) appends "null" (StringBuilder.append(String))
					match &parent {
						Some(parent) => cw.add_string(parent),
						None => cw.add_string(&JStr::from("null")),
					};
				}
			}
			cw.add_string(&JStr::from("\">"));

			if !skip_named_values {
				cw.inc_indent();
				for value in ri.get_named_values().expect("NPE: ri.getNamedValues()") {
					self.add_item(cw, &item_tag, ri.get_type_name(), value);
				}
				cw.dec_indent();
			}
			cw.start_line().add_string(&JStr::from("</")).add_string(ri.get_type_name()).add_char(b'>' as u16);
		}
	}

	fn add_proto_item<W: ICodeWriter + ?Sized>(
		&self,
		cw: &mut W,
		item_tag: &JStr,
		type_name: &JStr,
		proto_value: &ProtoValue,
	) {
		let name: Option<&JStr> = proto_value.get_name();
		let value: Option<&JStr> = proto_value.get_value();
		// JAVA: switch (typeName) — String switch on a non-null typeName
		if *type_name == "attr" {
			if let Some(name) = name {
				self.add_simple_value(cw, type_name, item_tag, Some(name), value, Some(&JStr::from("")));
			}
		} else if *type_name == "style" {
			if let Some(name) = name {
				self.add_simple_value(cw, type_name, item_tag, Some(name), Some(&JStr::from("")), value);
			}
		} else if *type_name == "plurals" {
			self.add_simple_value(cw, type_name, item_tag, Some(&JStr::from("quantity")), name, value);
		} else {
			self.add_simple_value(cw, type_name, item_tag, None, None, value);
		}
	}

	fn add_item<W: ICodeWriter + ?Sized>(&mut self, cw: &mut W, item_tag: &JStr, type_name: &JStr, value: &RawNamedValue) {
		let name_str: Option<JStr> = self.vp.decode_name_ref(value.get_name_ref());
		let mut value_str: Option<JStr> = self.vp.decode_value_raw_value(value.get_raw_value());
		let data_type: i32 = value.get_raw_value().get_data_type();

		if *type_name != "attr" {
			if data_type == parser_constants::TYPE_REFERENCE
				&& (value_str.is_none() || *value_str.as_ref().expect("checked above") == "0")
			{
				value_str = Some(JStr::from("@null"));
			}
			if data_type == parser_constants::TYPE_INT_DEC && name_str.is_some() {
				let name_str_ref: &JStr = name_str.as_ref().expect("checked above");
				let value_str_ref: Option<&JStr> = value_str.as_ref();
				match java_try(|| {
					let int_val: i32 = match value_str_ref {
						Some(s) => Integer::parse_int(s),
						// JAVA: Integer.parseInt(null) throws NumberFormatException
						None => throw(JavaThrowable::new(&NUMBER_FORMAT_EXCEPTION, "Cannot parse null string: null")),
					};
					let new_val: Option<JStr> = self.manifest_attributes.decode(
						&name_str_ref
							.replace(&JStr::from("android:"), &JStr::from(""))
							.replace(&JStr::from("attr."), &JStr::from("")),
						int_val as i64,
					);
					Ok(new_val)
				}) {
					Ok(new_val) => {
						if new_val.is_some() {
							value_str = new_val;
						}
					}
					Err(e) if e.is_instance_of(&NUMBER_FORMAT_EXCEPTION) => {
						// ignore
					}
					Err(e) => throw(e),
				}
			}
			if data_type == parser_constants::TYPE_INT_HEX && name_str.is_some() {
				let name_str_ref: &JStr = name_str.as_ref().expect("checked above");
				let value_str_ref: Option<&JStr> = value_str.as_ref();
				match java_try(|| {
					// JAVA: Integer.decode(null) throws NPE (not caught below)
					let int_val: i32 = Integer::decode(value_str_ref.expect("NPE: Integer.decode(null)"));
					let new_val: Option<JStr> = self.manifest_attributes.decode(
						&name_str_ref
							.replace(&JStr::from("android:"), &JStr::from(""))
							.replace(&JStr::from("attr."), &JStr::from("")),
						int_val as i64,
					);
					Ok(new_val)
				}) {
					Ok(new_val) => {
						if new_val.is_some() {
							value_str = new_val;
						}
					}
					Err(e) if e.is_instance_of(&NUMBER_FORMAT_EXCEPTION) => {
						// ignore
					}
					Err(e) => throw(e),
				}
			}
		}
		// JAVA: switch (typeName) — String switch on a non-null typeName
		if *type_name == "attr" {
			if let Some(name_str) = &name_str {
				self.add_simple_value(cw, type_name, item_tag, Some(name_str), value_str.as_ref(), Some(&JStr::from("")));
			}
		} else if *type_name == "style" {
			if let Some(name_str) = &name_str {
				self.add_simple_value(cw, type_name, item_tag, Some(name_str), Some(&JStr::from("")), value_str.as_ref());
			}
		} else if *type_name == "plurals" {
			let quantity: Option<JStr> = PLURALS_MAP.get(&value.get_name_ref()).cloned();
			self.add_simple_value(
				cw,
				type_name,
				item_tag,
				Some(&JStr::from("quantity")),
				quantity.as_ref(),
				value_str.as_ref(),
			);
		} else {
			self.add_simple_value(cw, type_name, item_tag, None, None, value_str.as_ref());
		}
	}

	fn add_simple_value<W: ICodeWriter + ?Sized>(
		&self,
		cw: &mut W,
		type_name: &JStr,
		item_tag: &JStr,
		attr_name: Option<&JStr>,
		attr_value: Option<&JStr>,
		value_str: Option<&JStr>,
	) {
		let value_str: &JStr = match value_str {
			None => return,
			Some(v) => v,
		};
		if value_str.starts_with(&JStr::from("res/")) {
			// remove duplicated resources.
			return;
		}
		cw.start_line();
		cw.add_char(b'<' as u16).add_string(item_tag);
		if let (Some(attr_name), Some(attr_value)) = (attr_name, attr_value) {
			if *type_name == "attr" {
				cw.add_char(b' ' as u16)
					.add_string(&JStr::from("name=\""))
					.add_string(&attr_name.replace(&JStr::from("id."), &JStr::from("")))
					.add_string(&JStr::from("\" value=\""))
					.add_string(attr_value)
					.add_char(b'"' as u16);
			} else if *type_name == "style" {
				cw.add_char(b' ' as u16)
					.add_string(&JStr::from("name=\""))
					.add_string(&attr_name.replace(&JStr::from("attr."), &JStr::from("")))
					.add_char(b'"' as u16);
			} else {
				cw.add_char(b' ' as u16)
					.add_string(attr_name)
					.add_string(&JStr::from("=\""))
					.add_string(attr_value)
					.add_char(b'"' as u16);
			}
		}

		if *item_tag == "string"
			&& value_str.contains(&JStr::from("%"))
			&& string_formatted_check::has_multiple_non_positional_substitutions(value_str)
		{
			cw.add_string(&JStr::from(" formatted=\"false\""));
		}

		if value_str.is_empty() {
			cw.add_string(&JStr::from(" />"));
		} else {
			cw.add_char(b'>' as u16);
			if *item_tag == "string" || (*type_name == "array" && value_str.char_at(0) != b'@' as u16) {
				cw.add_string(&string_utils::escape_res_str_value(value_str));
			} else {
				cw.add_string(&string_utils::escape_res_value(value_str));
			}
			cw.add_string(&JStr::from("</")).add_string(item_tag).add_char(b'>' as u16);
		}
	}

	fn get_file_name(&self, ri: &ResourceEntry) -> JStr {
		let mut sb = JStrBuilder::new();
		let qualifiers: &JStr = ri.get_config();
		sb.append_str("res/values");
		if !qualifiers.is_empty() {
			sb.append(qualifiers);
		}
		sb.append_char(b'/' as u16);
		sb.append(ri.get_type_name());
		if !ri.get_type_name().ends_with(&JStr::from("s")) {
			sb.append_char(b's' as u16);
		}
		sb.append_str(".xml");
		sb.build()
	}
}
