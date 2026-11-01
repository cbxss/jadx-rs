// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/IJavaAttributeReader.java

use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public interface IJavaAttributeReader`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementor `StackMapTableReader`, plus the
/// lambdas returned by the `XxxAttr.reader()` factories (covered by the blanket impl below).
///
/// `clsData` is only read (const pool, attributes reader), so it is borrowed `&`; `reader`
/// advances its position, so it is `&mut`. Readers throw only runtime exceptions (unwinds,
/// caught by `AttributesReader`'s `catch (Exception e)`), so no `JResult`.
// JAVA: no implementor ever returns `null` (`AttributesReader.load` stores the result directly),
// so the result is a non-optional `Shared<dyn IJavaAttribute>` (TYPES.tsv identity -> `Shared`).
// (The `return null` at JavaAnnotationsAttr.java:64 / JavaParamAnnsAttr.java:42 are in the static
// `merge(JavaAttrStorage)` methods, not in their `reader()` lambdas, which always allocate.)
// `Send + Sync + 'static` are not supertraits; the static `JavaAttrType` table adds those bounds
// at its use sites (as `LineNumberTableAttr::reader()` does).
pub trait IJavaAttributeReader {
	/// Java `IJavaAttribute read(JavaClassData clsData, DataReader reader)`.
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute>;
}

/// JAVA: `IJavaAttributeReader` is used as a functional interface (`(clsData, reader) -> { .. }` in
/// every `reader()` factory); a lambda implements `read`.
impl<F> IJavaAttributeReader for F
where
	F: Fn(&JavaClassData, &mut DataReader) -> Shared<dyn IJavaAttribute>,
{
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		self(cls_data, reader)
	}
}
