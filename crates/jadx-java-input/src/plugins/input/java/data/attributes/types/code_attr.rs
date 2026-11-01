// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/CodeAttr.java

use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class CodeAttr implements IJavaAttribute`.
///
/// TYPES.tsv: kind `value`, equality `identity` (no `PartialEq` derive).
/// OWNERSHIP.tsv: `offset: int` (final) -> `i32`.
#[derive(Debug)]
pub struct CodeAttr {
	offset: i32,
}

impl CodeAttr {
	/// Java `public CodeAttr(int offset)`.
	pub fn new(offset: i32) -> Self {
		Self { offset }
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset
	}
}

impl IJavaAttribute for CodeAttr {}

/// Java `public static IJavaAttributeReader reader()`.
// JAVA: static method -> free function; the returned lambda is the stateless `CodeAttrReader`
// below. `Send + Sync + 'static` are added for the static `JavaAttrType` table (see
// i_java_attribute_reader.rs), which wraps the reader at its use site.
pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
	CodeAttrReader
}

/// Java lambda `(clsData, reader) -> new CodeAttr(reader.getOffset())` from `reader()`.
struct CodeAttrReader;

impl IJavaAttributeReader for CodeAttrReader {
	fn read(&self, _cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		Shared::new(CodeAttr::new(reader.get_offset())).upcast(|a| a as _)
	}
}
