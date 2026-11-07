// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IMethodRef.java

use jadx_java::java::JStr;
use jadx_java::java::object::JavaObject;

use crate::api::plugins::input::data::i_method_proto::IMethodProto;
use crate::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;

/// Java `public interface IMethodRef extends IMethodProto, ICustomPayload`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// `extends` maps to supertraits. TYPES.tsv: scope `value`, equality `identity`; implementors
/// `DexMethodRef` (`jadx.plugins.input.dex.sections.DexMethodRef`) and `JavaMethodRef`
/// (`jadx.plugins.input.java.data.JavaMethodRef`). The other Java implementor (`CachedMethodRef`)
/// is outside the Rust scope listed in TYPES.tsv.
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// `load()` is a mutator: `DexMethodRef.load()` fills the lazily loaded name, class type and
/// prototype fields, so it takes `&mut self`.
///
/// Load precondition: in Java, `DexMethodRef` returns null from `getName()`,
/// `getParentClassType()`, `getReturnType()` and `getArgTypes()` until `load()` runs (and again
/// after `reset()`). The Rust getters return owned or borrowed non-optional values, so the
/// implementor treats the unloaded state as the Java NPE (`expect("NPE: ...")`); the exception is
/// `IMethodProto::get_return_type`, which is nullable (a NO_INDEX dex return type). Every Java caller
/// loads first: `CallSite.load()` before `CustomLambdaCall`/`CustomStringConcat` read the handle's
/// ref, `MethodInfo.fromRef` calls `load()` before its getters, `EncodedValueUtils` and
/// `MethodRefHandle.load()` load before use.
///
/// `to_jstring` is not declared here: it is inherited from `IMethodProto` (the dynamic-dispatch
/// `toString()`). The implementor's `to_jstring` carries `DexMethodRef.toString()`, including its
/// unloaded branch (`name == null` -> `Integer.toHexString(uniqId)`).
///
/// Equality: `IMethodRef` has identity equality, which lives in the implementors (neither
/// `DexMethodRef` nor `JavaMethodRef` overrides `equals`/`hashCode`). No in-scope caller keys on `IMethodRef`
/// (`UsageFileAdapter` is jadx-gui, out of scope).
/// Supertrait `JavaObject` per PORTING.md "Identity hash and class names" (erased values, rule 17a
/// pattern as in `IJadxAttribute`): `AnnotationGen.java:194` prints `value.getClass()` of an
/// `EncodedValue` holding this object, so the concrete Java class name must be reachable. Each
/// implementor writes its own `java_object!` line.
pub trait IMethodRef: JavaObject + IMethodProto + ICustomPayload + Send + Sync {
	/// Java `int getUniqId()`: method unique id (used for caching).
	///
	/// Returns 0 if a good unique identifier cannot be calculated (caching disabled).
	fn get_uniq_id(&self) -> i32;

	/// Java `void load()`: lazy loading for method info. Until `load()` is called, only
	/// `get_uniq_id()` may be used.
	fn load(&mut self);

	/// Java `String getParentClassType()`: declaring class type descriptor.
	///
	/// Valid only after `load()`; Java returns null before it (see the trait doc). The
	/// implementor panics with the NPE text on an unloaded ref.
	fn get_parent_class_type(&self) -> JStr;

	/// Java `String getName()`: method name.
	///
	/// Valid only after `load()`; Java returns null before it (see the trait doc). The
	/// implementor panics with the NPE text on an unloaded ref.
	fn get_name(&self) -> JStr;
}
