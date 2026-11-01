// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaMethodParametersAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::method_parameters_attr::{Info, MethodParametersAttr};
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaMethodParametersAttr extends MethodParametersAttr implements IJavaAttribute`.
///
/// TYPES.tsv: `pinned-attr`, `AttrRef<JavaMethodParametersAttr>`, equality `identity`.
// JAVA: the subclass adds no fields and overrides nothing (`toString`, `getAttrType`, `keepLoaded`
// all come from `MethodParametersAttr`). jadx-core reads it back with
// `get::<MethodParametersAttr>(METHOD_PARAMETERS)`, a downcast that only succeeds on the exact Rust
// type, so (as for `JavaSignatureAttr`) the subclass is the base struct itself and the
// `implements IJavaAttribute` part is a (local-trait, foreign-type) impl below. The only observable
// difference is `getClass().getName()`, which no output path for this attribute uses.
pub type JavaMethodParametersAttr = MethodParametersAttr;

impl IJavaAttribute for MethodParametersAttr {}

/// Java `public JavaMethodParametersAttr(List<Info> list) { super(list); }`.
// JAVA: an inherent `impl` on a foreign type is not allowed, so the constructor is a free function.
pub fn new(list: Vec<Info>) -> JavaMethodParametersAttr {
	MethodParametersAttr::new(list)
}

/// Java `public static IJavaAttributeReader reader()`.
// JAVA: the lambda `(clsData, reader) -> { .. }` becomes a stateless struct implementing the
// `IJavaAttributeReader` trait (Java class name `JavaMethodParametersAttr$$Lambda`); the caller
// (`JavaAttrType`) boxes/stores it as it needs, so it is returned by value as an opaque implementor.
pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
	JavaMethodParametersAttrReader
}

/// The lambda returned by [`reader`].
struct JavaMethodParametersAttrReader;

impl IJavaAttributeReader for JavaMethodParametersAttrReader {
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		let const_pool = cls_data.get_const_pool_reader();
		let count = reader.read_u1();
		// JAVA: `new ArrayList<>(count)`: `count` comes from readU1, so it is in 0..=0xFF.
		let mut params: Vec<Info> = Vec::with_capacity(count as usize);
		for _i in 0..count {
			// JAVA: `ConstPoolReader.getUtf8` returns null for index 0 (a nameless parameter), which
			// matches `Info.name: Option<JStr>` (OWNERSHIP.tsv `@Nullable`).
			let name = const_pool.get_utf8(reader.read_u2());
			let access_flags = reader.read_u2();
			params.push(Info::new(access_flags, name));
		}
		Shared::new(new(params)).upcast(|a| a as _)
	}
}
