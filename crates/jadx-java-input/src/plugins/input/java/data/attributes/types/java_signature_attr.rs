// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaSignatureAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::signature_attr::SignatureAttr;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaSignatureAttr extends SignatureAttr implements IJavaAttribute`.
///
/// TYPES.tsv: `pinned-attr`, `AttrRef<JavaSignatureAttr>`, equality `identity`.
// JAVA: the subclass adds no fields and overrides nothing (`toString`, `getAttrType`,
// `keepLoaded` all come from `SignatureAttr`). It is handed to jadx-core through
// `IClassData/IFieldData/IMethodData.getAttributes()` (`Utils.addToList(list,
// attributes.get(JavaAttrType.SIGNATURE))`), and core reads it back with
// `get::<SignatureAttr>(SIGNATURE)`, a downcast that only succeeds on the exact Rust type. So the
// subclass is the base struct itself: `JavaSignatureAttr` = `SignatureAttr`, and the
// `implements IJavaAttribute` part is a (local-trait, foreign-type) impl below. The only
// observable difference is `getClass().getName()`, which no output path for this attribute uses
// (its text is `SignatureAttr.toString()`).
pub type JavaSignatureAttr = SignatureAttr;

impl IJavaAttribute for SignatureAttr {}

/// Java `public JavaSignatureAttr(String signature) { super(signature); }`.
// JAVA: an inherent `impl` on a foreign type is not allowed, so the constructor is a free function.
pub fn new(signature: JStr) -> JavaSignatureAttr {
	SignatureAttr::new(signature)
}

/// Java `public static IJavaAttributeReader reader()`.
// JAVA: the lambda `(clsData, reader) -> new JavaSignatureAttr(...)` becomes a stateless struct
// implementing the `IJavaAttributeReader` trait (Java class name `JavaSignatureAttr$$Lambda`);
// the caller (`JavaAttrType`) decides how to store it.
pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
	JavaSignatureAttrReader
}

/// The lambda returned by [`reader`].
struct JavaSignatureAttrReader;

impl IJavaAttributeReader for JavaSignatureAttrReader {
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		// JAVA: `clsData.getConstPoolReader().getUtf8(reader.readU2())`; the getter is pure, so
		// reading the index first is equivalent.
		let idx = reader.read_u2();
		// JAVA: `ConstPoolReader.getUtf8(0)` returns null, and Java would build a `SignatureAttr`
		// with a null `signature` without throwing. OWNERSHIP.tsv SignatureAttr.signature is
		// non-null, so that case is a table conflict -> panic.
		let signature: JStr = cls_data.get_const_pool_reader().get_utf8(idx).expect(
			"JavaSignatureAttr: Signature utf8 index 0 (null signature; OWNERSHIP.tsv SignatureAttr.signature non-null)",
		);
		Shared::new(new(signature)).upcast(|a| a as _)
	}
}
