// Ported from jadx-core/src/main/java/jadx/core/xmlgen/IResTableParser.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use crate::core::xmlgen::res_container::ResContainer;
use crate::core::xmlgen::resource_storage::ResourceStorage;
use crate::java::io::InputStream;
use crate::java::{JResult, JStr};

/// Java `public interface IResTableParser`. Open implementors (`ResTableBinaryParser`), so a trait
/// (TYPES.tsv: scope `value`, equality `identity`).
///
/// `root` is not a field of the interface: `ResTableBinaryParser` keeps its `RootNode` as a
/// parameter (`OWNERSHIP.tsv` `ResTableBinaryParser.root` = `/*&RootNode param*/`), so the methods
/// that read it take it here. `decode` only reads it (`root.getArgs()`), `decodeFiles` also calls
/// `root.initManifestAttributes()` (lazy init) and so takes `&mut`.
pub trait IResTableParser {
	/// Java `void decode(InputStream inputStream) throws IOException`
	fn decode(&mut self, root: &RootNode, input_stream: &mut dyn InputStream) -> JResult<()>;

	/// Java `ResContainer decodeFiles()`
	fn decode_files(&self, root: &mut RootNode) -> ResContainer;

	/// Java `ResourceStorage getResStorage()`. Read-only for callers (`RootNode`,
	/// `ManifestAttributes`, `ConvertArscFile`); mutation happens inside the implementor.
	fn get_res_storage(&self) -> &ResourceStorage;

	/// Java `BinaryXMLStrings getStrings()`. Read-only for callers.
	fn get_strings(&self) -> &BinaryXMLStrings;

	/// Java `default void setBaseFileName(String fileName) { // optional }`
	fn set_base_file_name(&mut self, _file_name: &JStr) {
		// optional
	}
}
