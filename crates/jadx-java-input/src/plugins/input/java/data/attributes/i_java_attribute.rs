// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/IJavaAttribute.java

/// Java `public interface IJavaAttribute {}`: marker interface for parsed class-file attributes.
///
/// TYPES.tsv: equality `identity`, empty Rust column, open implementors (`CodeAttr`,
/// `LineNumberTableAttr`, `JavaAnnotationsAttr`, ...), so values are `Shared<dyn IJavaAttribute>`
/// (PORTING.md rule 9).
// JAVA: `JavaAttrStorage.get` does the unchecked cast `(A) map[type.getId()]`; the `Any` supertrait
// lets that become `Shared::downcast::<A>(..)` (PORTING.md rule 10).
// `Send + Sync`: attribute storage lives in JavaFieldData/JavaMethodData/JavaClassData, which
// implement IFieldRef/IMethodData/IClassData (those require Send + Sync), like Java's unrestricted
// cross-thread sharing of these objects.
pub trait IJavaAttribute: std::any::Any + Send + Sync {}
