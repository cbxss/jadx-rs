// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/FieldRefHandle.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::i_field_ref::IFieldRef;
use crate::api::plugins::input::data::i_method_handle::IMethodHandle;
use crate::api::plugins::input::data::i_method_ref::IMethodRef;
use crate::api::plugins::input::data::method_handle_type::MethodHandleType;

/// Java `public class FieldRefHandle implements IMethodHandle`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` or `JavaHash` is derived.
///
/// OWNERSHIP.tsv: `fieldRef` is `Option<Box<dyn IFieldRef>>` (`@Nullable` getter, `final`);
/// `type` is `MethodHandleType` (`final`). The Java field order is kept.
pub struct FieldRefHandle {
	field_ref: Option<Box<dyn IFieldRef>>,
	/// Java field `type`; `type` is a Rust keyword, so it is `type_`.
	type_: MethodHandleType,
}

impl FieldRefHandle {
	/// Java `public FieldRefHandle(MethodHandleType type, IFieldRef fieldRef)`.
	/// Both real callers pass a non-null reference (`getFieldRef()` never returns null), so the
	/// parameter is not `Option`; the stored field is `Option` only because of its `@Nullable`
	/// getter shape in OWNERSHIP.tsv.
	pub fn new(type_: MethodHandleType, field_ref: Box<dyn IFieldRef>) -> FieldRefHandle {
		FieldRefHandle {
			field_ref: Some(field_ref),
			type_,
		}
	}

	/// Java `@Override public String toString() { return type + ": " + fieldRef; }`.
	///
	/// `type` prints through `MethodHandleType::to_jstring` (enum `name()`). A `null` field prints
	/// `"null"`. The `fieldRef` part is `String.valueOf(fieldRef)`, i.e. the implementor's
	/// `toString()`, dispatched through `IFieldRef::to_jstring`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.type_.to_jstring()).append_str(": ");
		match &self.field_ref {
			Some(field_ref) => {
				// JAVA: + fieldRef -> String.valueOf(fieldRef), the dynamic implementor's toString().
				let field_ref_text: JStr = field_ref.to_jstring();
				sb.append(&field_ref_text);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

impl IMethodHandle for FieldRefHandle {
	/// Java `public MethodHandleType getType()`.
	fn get_type(&self) -> MethodHandleType {
		self.type_
	}

	/// Java `public @Nullable IFieldRef getFieldRef()`.
	fn get_field_ref(&self) -> Option<&dyn IFieldRef> {
		self.field_ref.as_deref()
	}

	/// Java `public @Nullable IMethodRef getMethodRef()`: always `null` for field handles.
	fn get_method_ref(&self) -> Option<&dyn IMethodRef> {
		None
	}

	/// Java `public void load()`: already loaded, nothing to do.
	fn load(&mut self) {
		// already loaded
	}
}

impl fmt::Display for FieldRefHandle {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
