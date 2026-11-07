// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/invokedynamic/InvokeCustomUtils.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;

use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{throw, JavaThrowable};
use crate::ir::Shared;
use crate::java::JStrBuilder;

/// Java `public class InvokeCustomUtils` (static utility class: no instances, no state).
///
/// `public static InvokeType convertInvokeType(MethodHandleType type)`
pub fn convert_invoke_type(r#type: MethodHandleType) -> InvokeType {
	match r#type {
		MethodHandleType::INVOKE_STATIC => InvokeType::STATIC,
		MethodHandleType::INVOKE_INSTANCE => InvokeType::VIRTUAL,
		MethodHandleType::INVOKE_DIRECT | MethodHandleType::INVOKE_CONSTRUCTOR => InvokeType::DIRECT,
		MethodHandleType::INVOKE_INTERFACE => InvokeType::INTERFACE,

		_ => {
			// throw new JadxRuntimeException("Unsupported method handle type: " + type);
			let mut message = JStrBuilder::new();
			message.append_str("Unsupported method handle type: ");
			message.append_str(r#type.name());
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()))
		}
	}
}

/// Not Java: the value of a Java `(IMethodProto) value.getValue()` cast in the invoke-custom
/// builders. Java's `IMethodRef extends IMethodProto`, so an `ENCODED_METHOD` value (a method ref,
/// loaded by `CallSite.load()`) casts as well as an `ENCODED_METHOD_TYPE` one, and a null casts
/// fine and throws only where it is dereferenced (`MethodInfo.fromMethodProto`'s
/// `proto.getArgTypes()`).
pub enum MethodProtoValue<'a> {
	Null,
	Proto(&'a dyn IMethodProto),
	Ref(&'a Shared<dyn IMethodRef>),
}

/// HotSpot's helpful NPE for `MethodInfo.fromMethodProto(root, cls, name, null)`: its first
/// statement dereferences `proto` (MethodInfo.java:66).
pub const NPE_FROM_METHOD_PROTO: &str =
	"NullPointerException: Cannot invoke \"jadx.api.plugins.input.data.IMethodProto.getArgTypes()\" because \"proto\" is null";

impl MethodProtoValue<'_> {
	/// Not Java: Java `(IMethodProto) value.getValue()`; any other value class throws the JDK
	/// ClassCastException.
	pub fn cast(value: &EncodedValue) -> MethodProtoValue<'_> {
		match value.get_value() {
			EncodedVal::MethodType(p) => MethodProtoValue::Proto(&**p),
			EncodedVal::Method(r) => MethodProtoValue::Ref(r),
			EncodedVal::Null => MethodProtoValue::Null,
			other => other.throw_class_cast("jadx.api.plugins.input.data.IMethodProto"),
		}
	}

	/// Not Java: run `f` with the proto reference (`None` for Java's null).
	pub fn with<R>(&self, f: impl FnOnce(Option<&dyn IMethodProto>) -> R) -> R {
		match self {
			MethodProtoValue::Null => f(None),
			MethodProtoValue::Proto(p) => f(Some(*p)),
			MethodProtoValue::Ref(r) => {
				let guard = r.get();
				let p: &dyn IMethodProto = &*guard;
				f(Some(p))
			}
		}
	}
}
