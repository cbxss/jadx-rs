// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IFieldRef.java

use jadx_java::java::jstr::JStr;
use jadx_java::java::object::JavaObject;

/// Java `public interface IFieldRef`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` in Java, so Java `==` is
/// object identity); implementors `JadxFieldRef` and `DexFieldData`. Plugin implementors outside
/// the Rust tree are not covered (see `to_jstring` below).
///
/// Representation: `Shared<dyn IFieldRef>` (PORTING.md resolved question 9: identity interface,
/// empty Rust column in TYPES.tsv). The handle is aliased in Java: the same object is held by
/// `FieldRefHandle`, and `EncodedValue` values, `AnnotationGen`, `PrepareForCodeGen` and
/// `UsageInfoVisitor` all test it with `instanceof IFieldRef`, which is the same instance, not a
/// copy. `FieldRefHandle.fieldRef` and the `EncodedValueUtils` port must use this handle; the
/// current `Box<dyn IFieldRef>` in `impl_/field_ref_handle.rs` and the bare `Option<IFieldRef>` in
/// OWNERSHIP.tsv `FieldRefHandle.fieldRef` do not match it yet (owners to reconcile).
///
/// All three members are getters returning `String`, which is an immutable value: they map to an
/// owned `JStr`. No `cx`/`root` is needed. None of the members is overloaded in OVERLOADS.tsv, so
/// each keeps its plain snake_case name.
///
/// Null: the getters return `JStr`, not `Option<JStr>`. Java never produces a null from the
/// getters of an implementor that real code builds, except `JadxFieldRef`'s no-arg constructor
/// (`JadxFieldRef.java:10`), which no Java call site uses (grep of the Java tree). That case
/// panics at the getter, where Java NPEs at the first use of the value. Recorded in
/// `DIVERGENCES.md` (to add). Implementors' `to_jstring` does not go through the getters, so a
/// null field prints `"null"` there, as Java string concatenation does.
/// `JavaObject` supertrait (PORTING.md "Erased values"): a failed `(T) value.getValue()` cast of an
/// `EncodedValue` holding a field ref prints the implementor's class name.
pub trait IFieldRef: JavaObject + Send + Sync {
	/// Java `String getParentClassType()`: declaring class type descriptor.
	fn get_parent_class_type(&self) -> JStr;

	/// Java `String getName()`: field name.
	fn get_name(&self) -> JStr;

	/// Java `String getType()`: field type descriptor.
	fn get_type(&self) -> JStr;

	/// Java `toString()` of the implementor. `IFieldRef.java` declares no `toString`, but the
	/// value is printed into generated output and comments: `EncodedValueUtils` builds
	/// `"FIELD:" + methodHandle.getFieldRef()`, and `FieldRefHandle.toString()` appends the
	/// `IFieldRef` with `+`, both of which dispatch to the implementor's `Object.toString()`. So
	/// the trait exposes it (same as `ICatch::to_jstring` and `ILocalVar::to_jstring`).
	/// `JavaToString` (`ir::context`) is in jadx-core and `jadx-input-api` cannot name it, so this
	/// is a cx-free method.
	///
	/// Implementors' text:
	/// - `JadxFieldRef`: `parentClassType + "->" + name + ":" + type`, a `null` field prints `"null"`.
	/// - `DexFieldData`: `getParentClassType() + "->" + getName() + ":" + getType()`, the same shape.
	///
	/// Plugin implementors outside the Rust tree: Java's default `Object.toString()` prints
	/// `ClassName@hash`, which Rust cannot reproduce; a plugin must print its own text here.
	/// Recorded in `DIVERGENCES.md` (to add).
	fn to_jstring(&self) -> JStr;
}
