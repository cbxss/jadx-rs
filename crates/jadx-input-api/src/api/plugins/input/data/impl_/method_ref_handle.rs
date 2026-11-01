// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/MethodRefHandle.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_field_ref::IFieldRef;
use crate::api::plugins::input::data::i_method_handle::IMethodHandle;
use crate::api::plugins::input::data::i_method_ref::IMethodRef;
use crate::api::plugins::input::data::method_handle_type::MethodHandleType;

/// Java `public class MethodRefHandle implements IMethodHandle`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` or `JavaHash` is derived.
///
/// OWNERSHIP.tsv: `methodRef` is `Option<IMethodRef>` (`@Nullable` getter, `final`); it is held as
/// `Option<Shared<dyn IMethodRef>>` because `IMethodHandle::get_method_ref` returns the aliased
/// reference itself (Java returns the same object). `type` is `MethodHandleType` (`final`).
/// The Java field order is kept.
pub struct MethodRefHandle {
	/// Java field `type`; `type` is a Rust keyword, so it is `type_`.
	type_: MethodHandleType,
	method_ref: Option<Shared<dyn IMethodRef>>,
}

jadx_java::java_object!(MethodRefHandle, "jadx.api.plugins.input.data.impl.MethodRefHandle");

impl MethodRefHandle {
	/// Java `public MethodRefHandle(MethodHandleType type, IMethodRef methodRef)`.
	/// The reference is stored as passed (Java assigns without a null check), so the parameter is
	/// `Option` to match the field's nullable shape in OWNERSHIP.tsv.
	pub fn new(type_: MethodHandleType, method_ref: Option<Shared<dyn IMethodRef>>) -> MethodRefHandle {
		MethodRefHandle { type_, method_ref }
	}
}

impl IMethodHandle for MethodRefHandle {
	/// Java `public MethodHandleType getType()`.
	fn get_type(&self) -> MethodHandleType {
		self.type_
	}

	/// Java `public @Nullable IFieldRef getFieldRef()`: always `null` for method handles.
	fn get_field_ref(&self) -> Option<Shared<dyn IFieldRef>> {
		None
	}

	/// Java `public @Nullable IMethodRef getMethodRef()`.
	fn get_method_ref(&self) -> Option<Shared<dyn IMethodRef>> {
		self.method_ref.clone()
	}

	/// Java `public void load()`: delegates to `methodRef.load()`. A null `methodRef` makes Java
	/// throw `NullPointerException` here.
	fn load(&mut self) {
		self.method_ref
			.as_ref()
			.expect("NullPointerException: methodRef is null in MethodRefHandle.load()")
			.get()
			.load();
	}

	/// Java `@Override public String toString() { return type + ": " + methodRef; }`.
	///
	/// `type` prints through `MethodHandleType::to_jstring` (enum `name()`). A `null` field prints
	/// `"null"`. The `methodRef` part is `String.valueOf(methodRef)`, i.e. the implementor's
	/// `toString()`, dispatched through `IMethodRef::to_jstring` (inherited from `IMethodProto`).
	/// For `DexMethodRef` that is the unloaded form (`Integer.toHexString(uniqId)` while
	/// `name == null`) or the loaded form `parent->name(args)return`, with `Utils.listToStr`
	/// joining the arg types by `", "`. The implementor owns that text, not this type.
	fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.type_.to_jstring()).append_str(": ");
		match &self.method_ref {
			Some(method_ref) => {
				// JAVA: + methodRef -> String.valueOf(methodRef), the dynamic implementor's toString().
				let method_ref_text: JStr = method_ref.get().to_jstring();
				sb.append(&method_ref_text);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

impl fmt::Display for MethodRefHandle {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
