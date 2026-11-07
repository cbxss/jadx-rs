// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IMethodProto.java

use jadx_java::java::JStr;
use jadx_java::java::object::JavaObject;

/// Java `public interface IMethodProto`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity|java`. In-scope implementors: `DexMethodProto`
/// (`jadx.plugins.input.dex.sections.DexMethodProto`, which overrides `equals`/`hashCode`/
/// `toString`) and `DexMethodRef` (through `IMethodRef`). Out of the Rust scope:
/// `JavaMethodProto` (`jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/
/// JavaMethodProto.java`, used by the Java input's `JavaInsnData` and `InvokeDecoder`), which
/// overrides only `toString`.
///
/// No fields and no constants. The two getters: `String getReturnType()` maps to an owned
/// immutable `Option<JStr>` (nullable, see the method); `List<String> getArgTypes()` returns the implementor's internal list (a live
/// view, e.g. `DexMethodProto.argTypes`), so it maps to `&[JStr]` (PORTING.md "Lists returned by
/// getters"). The `Object` methods the Java code calls through this interface (`equals`,
/// `hashCode`, `toString`, see `InvokePolymorphicNode.isSame` / `toString`) are virtual dispatch on
/// the dynamic type, so they are trait methods: each implementor supplies the Java override, or
/// identity behaviour where Java does not override. Neither member is overloaded in OVERLOADS.tsv,
/// so each keeps its plain snake_case name. No `cx`/`root` is needed: these are input-API data
/// accessors.
///
/// Protos are immutable once built (`DexMethodProto`'s fields are final; `JavaMethodProto`'s
/// setters run only while decoding), so `clone_box` gives a copy that is observably equal to Java's
/// shared reference.
/// Supertrait `JavaObject` per PORTING.md "Identity hash and class names" (erased values, rule 17a
/// pattern as in `IJadxAttribute`): `AnnotationGen.java:194` prints `value.getClass()` of an
/// `EncodedValue` holding this object, so the concrete Java class name must be reachable. Each
/// implementor writes its own `java_object!` line.
pub trait IMethodProto: JavaObject + Send + Sync {
	/// Java `String getReturnType()`: return type descriptor. Nullable: a dex proto whose
	/// `return_type_idx` is NO_INDEX has a null return type (`SectionReader.getMethodProto`), and
	/// an unloaded method ref has none yet.
	fn get_return_type(&self) -> Option<JStr>;

	/// Java `List<String> getArgTypes()`: argument type descriptors, in declaration order.
	fn get_arg_types(&self) -> &[JStr];

	/// Java `boolean equals(Object other)` as dispatched on the dynamic type (for example
	/// `proto.equals(other.proto)` in `InvokePolymorphicNode.isSame`). `other` is `Object`, so
	/// `None` gives `instanceof` false. Implementors without an `equals` override use identity.
	fn java_equals(&self, other: Option<&dyn IMethodProto>) -> bool;

	/// Java `int hashCode()` as dispatched on the dynamic type. Implementors without a `hashCode`
	/// override use the identity hash stand-in.
	fn java_hash(&self) -> i32;

	/// Java `String toString()` as dispatched on the dynamic type. Its text reaches output through
	/// `InvokePolymorphicNode.toString` (` proto: ...`).
	fn to_jstring(&self) -> JStr;

	/// Rust-only: the copy Java's `copy()` gets by sharing the same proto reference. Valid because
	/// protos are immutable once built (see the trait doc).
	fn clone_box(&self) -> Box<dyn IMethodProto>;
}
