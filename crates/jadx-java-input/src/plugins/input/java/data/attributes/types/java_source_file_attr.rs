// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaSourceFileAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaSourceFileAttr extends SourceFileAttr implements IJavaAttribute`.
///
/// TYPES.tsv: `pinned-attr`, `AttrRef<JavaSourceFileAttr>`, equality `identity`.
// JAVA: the subclass adds no fields and overrides nothing (`toString`, `getAttrType`,
// `keepLoaded` all come from `SourceFileAttr`). It reaches jadx-core through
// `IClassData.getAttributes()` (`attributes.get(JavaAttrType.SOURCE_FILE)`), and core reads it
// back with `attribute_storage::from_input_attr` and `get::<SourceFileAttr>(SOURCE_FILE)`
// (ClassNode.checkSourceFilenameAttr, CodeGenUtils, SourceFileRename), downcasts that only
// succeed on the exact Rust type. So the subclass is the base struct itself (same pattern as
// `JavaSignatureAttr` / `JavaInnerClsAttr`), and `implements IJavaAttribute` is a (local-trait,
// foreign-type) impl below. The only observable difference is `getClass().getName()`, which no
// output path for this attribute uses (its text is `SourceFileAttr.toString()`).
pub type JavaSourceFileAttr = SourceFileAttr;

impl IJavaAttribute for SourceFileAttr {}

/// Java `public JavaSourceFileAttr(String fileName) { super(fileName); }`.
// JAVA: an inherent `impl` on a foreign type is not allowed, so the constructor is a free function.
pub fn new(file_name: Option<JStr>) -> JavaSourceFileAttr {
	SourceFileAttr::new(file_name)
}

/// Java `public static IJavaAttributeReader reader()`.
// JAVA: returns the lambda
// `(clsData, reader) -> new JavaSourceFileAttr(clsData.getConstPoolReader().getUtf8(reader.readU2()))`;
// here a capture-free closure implementing `IJavaAttributeReader` (functional interface ->
// blanket impl over `Fn`, as in `LineNumberTableAttr::reader`), so it is `Send + Sync + 'static`
// and can be bound into the static `JavaAttrType` table.
pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
	|cls_data: &JavaClassData, reader: &mut DataReader| -> Shared<dyn IJavaAttribute> {
		// JAVA: argument evaluation order kept: `readU2()` runs before the const-pool lookup.
		let idx = reader.read_u2();
		let file_name = cls_data.get_const_pool_reader().get_utf8(idx);
		Shared::new(new(file_name)).upcast(|a| a as _)
	}
}
