// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaSignatureAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::signature_attr::SignatureAttr;
use jadx_java::java::JStr;
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaSignatureAttr extends SignatureAttr implements IJavaAttribute`:
/// adds nothing to the superclass.
pub struct JavaSignatureAttr;

impl JavaSignatureAttr {
	/// Java `public JavaSignatureAttr(String signature)`.
	pub fn new(signature: JStr) -> AttrRef<SignatureAttr> {
		AttrRef::new(SignatureAttr::new(signature))
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		let signature = cls_data.get_const_pool_reader().get_utf8(reader.read_u2()).expect("NPE: signature");
		IJavaAttribute::JavaSignatureAttr(JavaSignatureAttr::new(signature))
	})
}
