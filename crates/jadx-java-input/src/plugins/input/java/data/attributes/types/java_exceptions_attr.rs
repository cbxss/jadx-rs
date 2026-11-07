// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaExceptionsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::exceptions_attr::ExceptionsAttr;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaExceptionsAttr extends ExceptionsAttr implements IJavaAttribute`.
///
/// TYPES.tsv: kind `pinned-attr`, Rust `AttrRef<JavaExceptionsAttr>`, equality `identity`.
// JAVA: the subclass adds no fields and overrides nothing, and jadx-core reads the object back as
// the superclass (`ExceptionsAttr exceptionsAttr = get(JadxAttrType.EXCEPTIONS)` in MethodNode /
// MethodThrowsVisitor, a `Shared::downcast::<ExceptionsAttr>` checked against the allocation's
// concrete type; core's `input_attrs!` list also only knows `ExceptionsAttr`). A separate wrapper
// struct would make that downcast fail, so the subclass is the superclass type itself: one
// allocation of `ExceptionsAttr` that is viewed as `dyn IJavaAttribute` in `JavaAttrStorage` and,
// after `downcast::<JavaExceptionsAttr>` + `upcast`, as `dyn IJadxAttribute` in
// `JavaMethodData.getAttributes()` (same object, `ptr_eq` holds, as in Java). Only observable
// difference: `getClass().getName()` reports `...types.ExceptionsAttr` (never used for this class:
// `toString` is overridden by `ExceptionsAttr`).
pub type JavaExceptionsAttr = ExceptionsAttr;

// JAVA: `implements IJavaAttribute` (marker interface, no methods). Allowed here by the orphan rule
// because `IJavaAttribute` is local to this crate.
impl IJavaAttribute for ExceptionsAttr {}

/// Java `public JavaExceptionsAttr(List<String> list) { super(list); }`.
// JAVA: an inherent impl on the foreign `ExceptionsAttr` is not allowed, so the constructor and the
// static `reader()` are free functions of this module (`java_exceptions_attr::new(..)`,
// `java_exceptions_attr::reader()`).
pub fn new(list: Vec<Option<JStr>>) -> JavaExceptionsAttr {
	ExceptionsAttr::new(list)
}

/// Java `public static IJavaAttributeReader reader()`.
// JAVA: returns a fresh non-capturing lambda per call; here a fresh value of the unit struct
// below, returned by value as an opaque `impl IJavaAttributeReader`. The caller (the attribute
// reader registry) decides how to store it (e.g. boxing or wrapping in `Shared<dyn ..>` as it does
// for the other open implementors such as lambdas and `StackMapTableReader`).
pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
	JavaExceptionsAttrReader
}

/// Java lambda `(clsData, reader) -> new JavaExceptionsAttr(reader.readClassesList(clsData.getConstPoolReader()))`
/// (`JavaExceptionsAttr$$Lambda`).
struct JavaExceptionsAttrReader;

impl IJavaAttributeReader for JavaExceptionsAttrReader {
	/// Java `IJavaAttribute read(JavaClassData clsData, DataReader reader)`.
	fn read(&self, cls_data: &JavaClassData, reader: &mut DataReader) -> Shared<dyn IJavaAttribute> {
		// JAVA: `readClassesList` returns `Collections.emptyList()` for length 0 and an `ArrayList`
		// otherwise (a `JList<JStr>` here, the empty one with the immutable kind). OWNERSHIP.tsv gives
		// `ExceptionsAttr.list` as `Vec<Option<JStr>>` (all `Some` here), so the `JList` is turned into that `Vec`; dropping the
		// immutable-empty kind is safe because `ExceptionsAttr` only ever reads the list.
		let list = reader.read_classes_list(cls_data.get_const_pool_reader()).into_items().into_iter().map(Some).collect();
		Shared::new(new(list)).upcast(|a| a as _)
	}
}
