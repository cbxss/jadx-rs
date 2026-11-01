// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaInnerClsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::inner_classes_attr::InnerClassesAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::inner_cls_info::InnerClsInfo;
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaInnerClsAttr extends InnerClassesAttr implements IJavaAttribute`.
///
/// TYPES.tsv: `pinned-attr`, `AttrRef<JavaInnerClsAttr>`, equality `identity`.
// JAVA: the subclass adds no fields and overrides nothing (`toString`, `getAttrType`,
// `keepLoaded` all come from `InnerClassesAttr`). It reaches jadx-core through
// `IClassData.getAttributes()` and core reads it back with `get::<InnerClassesAttr>(INNER_CLASSES)`,
// a downcast that only succeeds on the exact Rust type. So the subclass is the base struct itself
// (same pattern as `JavaSignatureAttr`), and `implements IJavaAttribute` is a (local-trait,
// foreign-type) impl below. The only observable difference is `getClass().getName()`, which no
// output path for this attribute uses (its text is `InnerClassesAttr.toString()`).
pub type JavaInnerClsAttr = InnerClassesAttr;

impl IJavaAttribute for InnerClassesAttr {}

/// Java `public JavaInnerClsAttr(Map<String, InnerClsInfo> map) { super(map); }`.
// JAVA: an inherent `impl` on a foreign type is not allowed, so the constructor is a free function.
// Map keys are `Option<JStr>` as in the `InnerClassesAttr` port (Java map keys may be null).
pub fn new(map: HashMap<Option<JStr>, InnerClsInfo>) -> JavaInnerClsAttr {
	InnerClassesAttr::new(map)
}

/// Java `public static IJavaAttributeReader reader()`.
// JAVA: the lambda `(clsData, reader) -> { ... }` becomes a stateless struct implementing the
// `IJavaAttributeReader` trait (Java class name `JavaInnerClsAttr$$Lambda`); returned as an opaque
// `impl` type so the caller (`JavaAttrType`) decides how to store it.
pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
	JavaInnerClsAttrReader
}

/// The lambda returned by [`reader`].
struct JavaInnerClsAttrReader;

impl IJavaAttributeReader for JavaInnerClsAttrReader {
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		let len = reader.read_u2();
		let const_pool = cls_data.get_const_pool_reader();
		// JAVA: `new HashMap<>(len)`; the initial capacity affects iteration order, which
		// `java::util::HashMap::with_capacity` reproduces.
		let mut cls_map: HashMap<Option<JStr>, InnerClsInfo> = HashMap::with_capacity(len as usize);
		for _i in 0..len {
			// JAVA: `constPool.getClass(..)` is `@Nullable` and `getUtf8(..)` has a reachable
			// `return null` (index 0), so both are `Option<JStr>` (PORTING.md resolved question 14);
			// `InnerClsInfo` and the map key take `Option` directly. Argument evaluation order is
			// kept: each `readU2()` runs before its const-pool lookup.
			let inner_cls_idx = reader.read_u2();
			let inner_cls: Option<JStr> = const_pool.get_class(inner_cls_idx);
			let outer_cls_idx = reader.read_u2();
			let outer_cls: Option<JStr> = if outer_cls_idx == 0 { None } else { const_pool.get_class(outer_cls_idx) };
			let name_idx = reader.read_u2();
			let name: Option<JStr> = const_pool.get_utf8(name_idx);
			let acc_flags = reader.read_u2();
			// JAVA: `innerCls` is used both as key and as the info's field (shared String
			// reference) -> clone of the `JStr` handle.
			cls_map.insert(inner_cls.clone(), InnerClsInfo::new(inner_cls, outer_cls, name, acc_flags));
		}
		Shared::new(new(cls_map)).upcast(|a| a as _)
	}
}
