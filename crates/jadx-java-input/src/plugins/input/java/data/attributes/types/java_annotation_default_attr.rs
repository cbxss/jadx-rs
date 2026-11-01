// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaAnnotationDefaultAttr.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_attr::AnnotationDefaultAttr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::encoded_value_reader::EncodedValueReader;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaAnnotationDefaultAttr extends AnnotationDefaultAttr implements IJavaAttribute`.
///
/// TYPES.tsv: `pinned-attr`, `AttrRef<JavaAnnotationDefaultAttr>`, equality `identity`.
// JAVA: the subclass adds no fields and overrides nothing (`toString`, `getAttrType`, `keepLoaded`
// all come from `AnnotationDefaultAttr`). jadx-core reads it back as the superclass
// (`get(JadxAttrType.ANNOTATION_DEFAULT)` -> `AnnotationDefaultAttr`), a downcast that only
// succeeds on the exact Rust type, so (as for `JavaSignatureAttr`) the subclass is the base struct
// itself and the `implements IJavaAttribute` part is a (local-trait, foreign-type) impl below. The
// only observable difference is `getClass().getName()`, which no output path for this attribute
// uses (its text is `AnnotationDefaultAttr.toString()`).
pub type JavaAnnotationDefaultAttr = AnnotationDefaultAttr;

impl IJavaAttribute for AnnotationDefaultAttr {}

/// Java `public JavaAnnotationDefaultAttr(EncodedValue value) { super(value); }`.
// JAVA: an inherent `impl` on a foreign type is not allowed, so the constructor and the static
// methods are free functions of this module.
pub fn new(value: EncodedValue) -> JavaAnnotationDefaultAttr {
	AnnotationDefaultAttr::new(value)
}

/// Java `public static IJavaAttributeReader reader()`.
// JAVA: the lambda `(clsData, reader) -> new JavaAnnotationDefaultAttr(...)` becomes a stateless
// struct implementing the `IJavaAttributeReader` trait (Java class name
// `JavaAnnotationDefaultAttr$$Lambda`). `Send + Sync + 'static` are added for the static
// `JavaAttrType` table (see i_java_attribute_reader.rs), which boxes the reader at its use site.
pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
	JavaAnnotationDefaultAttrReader
}

/// The lambda returned by [`reader`].
struct JavaAnnotationDefaultAttrReader;

impl IJavaAttributeReader for JavaAnnotationDefaultAttrReader {
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		let value = EncodedValueReader::read(cls_data, reader);
		Shared::new(new(value)).upcast(|a| a as _)
	}
}

/// Java `public static AnnotationDefaultAttr convert(JavaAttrStorage attributes)`.
// JAVA: `JavaAttrStorage.get` is `@Nullable` -> `Option`; the result is the same object stored in
// the storage (identity kept through `Shared`). `JavaAttrType.ANNOTATION_DEFAULT` is a non-const
// `static final` -> module-level `LazyLock` static, dereferenced explicitly so the generic `A` of
// `get` is inferred from the concrete `JavaAttrType<JavaAnnotationDefaultAttr>`.
pub fn convert(attributes: &JavaAttrStorage) -> Option<Shared<AnnotationDefaultAttr>> {
	attributes.get(&*java_attr_type::ANNOTATION_DEFAULT)
}
