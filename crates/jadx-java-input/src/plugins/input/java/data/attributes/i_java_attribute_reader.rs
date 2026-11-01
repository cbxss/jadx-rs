// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/IJavaAttributeReader.java

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public interface IJavaAttributeReader`.
///
/// `read` returns `IJavaAttribute` (nullable in Java: the caller checks `attrValue != null`).
pub trait IJavaAttributeReader: Send + Sync {
	fn read(&self, cls_data: &JavaClassData, reader: &DataReader) -> Option<IJavaAttribute>;
}

/// Java lambdas `(clsData, reader) -> new XAttr(..)` (never null).
impl<F> IJavaAttributeReader for F
where
	F: Fn(&JavaClassData, &DataReader) -> IJavaAttribute + Send + Sync,
{
	fn read(&self, cls_data: &JavaClassData, reader: &DataReader) -> Option<IJavaAttribute> {
		Some(self(cls_data, reader))
	}
}
