// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/invokedynamic/InvokeCustomUtils.java

use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;

use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{throw, JavaThrowable};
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
