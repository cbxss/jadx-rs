// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/ConstValueAttr.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class ConstValueAttr implements IJavaAttribute`.
///
/// TYPES.tsv: kind `value`, equality `identity` (no `PartialEq` derive).
/// OWNERSHIP.tsv: `value: EncodedValue` (final) -> `EncodedValue`.
pub struct ConstValueAttr {
	value: EncodedValue,
}

impl ConstValueAttr {
	pub fn new(value: EncodedValue) -> Self {
		Self { value }
	}

	/// Java `public EncodedValue getValue()`.
	// JAVA: returns the shared reference; callers needing an owned value (JavaFieldData adds it to
	// the attributes list) clone it (`EncodedValue: Clone`).
	pub fn get_value(&self) -> &EncodedValue {
		&self.value
	}

	/// Java `public static IJavaAttributeReader reader()`.
	// JAVA: the returned lambda `(clsData, reader) -> new ConstValueAttr(...)` is a stateless
	// implementation of the functional interface; here the unit struct `ConstValueAttrReader`.
	pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
		ConstValueAttrReader
	}
}

impl IJavaAttribute for ConstValueAttr {}

/// The lambda returned by Java `ConstValueAttr.reader()` (`ConstValueAttr$$Lambda`).
struct ConstValueAttrReader;

impl IJavaAttributeReader for ConstValueAttrReader {
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		// JAVA: `clsData.getConstPoolReader().readAsEncodedValue(reader.readU2())`; the
		// `int` index from `readU2()` is evaluated first, as in Java argument order.
		let idx = reader.read_u2();
		let value = cls_data.get_const_pool_reader().read_as_encoded_value(idx);
		Shared::new(ConstValueAttr::new(value)).upcast(|a| a as _)
	}
}
