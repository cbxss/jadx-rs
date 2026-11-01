// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/JadxOverflowException.java

use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{JavaThrowable, ThrowableClass};
use crate::java::jstr::JStr;

/// `public class JadxOverflowException extends JadxRuntimeException` (unchecked).
pub static JADX_OVERFLOW_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "jadx.core.utils.exceptions.JadxOverflowException",
	parent: Some(&JADX_RUNTIME_EXCEPTION),
};

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = 2568659798680154204;

/// `public JadxOverflowException(String message)` -> `super(message)`.
/// Construct only; throw with `crate::java::exceptions::throw(..)` or
/// `jthrow!(JADX_OVERFLOW_EXCEPTION, ..)`.
pub fn new(message: Option<JStr>) -> JavaThrowable {
	match message {
		Some(message) => JavaThrowable::new(&JADX_OVERFLOW_EXCEPTION, message),
		None => JavaThrowable::without_message(&JADX_OVERFLOW_EXCEPTION),
	}
}
