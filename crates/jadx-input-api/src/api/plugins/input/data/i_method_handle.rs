// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IMethodHandle.java

use jadx_java::java::JStr;
use jadx_java::java::object::JavaObject;
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_field_ref::IFieldRef;
use crate::api::plugins::input::data::i_method_ref::IMethodRef;
use crate::api::plugins::input::data::method_handle_type::MethodHandleType;

/// Java `public interface IMethodHandle`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`, empty Rust column, so it is held as
/// `Shared<dyn IMethodHandle>` (PORTING.md resolved question 9). Java `EncodedValue.equals` compares
/// handle values with `Objects.equals`, which is object identity here, so the `EncodedValue` port
/// uses `Shared::ptr_eq`; `CallSite.load()` reaches the handles through the shared values list and
/// calls `load()` via `get()`. Implementors `FieldRefHandle` and `MethodRefHandle`
/// (`jadx.api.plugins.input.data.impl`).
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// `load()` is a mutator (the implementors fill lazily loaded data), so it takes `&mut self`.
/// Callers holding a `Shared<dyn IMethodHandle>` call it through `get()`.
///
/// The two `@Nullable` getters return `Option<Shared<dyn ..>>`: Java returns the aliased
/// `IFieldRef`/`IMethodRef` object itself, and the handle keeps that object, so the getter returns
/// a clone of the handle (`ptr_eq` holds) rather than a borrow. `None` is Java's null for the
/// handle kind that does not apply. A `&mut` twin is not needed: mutation of the referenced object
/// goes through `get()` on the returned handle (`EncodedValueUtils` `methodRef.load()`,
/// `MethodInfo.fromRef` calling `load()`).
///
/// `to_jstring` is Java's `toString()` of the implementors (`FieldRefHandle`: `type + ": " +
/// fieldRef`, `MethodRefHandle`: `type + ": " + methodRef`). Java declares no `toString` on the
/// interface, but the text reaches output through `EncodedValue.toString` (the `Object value`
/// branch in `InsnGen` fallback mode), so the trait exposes it. cx-free: the implementors' text
/// reads only getters.
/// Supertrait `JavaObject` per PORTING.md "Identity hash and class names" (erased values, rule 17a
/// pattern as in `IJadxAttribute`): `AnnotationGen.java:194` prints `value.getClass()` of an
/// `EncodedValue` holding this object, so the concrete Java class name must be reachable. Each
/// implementor writes its own `java_object!` line.
pub trait IMethodHandle: JavaObject + Send + Sync {
	/// Java `MethodHandleType getType()`: kind of this method handle.
	fn get_type(&self) -> MethodHandleType;

	/// Java `@Nullable IFieldRef getFieldRef()`: field reference, or `None` for method handles.
	fn get_field_ref(&self) -> Option<Shared<dyn IFieldRef>>;

	/// Java `@Nullable IMethodRef getMethodRef()`: method reference, or `None` for field handles.
	fn get_method_ref(&self) -> Option<Shared<dyn IMethodRef>>;

	/// Java `void load()`: lazy loading of the handle's referenced data.
	fn load(&mut self);

	/// Java `String toString()` of the implementor: `type + ": " + ref`.
	fn to_jstring(&self) -> JStr;
}
