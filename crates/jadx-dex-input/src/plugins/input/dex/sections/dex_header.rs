// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexHeader.java

use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::JStr;
use jadx_java::jthrow;

use crate::plugins::input::dex::dex_exception::DEX_EXCEPTION;
use crate::plugins::input::dex::sections::dex_consts;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

// Java class `DexHeader`: value type, identity equality (no equals/hashCode in Java).
#[derive(Clone)]
pub struct DexHeader {
	version: JStr,
	class_defs_size: i32,
	class_defs_off: i32,
	string_ids_off: i32,
	type_ids_off: i32,
	type_ids_size: i32,
	field_ids_size: i32,
	field_ids_off: i32,
	proto_ids_size: i32,
	proto_ids_off: i32,
	method_ids_off: i32,
	method_ids_size: i32,

	call_site_off: i32,
	method_handle_off: i32,
}

impl DexHeader {
	/// Java `public DexHeader(SectionReader buf)`.
	pub fn new(buf: &mut SectionReader) -> DexHeader {
		let _magic: Vec<i8> = buf.read_byte_array(4);
		let version: JStr = buf.read_string(3);
		buf.skip(1);
		let _checksum: i32 = buf.read_int();
		let _signature: Vec<i8> = buf.read_byte_array(20);
		let _file_size: i32 = buf.read_int();
		let _header_size: i32 = buf.read_int();
		let endian_tag: i32 = buf.read_int();
		if endian_tag != dex_consts::ENDIAN_CONSTANT {
			jthrow!(
				DEX_EXCEPTION,
				"Unexpected endian tag: 0x{}",
				int_to_hex_string(endian_tag)
			);
		}
		let _link_size: i32 = buf.read_int();
		let _link_off: i32 = buf.read_int();
		let map_list_off: i32 = buf.read_int();
		let _string_ids_size: i32 = buf.read_int();
		let string_ids_off: i32 = buf.read_int();
		let type_ids_size: i32 = buf.read_int();
		let type_ids_off: i32 = buf.read_int();
		let proto_ids_size: i32 = buf.read_int();
		let proto_ids_off: i32 = buf.read_int();
		let field_ids_size: i32 = buf.read_int();
		let field_ids_off: i32 = buf.read_int();
		let method_ids_size: i32 = buf.read_int();
		let method_ids_off: i32 = buf.read_int();
		let class_defs_size: i32 = buf.read_int();
		let class_defs_off: i32 = buf.read_int();
		let _data_size: i32 = buf.read_int();
		let _data_off: i32 = buf.read_int();

		let mut this = DexHeader {
			version,
			class_defs_size,
			class_defs_off,
			string_ids_off,
			type_ids_off,
			type_ids_size,
			field_ids_size,
			field_ids_off,
			proto_ids_size,
			proto_ids_off,
			method_ids_off,
			method_ids_size,
			call_site_off: 0,
			method_handle_off: 0,
		};
		this.read_map_list(buf, map_list_off);
		this
	}

	/// Java `private void readMapList(SectionReader buf, int mapListOff)`.
	fn read_map_list(&mut self, buf: &mut SectionReader, map_list_off: i32) {
		buf.abs_pos(map_list_off);
		let size: i32 = buf.read_int();
		let mut i: i32 = 0;
		while i < size {
			let type_: i32 = buf.read_u_short();
			buf.skip(6);
			let offset: i32 = buf.read_int();

			match type_ {
				0x0007 => {
					self.call_site_off = offset;
				}

				0x0008 => {
					self.method_handle_off = offset;
				}
				_ => {}
			}
			i += 1;
		}
	}

	/// Java `public String getVersion()`.
	pub fn get_version(&self) -> &JStr {
		&self.version
	}

	/// Java `public int getClassDefsSize()`.
	pub fn get_class_defs_size(&self) -> i32 {
		self.class_defs_size
	}

	/// Java `public int getClassDefsOff()`.
	pub fn get_class_defs_off(&self) -> i32 {
		self.class_defs_off
	}

	/// Java `public int getStringIdsOff()`.
	pub fn get_string_ids_off(&self) -> i32 {
		self.string_ids_off
	}

	/// Java `public int getTypeIdsOff()`.
	pub fn get_type_ids_off(&self) -> i32 {
		self.type_ids_off
	}

	/// Java `public int getTypeIdsSize()`.
	pub fn get_type_ids_size(&self) -> i32 {
		self.type_ids_size
	}

	/// Java `public int getFieldIdsSize()`.
	pub fn get_field_ids_size(&self) -> i32 {
		self.field_ids_size
	}

	/// Java `public int getFieldIdsOff()`.
	pub fn get_field_ids_off(&self) -> i32 {
		self.field_ids_off
	}

	/// Java `public int getProtoIdsSize()`.
	pub fn get_proto_ids_size(&self) -> i32 {
		self.proto_ids_size
	}

	/// Java `public int getProtoIdsOff()`.
	pub fn get_proto_ids_off(&self) -> i32 {
		self.proto_ids_off
	}

	/// Java `public int getMethodIdsOff()`.
	pub fn get_method_ids_off(&self) -> i32 {
		self.method_ids_off
	}

	/// Java `public int getMethodIdsSize()`.
	pub fn get_method_ids_size(&self) -> i32 {
		self.method_ids_size
	}

	/// Java `public int getCallSiteOff()`.
	pub fn get_call_site_off(&self) -> i32 {
		self.call_site_off
	}

	/// Java `public int getMethodHandleOff()`.
	pub fn get_method_handle_off(&self) -> i32 {
		self.method_handle_off
	}
}
