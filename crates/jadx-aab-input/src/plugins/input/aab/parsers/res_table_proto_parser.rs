// Ported from jadx-plugins/jadx-aab-input/src/main/java/jadx/plugins/input/aab/parsers/ResTableProtoParser.java

use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::files::file_utils;
use jadx_core::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use jadx_core::core::xmlgen::entry::proto_value::ProtoValue;
use jadx_core::core::xmlgen::entry::resource_entry::ResourceEntry;
use jadx_core::core::xmlgen::entry::values_parser::ValuesParser;
use jadx_core::core::xmlgen::i_res_table_parser::IResTableParser;
use jadx_core::core::xmlgen::res_container::{self, ResContainer};
use jadx_core::core::xmlgen::res_xml_gen::ResXmlGen;
use jadx_core::core::xmlgen::resource_storage::ResourceStorage;
use jadx_core::core::xmlgen::xml_gen_utils;
use jadx_java::java::io::InputStream;
use jadx_java::java::{JList, JResult, JStr};
use jadx_java::shared::Shared;

use crate::ext::aapt2_proto::resources::{Package, ResourceTable, ValueValueCase};
use crate::plugins::input::aab::parsers::common_proto_parser::CommonProtoParser;

/// Java `public class ResTableProtoParser extends CommonProtoParser implements IResTableParser`.
/// TYPES.tsv: scope `value`, equality `identity`.
///
/// `root`: OWNERSHIP.tsv `ResTableProtoParser.root` = `/*&RootNode param*/`, so it is not stored;
/// every method that reads it takes `root` as a parameter (IResTableParser signatures).
pub struct ResTableProtoParser {
	/// Java superclass `CommonProtoParser` (inherited `protected parse(..)` overloads).
	base: CommonProtoParser,
	/// OWNERSHIP.tsv: `Option<ResourceStorage>` (default null).
	res_storage: Option<ResourceStorage>,
	base_file_name: JStr,
	/// Not a Java field. Java `getStrings()` returns `new BinaryXMLStrings()` on every call, but the
	/// trait returns a borrow (`Option<&BinaryXMLStrings>`), so an empty instance is kept here to
	/// lend out. A fresh empty `BinaryXMLStrings` holds no data, so this is equivalent.
	empty_strings: BinaryXMLStrings,
}

impl ResTableProtoParser {
	/// Java `public ResTableProtoParser(RootNode root)`. `root` is not stored (see struct doc).
	pub fn new(_root: &RootNode) -> ResTableProtoParser {
		ResTableProtoParser {
			base: CommonProtoParser::new(),
			res_storage: None,
			base_file_name: JStr::from(""),
			empty_strings: BinaryXMLStrings::new(),
		}
	}

	fn res_storage_mut(&mut self) -> &mut ResourceStorage {
		self.res_storage.as_mut().expect("NullPointerException: ResTableProtoParser.resStorage")
	}

	fn res_storage_ref(&self) -> &ResourceStorage {
		self.res_storage.as_ref().expect("NullPointerException: ResTableProtoParser.resStorage")
	}

	/// Java `private void parse(Package p)` (OVERLOADS.tsv: `parse_package`).
	fn parse_package(&mut self, p: &Package) {
		let package_name = p.get_package_name();
		self.res_storage_mut().set_app_package(&package_name);
		let types = p.get_type_list();

		for type_ in types.iter() {
			let type_name = type_.get_name();
			for entry in type_.get_entry_list().iter() {
				let id = p.get_package_id().get_id() << 24
					| type_.get_type_id().get_id() << 16
					| entry.get_entry_id().get_id();
				let entry_name = entry.get_name();
				for config_value in entry.get_config_value_list().iter() {
					let config = self.base.parse_configuration(&config_value.get_config());
					let res_entry = Shared::new(ResourceEntry::new(
						id,
						package_name.clone(),
						type_name.clone(),
						entry_name.clone(),
						config,
					));
					self.res_storage_mut().add(res_entry.clone());

					let proto_value: ProtoValue;
					if config_value.get_value().get_value_case() == ValueValueCase::Item {
						proto_value = ProtoValue::new_string(self.base.parse_item(&config_value.get_value().get_item()));
					} else {
						proto_value = self.base.parse_compound_value(&config_value.get_value().get_compound_value());
					}
					res_entry.get().set_proto_value(proto_value);
				}
			}
		}
	}
}

impl IResTableParser for ResTableProtoParser {
	/// Java `public void setBaseFileName(String fileName)`.
	fn set_base_file_name(&mut self, file_name: &JStr) {
		self.base_file_name = file_name.clone();
	}

	/// Java `public void decode(InputStream inputStream) throws IOException`.
	fn decode(&mut self, root: &mut RootNode, input_stream: &mut dyn InputStream) -> JResult<()> {
		let security = root.get_args().get_security();
		self.res_storage = Some(ResourceStorage::new(security));
		// Java `ResourceTable.parseFrom(byte[])`: the subset API takes the bytes as `&[u8]`.
		let bytes: Vec<u8> = file_utils::stream_to_byte_array(input_stream)?.iter().map(|b| *b as u8).collect();
		let table = ResourceTable::parse_from_bytes(&bytes)?;
		for p in table.get_package_list().iter() {
			self.parse_package(p);
		}
		self.res_storage_mut().finish();
		Ok(())
	}

	/// Java `public synchronized ResContainer decodeFiles()`.
	// JAVA: synchronized(this) — dropped (single-threaded).
	fn decode_files(&self, root: &mut RootNode) -> ResContainer {
		let res_storage = self.res_storage_ref();
		let mut vp = ValuesParser::new(Some(BinaryXMLStrings::new()), std::sync::Arc::new(res_storage.get_resources_names()));
		let manifest_attributes = root.init_manifest_attributes();
		let root: &RootNode = root;
		let manifest_attributes_ref = manifest_attributes.get_ref();
		let mut res_gen = ResXmlGen::new(res_storage, &mut vp, &*manifest_attributes_ref);
		let content = xml_gen_utils::make_xml_dump(&root.make_code_writer(), res_storage);
		let xml_files: JList<ResContainer> = res_gen.make_resources_xml(&root.get_args());
		res_container::resource_table(self.base_file_name.clone(), xml_files, content)
	}

	/// Java `public ResourceStorage getResStorage()`.
	fn get_res_storage(&self) -> &ResourceStorage {
		self.res_storage_ref()
	}

	/// Java `public BinaryXMLStrings getStrings()`: always a new empty instance (never null).
	fn get_strings(&self) -> Option<&BinaryXMLStrings> {
		Some(&self.empty_strings)
	}
}
