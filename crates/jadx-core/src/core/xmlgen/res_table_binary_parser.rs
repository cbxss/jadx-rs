// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResTableBinaryParser.java

use std::sync::LazyLock;

use crate::api::args::resource_name_source::ResourceNameSource;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::better_name;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use crate::core::xmlgen::common_binary_parser::CommonBinaryParser;
use crate::core::xmlgen::entry::entry_config::EntryConfig;
use crate::core::xmlgen::entry::raw_named_value::RawNamedValue;
use crate::core::xmlgen::entry::raw_value::RawValue;
use crate::core::xmlgen::entry::resource_entry::ResourceEntry;
use crate::core::xmlgen::entry::values_parser::ValuesParser;
use crate::core::xmlgen::i_res_table_parser::IResTableParser;
use crate::core::xmlgen::parser_constants::{
	FLAG_COMPACT, FLAG_COMPLEX, FLAG_OFFSET16, FLAG_SPARSE, NO_ENTRY, RES_NULL_TYPE, RES_STRING_POOL_TYPE,
	RES_TABLE_PACKAGE_TYPE, RES_TABLE_TYPE, RES_TABLE_TYPE_LIBRARY, RES_TABLE_TYPE_OVERLAY,
	RES_TABLE_TYPE_OVERLAY_POLICY, RES_TABLE_TYPE_SPEC_TYPE, RES_TABLE_TYPE_STAGED_ALIAS, RES_TABLE_TYPE_TYPE,
};
use crate::core::xmlgen::parser_stream::ParserStream;
use crate::core::xmlgen::res_container::{self, ResContainer};
use crate::core::xmlgen::res_name_utils;
use crate::core::xmlgen::res_xml_gen::ResXmlGen;
use crate::core::xmlgen::resource_storage::ResourceStorage;
use crate::core::xmlgen::xml_gen_utils;
use crate::ir::Shared;
use crate::java::exceptions::{ILLEGAL_ARGUMENT_EXCEPTION, IO_EXCEPTION};
use crate::java::fmt::long_to_hex_string;
use crate::java::io::{ByteArrayInputStream, InputStream};
use crate::java::util::HashSet;
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaBoxed, JavaThrowable};
use crate::jthrow;

// JAVA: `private static final Logger LOG` — replaced by `tracing::*!` with the same text.

/// Java `private static final class PackageChunk`.
///
/// `typeStrings` / `keyStrings`: OWNERSHIP.tsv gives `BinaryXMLStrings` (non-null), but
/// `parsePackage` (ResTableBinaryParser.java:162/167) passes null when the string pool offset
/// read from the input makes it 0, and every reader dereferences it (resolved question 14b), so
/// the fields are `Option` and the getters unwrap (guide gap: overrides.tsv row needed).
struct PackageChunk {
	id: i32,
	name: JStr,
	type_strings: Option<BinaryXMLStrings>,
	key_strings: Option<BinaryXMLStrings>,
}

impl PackageChunk {
	fn new(
		id: i32,
		name: JStr,
		type_strings: Option<BinaryXMLStrings>,
		key_strings: Option<BinaryXMLStrings>,
	) -> PackageChunk {
		PackageChunk { id, name, type_strings, key_strings }
	}

	pub fn get_id(&self) -> i32 {
		self.id
	}

	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	pub fn get_type_strings(&self) -> &BinaryXMLStrings {
		self.type_strings.as_ref().expect("NPE: PackageChunk.typeStrings")
	}

	/// `_mut` twin: `BinaryXMLStrings.get` updates its cache.
	pub fn get_type_strings_mut(&mut self) -> &mut BinaryXMLStrings {
		self.type_strings.as_mut().expect("NPE: PackageChunk.typeStrings")
	}

	pub fn get_key_strings(&self) -> &BinaryXMLStrings {
		self.key_strings.as_ref().expect("NPE: PackageChunk.keyStrings")
	}

	/// `_mut` twin: `BinaryXMLStrings.get` updates its cache.
	pub fn get_key_strings_mut(&mut self) -> &mut BinaryXMLStrings {
		self.key_strings.as_mut().expect("NPE: PackageChunk.keyStrings")
	}
}

/// Java `public class ResTableBinaryParser extends CommonBinaryParser implements IResTableParser`.
/// TYPES.tsv: scope `value`, equality `identity`.
///
/// `root`: OWNERSHIP.tsv `ResTableBinaryParser.root` = `/*&RootNode param*/`, so it is not stored;
/// every method that reads it takes `root` as a parameter.
pub struct ResTableBinaryParser<'a> {
	/// Java superclass `CommonBinaryParser` (holds `protected ParserStream is`).
	/// Callers hold the parser as `Shared<dyn IResTableParser>`, so in practice `'a = 'static`
	/// (see `decode` for how the borrowed input stream is handled).
	base: CommonBinaryParser<'a>,

	/// No renaming, pattern checking or name generation. Required for res-map.txt building
	use_raw_res_name: bool,

	/// OWNERSHIP.tsv: `Option<ResourceStorage>` (default null).
	res_storage: Option<ResourceStorage>,
	/// OWNERSHIP.tsv: `Option<BinaryXMLStrings>` (default null).
	strings: Option<BinaryXMLStrings>,
	base_file_name: JStr,
}

/// Java `private static final ResourceEntry STUB_ENTRY`. Java mutates it through
/// `setSimpleValue`/`setNamedValues` in `parseEntry`, so it is one shared handle.
static STUB_ENTRY: LazyLock<Shared<ResourceEntry>> = LazyLock::new(|| {
	Shared::new(ResourceEntry::new(
		-1,
		JStr::from("stub"),
		JStr::from("stub"),
		JStr::from("stub"),
		JStr::from(""),
	))
});

impl<'a> ResTableBinaryParser<'a> {
	/// Java `public ResTableBinaryParser(RootNode root)`.
	pub fn new_root_node(root: &RootNode) -> ResTableBinaryParser<'a> {
		ResTableBinaryParser::new_root_node_boolean(root, false)
	}

	/// Java `public ResTableBinaryParser(RootNode root, boolean useRawResNames)`.
	pub fn new_root_node_boolean(root: &RootNode, use_raw_res_names: bool) -> ResTableBinaryParser<'a> {
		// JAVA: this.root = root; — not stored (OWNERSHIP.tsv `/*&RootNode param*/`).
		let _ = root;
		ResTableBinaryParser {
			base: CommonBinaryParser::new(),
			use_raw_res_name: use_raw_res_names,
			res_storage: None,
			strings: None,
			base_file_name: JStr::from(""),
		}
	}

	/// Java field access `is.<method>` (NPE while `is` is null).
	fn is(&mut self) -> &mut ParserStream<'a> {
		self.base.is.as_mut().expect("NullPointerException: CommonBinaryParser.is")
	}

	/// Java field access `resStorage.<method>` (NPE while `resStorage` is null).
	fn res_storage_mut(&mut self) -> &mut ResourceStorage {
		self.res_storage.as_mut().expect("NullPointerException: ResTableBinaryParser.resStorage")
	}

	fn res_storage_ref(&self) -> &ResourceStorage {
		self.res_storage.as_ref().expect("NullPointerException: ResTableBinaryParser.resStorage")
	}

	pub(crate) fn decode_table_chunk(&mut self, root: &mut RootNode) -> JResult<()> {
		self.is().check_int16(RES_TABLE_TYPE, &JStr::from("Not a table chunk"))?;
		self.is().check_int16(0x000c, &JStr::from("Unexpected table header size"))?;
		let size = self.is().read_int32()?;
		let pkg_count = self.is().read_int32()?;

		let mut pkg_num: i32 = 0;
		while self.is().get_pos() < size as i64 {
			let chuck_start = self.is().get_pos();
			let type_ = self.is().read_int16()?;
			let header_size = self.is().read_int16()?;
			let chunk_size = self.is().read_u_int32()?;
			let chunk_end = chuck_start.wrapping_add(chunk_size);
			match type_ {
				RES_NULL_TYPE => {
					// skip
				}

				RES_STRING_POOL_TYPE => {
					self.strings = Some(self.base.parse_string_pool_no_size(chuck_start, chunk_end)?);
				}

				RES_TABLE_PACKAGE_TYPE => {
					self.parse_package(root, chuck_start, header_size, chunk_end)?;
					pkg_num = pkg_num.wrapping_add(1);
				}
				_ => {}
			}
			self.is().skip_to_pos(chunk_end, &JStr::from("Skip to table chunk end"))?;
		}
		if pkg_num != pkg_count {
			tracing::warn!("Unexpected package chunks, read: {}, expected: {}", pkg_num, pkg_count);
		}
		Ok(())
	}

	fn parse_package(
		&mut self,
		root: &mut RootNode,
		pkg_chunk_start: i64,
		header_size: i32,
		pkg_chunk_end: i64,
	) -> JResult<()> {
		if header_size < 0x011c {
			self.base.die(&JStr::from("Package header size too small"))?;
			return Ok(());
		}
		let id = self.is().read_int32()?;
		let name = self.is().read_string16_fixed(128)?;
		let type_strings_offset = pkg_chunk_start.wrapping_add(self.is().read_int32()? as i64);
		let _last_public_type = self.is().read_int32()?;
		let key_strings_offset = pkg_chunk_start.wrapping_add(self.is().read_int32()? as i64);
		let _last_public_key = self.is().read_int32()?;
		if header_size >= 0x0120 {
			let _type_id_offset = self.is().read_int32()?;
		}
		self.is()
			.skip_to_pos(pkg_chunk_start.wrapping_add(header_size as i64), &JStr::from("package header end"))?;

		let mut type_strings: Option<BinaryXMLStrings> = None;
		if type_strings_offset != 0 {
			self.is()
				.skip_to_pos(type_strings_offset, &JStr::from("Expected typeStrings string pool"))?;
			type_strings = Some(self.base.parse_string_pool()?);
		}
		let mut key_strings: Option<BinaryXMLStrings> = None;
		if key_strings_offset != 0 {
			self.is()
				.skip_to_pos(key_strings_offset, &JStr::from("Expected keyStrings string pool"))?;
			key_strings = Some(self.base.parse_string_pool()?);
		}

		let mut pkg = PackageChunk::new(id, name.clone(), type_strings, key_strings);
		self.res_storage_mut().set_app_package(&name);

		while self.is().get_pos() < pkg_chunk_end {
			let chunk_start = self.is().get_pos();
			let type_ = self.is().read_int16()?;
			tracing::trace!("res package chunk start at {} type {}", chunk_start, type_);
			match type_ {
				RES_NULL_TYPE => {
					tracing::info!("Null chunk type encountered at offset {}", chunk_start);
				}
				RES_TABLE_TYPE_TYPE => {
					// 0x0201
					self.parse_type_chunk(root, chunk_start, &mut pkg)?;
				}
				RES_TABLE_TYPE_SPEC_TYPE => {
					// 0x0202
					self.parse_type_spec_chunk(chunk_start)?;
				}
				RES_TABLE_TYPE_LIBRARY => {
					// 0x0203
					self.parse_library_type_chunk(chunk_start)?;
				}
				RES_TABLE_TYPE_OVERLAY => {
					// 0x0204
					self.parse_overlay_type_chunk(chunk_start)?;
				}
				RES_TABLE_TYPE_OVERLAY_POLICY => {
					// 0x0205
					let mut sb = JStrBuilder::new();
					sb.append_str("Encountered unsupported chunk type RES_TABLE_TYPE_OVERLAY_POLICY at offset 0x")
						.append_str(&long_to_hex_string(chunk_start))
						.append_str(" ");
					return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()));
				}
				RES_TABLE_TYPE_STAGED_ALIAS => {
					// 0x0206
					self.parse_staged_alias_chunk(chunk_start)?;
				}
				_ => {
					tracing::warn!("Unknown chunk type {} encountered at offset {}", type_, chunk_start);
				}
			}
		}
		Ok(())
	}

	#[allow(unused_variables)]
	fn parse_type_spec_chunk(&mut self, chunk_start: i64) -> JResult<()> {
		self.is().check_int16(0x0010, &JStr::from("Unexpected type spec header size"))?;
		let chunk_size = self.is().read_int32()?;
		let expected_end_pos = chunk_start.wrapping_add(chunk_size as i64);

		let id = self.is().read_int8()?;
		self.is().skip(3)?;
		let entry_count = self.is().read_int32()?;
		for _i in 0..entry_count {
			let entry_flag = self.is().read_int32()?;
		}
		if self.is().get_pos() != expected_end_pos {
			let mut sb = JStrBuilder::new();
			sb.append_str("Error reading type spec chunk at offset 0x")
				.append_str(&long_to_hex_string(chunk_start));
			return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()));
		}
		Ok(())
	}

	fn parse_library_type_chunk(&mut self, chunk_start: i64) -> JResult<()> {
		tracing::trace!("parsing library type chunk starting at offset {}", chunk_start);
		self.is().check_int16(12, &JStr::from("Unexpected header size"))?;
		let chunk_size = self.is().read_int32()?;
		let expected_end_pos = chunk_start.wrapping_add(chunk_size as i64);
		let count = self.is().read_int32()?;
		for _i in 0..count {
			let package_id = self.is().read_int32()?;
			let package_name = self.is().read_string16_fixed(128)?;
			tracing::info!("Found resource shared library {}, pkgId: {}", package_name, package_id);
			if self.is().get_pos() > expected_end_pos {
				return Err(JavaThrowable::new(&IO_EXCEPTION, "reading after chunk end"));
			}
		}
		if self.is().get_pos() != expected_end_pos {
			let mut sb = JStrBuilder::new();
			sb.append_str("Error reading library chunk at offset 0x")
				.append_str(&long_to_hex_string(chunk_start));
			return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()));
		}
		Ok(())
	}

	/// Parse an <code>ResTable_type</code> (except for the 2 bytes <code>uint16_t</code>
	/// from <code>ResChunk_header</code>).
	///
	/// @see <a href=
	///      "https://github.com/aosp-mirror/platform_frameworks_base/blob/master/libs/androidfw/include/androidfw/ResourceTypes.h"></a>ResourceTypes.h</a>
	fn parse_type_chunk(&mut self, root: &mut RootNode, start: i64, pkg: &mut PackageChunk) -> JResult<()> {
		/* int headerSize = */
		self.is().read_int16()?;
		/* int size = */
		let chunk_size = self.is().read_u_int32()?;
		let chunk_end = start.wrapping_add(chunk_size);
		self.is().mark(chunk_size as i32);

		// The type identifier this chunk is holding. Type IDs start at 1 (corresponding
		// to the value of the type bits in a resource identifier). 0 is invalid.
		let type_id = self.is().read_int8()?;
		let type_name = pkg.get_type_strings_mut().get(type_id.wrapping_sub(1));

		let flags = self.is().read_int8()?;
		let is_sparse = (flags & FLAG_SPARSE) != 0;
		let is_offset16 = (flags & FLAG_OFFSET16) != 0;

		self.is().read_int16()?; // ignore reserved value - should be zero but in some apps it is not zero; see #2402
		let entry_count = self.is().read_int32()?;
		let entries_start = start.wrapping_add(self.is().read_int32()? as i64);

		let config = self.parse_config()?;

		if config.is_invalid {
			tracing::warn!("Invalid config flags detected: {}{}", type_name, config.get_qualifiers());
		}

		// JAVA: new ArrayList<>(entryCount) — throws IllegalArgumentException for a negative capacity
		if entry_count < 0 {
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", entry_count);
		}
		let mut offsets: JList<EntryOffset> = JList::new();
		if is_sparse {
			for _i in 0..entry_count {
				let idx = self.is().read_int16()?;
				let offset = self.is().read_int16()?.wrapping_mul(4); // The offset in ResTable_sparseTypeEntry::offset is stored divided by 4.
				offsets.add(EntryOffset::new(idx, offset));
			}
		} else if is_offset16 {
			for i in 0..entry_count {
				let offset = self.is().read_int16()?;
				if offset != 0xFFFF {
					offsets.add(EntryOffset::new(i, offset.wrapping_mul(4)));
				}
			}
		} else {
			for i in 0..entry_count {
				let offset = self.is().read_int32()?;
				offsets.add(EntryOffset::new(i, offset));
			}
		}
		self.is()
			.skip_to_pos(entries_start, &JStr::from("Failed to skip to entries start"))?;
		let mut ignored_eoc: i32 = 0; // ignored entries because they are located after end of chunk
		// JAVA: new HashSet<>(offsets.size() * 2) — capacity only (never negative: size < 2^30 here)
		let mut processed_indices: HashSet<i32> = HashSet::new();
		for entry_offset in offsets.iter() {
			let offset = entry_offset.get_offset();
			if offset == NO_ENTRY {
				continue;
			}
			let index = entry_offset.get_idx();
			if is_sparse && !processed_indices.add(index) {
				// Sometimes sparse type chunks contain multiple entries with the same index.
				// If we have processed the index once, we assume can ignore other entries with the same index.
				continue;
			}
			let entry_start_offset = entries_start.wrapping_add(offset as i64);
			if entry_start_offset >= chunk_end {
				// Certain resource obfuscated apps like com.facebook.orca have more entries defined
				// than actually fit into the chunk size -> ignore this entry
				ignored_eoc = ignored_eoc.wrapping_add(1);
				// LOG.debug("Pos is after chunk end: {} end {}", entryStartOffset, chunkEnd);
				continue;
			}
			if entry_start_offset < self.is().get_pos() {
				// workaround for issue #2343: if the entryStartOffset is located before our current position
				self.is().reset()?;
			}
			let mut msg = JStrBuilder::new();
			msg.append_str("Expected start of entry ").append_str(&index.to_string());
			self.is().skip_to_pos(entry_start_offset, &msg.build())?;
			self.parse_entry(root, pkg, type_id, index, &config.get_qualifiers())?;
		}
		if ignored_eoc > 0 {
			// invalid = data offset is after the chunk end
			tracing::warn!("{} entries of type {} has been ignored (invalid offset)", ignored_eoc, type_name);
		}
		self.is().skip_to_pos(chunk_end, &JStr::from("End of chunk"))?;
		Ok(())
	}

	fn parse_overlay_type_chunk(&mut self, chunk_start: i64) -> JResult<()> {
		tracing::trace!("parsing overlay type chunk starting at offset {}", chunk_start);
		// read ResTable_overlayable_header
		/* headerSize = */
		self.is().read_int16()?; // usually 1032 bytes
		let chunk_size = self.is().read_int32()?; // e.g. 1056 bytes
		let expected_end_pos = chunk_start.wrapping_add(chunk_size as i64);
		let name = self.is().read_string16_fixed(256)?; // 512 bytes
		let actor = self.is().read_string16_fixed(256)?; // 512 bytes
		tracing::trace!("Overlay header data: name={} actor={}", name, actor);
		// skip: ResTable_overlayable_policy_header + ResTable_ref * x
		self.is().skip_to_pos(expected_end_pos, &JStr::from("overlay chunk end"))?;
		Ok(())
	}

	fn parse_staged_alias_chunk(&mut self, chunk_start: i64) -> JResult<()> {
		// read ResTable_staged_alias_header
		tracing::trace!("parsing staged alias chunk starting at offset {}", chunk_start);
		/* headerSize = */
		self.is().read_int16()?;
		let chunk_size = self.is().read_int32()?;
		let expected_end_pos = chunk_start.wrapping_add(chunk_size as i64);
		let count = self.is().read_int32()?;

		for _i in 0..count {
			// read ResTable_staged_alias_entry
			let staged_res_id = self.is().read_int32()?;
			let finalized_res_id = self.is().read_int32()?;
			tracing::debug!("Staged alias: stagedResId {} finalizedResId {}", staged_res_id, finalized_res_id);
		}
		self.is().skip_to_pos(expected_end_pos, &JStr::from("staged alias chunk end"))?;
		Ok(())
	}

	fn parse_entry(
		&mut self,
		root: &mut RootNode,
		pkg: &mut PackageChunk,
		type_id: i32,
		entry_id: i32,
		config: &JStr,
	) -> JResult<()> {
		let size = self.is().read_int16()?;
		let flags = self.is().read_int16()?;
		let is_complex = (flags & FLAG_COMPLEX) != 0;
		let is_compact = (flags & FLAG_COMPACT) != 0;

		let key = if is_compact { size } else { self.is().read_int32()? };
		if key == -1 {
			return Ok(());
		}

		// resourceID as defined in AOSP make_resid()
		let res_id = (pkg.get_id() << 24) | (type_id << 16) | entry_id;
		let type_name = pkg.get_type_strings_mut().get(type_id.wrapping_sub(1));
		let orig_key_name = pkg.get_key_strings_mut().get(key);

		let new_res_entry = self.build_resource_entry(root, pkg, config, res_id, &type_name, &orig_key_name);
		if is_compact {
			let data_type = flags >> 8;
			let data = self.is().read_int32()?;
			new_res_entry.get().set_simple_value(RawValue::new(data_type, data));
		} else if is_complex || size == 16 {
			let parent_ref = self.is().read_int32()?;
			let count = self.is().read_int32()?;
			new_res_entry.get().set_parent_ref(parent_ref);
			// JAVA: new ArrayList<>(count) — throws IllegalArgumentException for a negative capacity
			if count < 0 {
				jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", count);
			}
			let mut values: Vec<RawNamedValue> = Vec::new();
			for _i in 0..count {
				values.push(self.parse_value_map()?);
			}
			new_res_entry.get().set_named_values(values);
		} else {
			let value = self.parse_value()?;
			new_res_entry.get().set_simple_value(value);
		}
		Ok(())
	}

	fn build_resource_entry(
		&mut self,
		root: &mut RootNode,
		pkg: &PackageChunk,
		config: &JStr,
		res_id: i32,
		type_name: &JStr,
		orig_key_name: &JStr,
	) -> Shared<ResourceEntry> {
		if !root.get_args().get_security().get().is_valid_entry_name(orig_key_name) {
			// malicious entry, ignore it
			// can't return null here, return stub without adding it to storage
			return STUB_ENTRY.clone();
		}

		let mut new_res_entry: Shared<ResourceEntry>;
		if self.use_raw_res_name {
			new_res_entry = Shared::new(ResourceEntry::new(
				res_id,
				pkg.get_name().clone(),
				type_name.clone(),
				orig_key_name.clone(),
				config.clone(),
			));
		} else {
			let mut res_name = self.get_res_name(root, res_id, orig_key_name);
			new_res_entry = Shared::new(ResourceEntry::new(
				res_id,
				pkg.get_name().clone(),
				type_name.clone(),
				res_name.clone(),
				config.clone(),
			));
			let prev_res_entry = {
				let new_entry = new_res_entry.get();
				self.res_storage_ref().search_entry_with_same_name(&new_entry)
			};
			if let Some(prev_res_entry) = prev_res_entry {
				let prev_id = prev_res_entry.get().get_id();
				let new_id = new_res_entry.get().get_id();
				if prev_id == new_id {
					// Check that every resource (identified by its resource ID) is only processed once.
					// We should not get resource entries with an identical id. This check is just for safety purposes,
					// otherwise Jadx can accumulate many GB of RAM as described in issue #2775 because resource names
					// are extended by every rename operation and are getting longer and longer...
					let prev_str = prev_res_entry.get().to_jstring();
					let new_str = new_res_entry.get().to_jstring();
					tracing::error!("ResourceEntries with duplicate resource id found: {} {}", prev_str, new_str);
					res_name = orig_key_name.clone(); // use the original name, not the renamed one
				}
				let copied = new_res_entry.get().copy_with_id(&res_name);
				new_res_entry = Shared::new(copied);

				// rename also previous entry for consistency
				let replace_for_prev_entry = Shared::new(prev_res_entry.get().copy_with_id(&res_name));
				let new_key = new_res_entry.get().get_key_name().clone();
				let replace_key = replace_for_prev_entry.get().get_key_name().clone();
				tracing::trace!("Resource name collision - renamed to {} and {}", new_key, replace_key);
				self.res_storage_mut().replace(&prev_res_entry, replace_for_prev_entry.clone());
				self.res_storage_mut().add_rename_resource_entry(&replace_for_prev_entry);
			}
			// JAVA: Objects.equals — both non-null here
			let key_differs = *orig_key_name != *new_res_entry.get().get_key_name();
			if key_differs {
				self.res_storage_mut().add_rename_resource_entry(&new_res_entry);
			}
		}

		self.res_storage_mut().add(new_res_entry.clone());
		new_res_entry
	}

	fn get_res_name(&mut self, root: &mut RootNode, res_ref: i32, orig_key_name: &JStr) -> JStr {
		if self.use_raw_res_name {
			return orig_key_name.clone();
		}
		let renamed_key = self.res_storage_ref().get_rename(res_ref);
		if let Some(renamed_key) = renamed_key {
			return renamed_key;
		}

		let fld_ref: Option<FieldInfoRef> = root
			.get_const_values()
			.get_global_const_fields()
			.get(&JavaBoxed::Integer(res_ref))
			.cloned();
		let const_field: Option<crate::ir::FieldId> = match fld_ref {
			Some(FieldInfoRef::FieldNode(fld)) => Some(fld),
			_ => None,
		};

		let new_res_name = self.get_new_res_name(root, res_ref, orig_key_name, const_field);
		if *orig_key_name != new_res_name {
			self.res_storage_mut().add_rename_int_string(res_ref, new_res_name.clone());
		}

		if let Some(const_field) = const_field {
			let new_field_name = res_name_utils::convert_to_r_field_name(&new_res_name);
			FieldNode::rename(root, const_field, new_field_name);
			root.arenas.fields[const_field].add_a_flag(AFlag::DONT_RENAME);
		}

		new_res_name
	}

	fn get_new_res_name(
		&self,
		root: &RootNode,
		res_ref: i32,
		orig_key_name: &JStr,
		const_field: Option<crate::ir::FieldId>,
	) -> JStr {
		let mut new_res_name: JStr;
		let use_orig = match const_field {
			None => true,
			Some(fld) => ClassNode::is_synthetic(root, FieldNode::get_top_parent_class(root, fld)),
		};
		if use_orig {
			new_res_name = orig_key_name.clone();
		} else {
			let fld = const_field.expect("checked above");
			let code_name = FieldNode::get_name(root, fld).clone();
			new_res_name = get_better_name(root.get_args().get_resource_name_source(), orig_key_name, &code_name);
		}

		if root.get_args().is_rename_valid() {
			let allow_non_printable = !root.get_args().is_rename_printable();
			// `%08x` on an int formats its two's-complement bits as unsigned hex.
			let postfix = JStr::from(format!("_res_0x{:08x}", res_ref as u32));
			new_res_name = res_name_utils::sanitize_as_resource_name(&new_res_name, &postfix, allow_non_printable);
		}

		new_res_name
	}

	fn parse_value_map(&mut self) -> JResult<RawNamedValue> {
		let name_ref = self.is().read_int32()?;
		let value = self.parse_value()?;
		Ok(RawNamedValue::new(name_ref, value))
	}

	fn parse_value(&mut self) -> JResult<RawValue> {
		self.is().check_int16(8, &JStr::from("value size"))?;
		self.is().check_int8(0, &JStr::from("value res0 not 0"))?;
		let data_type = self.is().read_int8()?;
		let data = self.is().read_int32()?;
		Ok(RawValue::new(data_type, data))
	}

	fn parse_config(&mut self) -> JResult<EntryConfig> {
		let start = self.is().get_pos();
		let size = self.is().read_int32()?;
		if size < 4 {
			return Err(JavaThrowable::new(&IO_EXCEPTION, "Config size < 4"));
		}

		// Android zero fill this structure and only read the data present
		let mut config_data: Vec<i8> = vec![0i8; std::cmp::max(52, size.wrapping_sub(4)) as usize];
		self.is()
			.read_fully_byte_arr_int_int(&mut config_data, 0, size.wrapping_sub(4))?;
		let mut config_is = ParserStream::new(Box::new(ByteArrayInputStream::new(config_data)));

		let mcc = config_is.read_int16()? as i16;
		let mnc = config_is.read_int16()? as i16;

		let l0 = config_is.read_int8()? as i8;
		let l1 = config_is.read_int8()? as i8;
		let language = self.unpack_locale_or_region(l0, l1, b'a' as u16);
		let c0 = config_is.read_int8()? as i8;
		let c1 = config_is.read_int8()? as i8;
		let country = self.unpack_locale_or_region(c0, c1, b'0' as u16);

		let orientation = config_is.read_int8()? as i8;
		let touchscreen = config_is.read_int8()? as i8;
		let density = config_is.read_int16()?;

		let keyboard = config_is.read_int8()? as i8;
		let navigation = config_is.read_int8()? as i8;
		let input_flags = config_is.read_int8()? as i8;
		let grammatical_inflection = config_is.read_int8()? as i8;

		let screen_width = config_is.read_int16()? as i16;
		let screen_height = config_is.read_int16()? as i16;

		let sdk_version = config_is.read_int16()? as i16;
		config_is.read_int16()?; // minorVersion must always be 0

		let screen_layout = config_is.read_int8()? as i8;
		let ui_mode = config_is.read_int8()? as i8;
		let smallest_screen_width_dp = config_is.read_int16()? as i16;
		let screen_width_dp = config_is.read_int16()? as i16;
		let screen_height_dp = config_is.read_int16()? as i16;

		let locale_script: Box<[u16]> =
			read_script_or_variant_char_int_parser_stream(4, &mut config_is)?.as_utf16().into();
		let locale_variant: Box<[u16]> =
			read_script_or_variant_char_int_parser_stream(8, &mut config_is)?.as_utf16().into();

		let screen_layout2 = config_is.read_int8()? as i8;
		let color_mode = config_is.read_int8()? as i8;
		config_is.read_int16()?; // reserved padding

		self.is()
			.check_pos(start.wrapping_add(size as i64), &JStr::from("Config skip trailing bytes"))?;

		Ok(EntryConfig::new(
			mcc,
			mnc,
			language,
			country,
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
			if locale_script.len() == 0 { None } else { Some(locale_script) },
			if locale_variant.len() == 0 { None } else { Some(locale_variant) },
			screen_layout2,
			color_mode,
			false,
			size,
		))
	}

	fn unpack_locale_or_region(&self, in0: i8, in1: i8, base: u16) -> Box<[u16]> {
		// check high bit, if so we have a packed 3 letter code
		if (((in0 as i32) >> 7) & 1) == 1 {
			let first = (in1 as i32) & 0x1F;
			let second = (((in1 as i32) & 0xE0) >> 5).wrapping_add(((in0 as i32) & 0x03) << 3);
			let third = ((in0 as i32) & 0x7C) >> 2;

			// since this function handles languages & regions, we add the value(s) to the base char
			// which is usually 'a' or '0' depending on language or region.
			return Box::new([
				first.wrapping_add(base as i32) as u16,
				second.wrapping_add(base as i32) as u16,
				third.wrapping_add(base as i32) as u16,
			]);
		}
		Box::new([(in0 as i32) as u16, (in1 as i32) as u16])
	}

	#[allow(dead_code)]
	fn read_script_or_variant_char_int(&mut self, length: i32) -> JResult<JStr> {
		read_script_or_variant_char_int_parser_stream(length, self.is())
	}
}

/// Java `private static class EntryOffset`.
struct EntryOffset {
	idx: i32,
	offset: i32,
}

impl EntryOffset {
	fn new(idx: i32, offset: i32) -> EntryOffset {
		EntryOffset { idx, offset }
	}

	pub fn get_idx(&self) -> i32 {
		self.idx
	}

	pub fn get_offset(&self) -> i32 {
		self.offset
	}

	/// Java `toString()`: `StringJoiner(", ", "EntryOffset[", "]")` of `idx=..`, `offset=..`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("EntryOffset")
			.append_str("[")
			.append_str("idx=")
			.append_str(&self.idx.to_string())
			.append_str(", ")
			.append_str("offset=")
			.append_str(&self.offset.to_string())
			.append_str("]");
		sb.build()
	}
}

/// Java `public static String getBetterName(ResourceNameSource nameSource, String resName,
/// String codeName)`.
pub fn get_better_name(name_source: ResourceNameSource, res_name: &JStr, code_name: &JStr) -> JStr {
	match name_source {
		ResourceNameSource::AUTO => better_name::get_better_resource_name(res_name, code_name),
		ResourceNameSource::RESOURCES => res_name.clone(),
		ResourceNameSource::CODE => code_name.clone(),
		// JAVA: default -> throw new JadxRuntimeException("Unexpected ResourceNameSource value: "
		// + nameSource) unreachable — the Rust match covers every ResourceNameSource constant.
		#[allow(unreachable_patterns)]
		_ => jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected ResourceNameSource value: {}", name_source.name()),
	}
}

/// Java `private static String readScriptOrVariantChar(int length, ParserStream ps)`.
fn read_script_or_variant_char_int_parser_stream(length: i32, ps: &mut ParserStream) -> JResult<JStr> {
	let start = ps.get_pos();
	// JAVA: new StringBuilder(16) — capacity only
	let mut sb = JStrBuilder::new();
	for _i in 0..length {
		let ch = ps.read_int8()? as i16;
		if ch == 0 {
			break;
		}
		sb.append_char(ch as u16);
	}
	ps.skip_to_pos(start.wrapping_add(length as i64), &JStr::from("readScriptOrVariantChar"))?;
	Ok(sb.build())
}

impl<'a> IResTableParser for ResTableBinaryParser<'a> {
	/// Java `public void setBaseFileName(String fileName)`.
	fn set_base_file_name(&mut self, file_name: &JStr) {
		self.base_file_name = file_name.clone();
	}

	/// Java `public void decode(InputStream inputStream) throws IOException`.
	// GUIDE GAP: `root` must be `&mut RootNode` (getResName renames `FieldNode`s and adds
	// `AFlag.DONT_RENAME`); i_res_table_parser.rs declares `&RootNode`.
	fn decode(&mut self, root: &mut RootNode, input_stream: &mut dyn InputStream) -> JResult<()> {
		let start: i64 = current_time_millis();
		// JAVA: is = new ParserStream(new BufferedInputStream(inputStream, 32768));
		// `input_stream` is borrowed only for this call (trait signature), but `is` is a field
		// of type `ParserStream<'a>` that outlives it. The stream is drained into memory first
		// (same bytes, same parse), which makes the 32768-byte buffering wrapper unnecessary.
		// DESIGN DECISION (coordinator): option (b), eager read into a ByteArrayInputStream.
		// Callers hold the parser as `Shared<dyn IResTableParser>` (`'static`), so `is` cannot
		// borrow `input_stream`; threading a lifetime through IResTableParser/providers (a) or a
		// scoped decoder (c) would change the shared API for no observable difference: Java
		// reads the whole stream within decode() too and never touches `is` after it returns.
		let data: Vec<i8> = input_stream.read_all_bytes()?;
		self.base.is = Some(ParserStream::new(Box::new(ByteArrayInputStream::new(data))));
		self.res_storage = Some(ResourceStorage::new(root.get_args().get_security().clone()));
		self.decode_table_chunk(root)?;
		self.res_storage_mut().finish();
		if tracing::enabled!(tracing::Level::DEBUG) {
			tracing::debug!(
				"Resource table parsed: size: {}, time: {}ms",
				self.res_storage_ref().size(),
				{
					let now: i64 = current_time_millis();
					now.wrapping_sub(start)
				}
			);
		}
		Ok(())
	}

	/// Java `public ResContainer decodeFiles()`.
	fn decode_files(&self, root: &mut RootNode) -> ResContainer {
		// JAVA: aliases `this.strings`; a clone is equivalent here, since BinaryXMLStrings' only
		// mutable state is the get() memo cache (put() is only used by the XML deobfuscator).
		// `strings` is null when the table has no RES_STRING_POOL chunk (resolved question 14c).
		let mut vp = ValuesParser::new(self.strings.clone(),self.res_storage_ref().get_resources_names());
		let res_storage = self.res_storage_ref();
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

	/// Java `public BinaryXMLStrings getStrings()`. Null when the table has no
	/// RES_STRING_POOL chunk (or `decode` never ran); callers pass it on (resolved question 14c).
	fn get_strings(&self) -> Option<&BinaryXMLStrings> {
		self.strings.as_ref()
	}
}

/// JAVA: `System.currentTimeMillis()`. Shared-core gap (no `java::lang::System`); this private
/// copy stands in until the core provides one (same as cls_set.rs / root_node.rs).
fn current_time_millis() -> i64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map(|d| d.as_millis() as i64)
		.unwrap_or(0)
}
