// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/JadxAttrType.java

use std::sync::LazyLock;

use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;

// Java `public final class JadxAttrType<T extends IJadxAttribute> implements IJadxAttrType<T>`.
//
// No Rust type of its own: TYPES.tsv maps `JadxAttrType` to `AttrTypeKey` (PORTING.md rule 9).
// The class has no instance fields and its only constructor is private and used only by `bind()`,
// so a `JadxAttrType<T>` value is exactly an `AttrTypeKey` identity. The type parameter `T` is
// erased; it is carried by the static type at the use site (`AType<T>`, `AttrList<T>`).
//
// Each constant below is a `LazyLock<AttrTypeKey>` (PORTING.md rule 9). Java initializes the
// constants eagerly in declaration order; here each is initialized on first use. Only identity
// matters (`AttrTypeKey` equality is identity), so the id values differ from Java but every
// constant stays distinct and stable.

// class, method, field
/// Java `public static final JadxAttrType<AnnotationsAttr> ANNOTATION_LIST = bind();`
pub static ANNOTATION_LIST: LazyLock<AttrTypeKey> = LazyLock::new(bind);
/// Java `public static final JadxAttrType<SignatureAttr> SIGNATURE = bind();`
pub static SIGNATURE: LazyLock<AttrTypeKey> = LazyLock::new(bind);

// class
/// Java `public static final JadxAttrType<SourceFileAttr> SOURCE_FILE = bind();`
pub static SOURCE_FILE: LazyLock<AttrTypeKey> = LazyLock::new(bind);
/// Java `public static final JadxAttrType<InnerClassesAttr> INNER_CLASSES = bind();`
pub static INNER_CLASSES: LazyLock<AttrTypeKey> = LazyLock::new(bind);
/// Java `public static final JadxAttrType<AnnotationDefaultClassAttr> ANNOTATION_DEFAULT_CLASS = bind(); // dex specific`
pub static ANNOTATION_DEFAULT_CLASS: LazyLock<AttrTypeKey> = LazyLock::new(bind); // dex specific

// field
/// Java `public static final JadxAttrType<EncodedValue> CONSTANT_VALUE = bind();`
pub static CONSTANT_VALUE: LazyLock<AttrTypeKey> = LazyLock::new(bind);

// method
/// Java `public static final JadxAttrType<AnnotationMethodParamsAttr> ANNOTATION_MTH_PARAMETERS = bind();`
pub static ANNOTATION_MTH_PARAMETERS: LazyLock<AttrTypeKey> = LazyLock::new(bind);
/// Java `public static final JadxAttrType<AnnotationDefaultAttr> ANNOTATION_DEFAULT = bind();`
pub static ANNOTATION_DEFAULT: LazyLock<AttrTypeKey> = LazyLock::new(bind);
/// Java `public static final JadxAttrType<ExceptionsAttr> EXCEPTIONS = bind();`
pub static EXCEPTIONS: LazyLock<AttrTypeKey> = LazyLock::new(bind);
/// Java `public static final JadxAttrType<MethodParametersAttr> METHOD_PARAMETERS = bind();`
pub static METHOD_PARAMETERS: LazyLock<AttrTypeKey> = LazyLock::new(bind);

/// Java `private static <T extends IJadxAttribute> JadxAttrType<T> bind() { return new JadxAttrType<>(); }`
///
/// Java's private no-arg constructor `JadxAttrType() {}` has an empty body, so it is folded into
/// this function: a fresh identity per call (`AttrTypeKey::new()`).
fn bind() -> AttrTypeKey {
	AttrTypeKey::new()
}
