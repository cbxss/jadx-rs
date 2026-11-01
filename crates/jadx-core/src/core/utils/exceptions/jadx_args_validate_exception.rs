// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/JadxArgsValidateException.java

use crate::java::exceptions::{ThrowableClass, RUNTIME_EXCEPTION};
use crate::java::{JStr, JavaThrowable};

/// `public class JadxArgsValidateException extends RuntimeException` (unchecked: throw with
/// `exceptions::throw(..)` / `jthrow!`).
pub static JADX_ARGS_VALIDATE_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "jadx.core.utils.exceptions.JadxArgsValidateException",
	parent: Some(&RUNTIME_EXCEPTION),
};

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = -7457621776087311909;

/// `JadxArgsValidateException(String message)`.
pub fn new_string(message: Option<JStr>) -> JavaThrowable {
	match message {
		Some(message) => JavaThrowable::new(&JADX_ARGS_VALIDATE_EXCEPTION, message),
		None => JavaThrowable::without_message(&JADX_ARGS_VALIDATE_EXCEPTION),
	}
}

/// `JadxArgsValidateException(String message, Throwable cause)`.
pub fn new_string_throwable(message: Option<JStr>, cause: Option<JavaThrowable>) -> JavaThrowable {
	let exception = match message {
		Some(message) => JavaThrowable::new(&JADX_ARGS_VALIDATE_EXCEPTION, message),
		None => JavaThrowable::without_message(&JADX_ARGS_VALIDATE_EXCEPTION),
	};
	match cause {
		Some(cause) => exception.with_cause(cause),
		None => exception,
	}
}
