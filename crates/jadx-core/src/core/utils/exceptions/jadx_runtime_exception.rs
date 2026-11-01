// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/JadxRuntimeException.java

//! `JadxRuntimeException extends RuntimeException` (unchecked): thrown with
//! `jthrow!(JADX_RUNTIME_EXCEPTION, ..)` / `exceptions::throw(..)`, never returned as `Err`.
//! The Java constructors are free functions building the thrown object.

use crate::java::exceptions::{JavaThrowable, ThrowableClass, RUNTIME_EXCEPTION};
use crate::java::JStr;

/// The Java class `jadx.core.utils.exceptions.JadxRuntimeException`.
pub static JADX_RUNTIME_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "jadx.core.utils.exceptions.JadxRuntimeException", parent: Some(&RUNTIME_EXCEPTION) };

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = -7410848445429898248;

/// `JadxRuntimeException()`: `super()` (null message, no cause).
pub fn new() -> JavaThrowable {
	JavaThrowable::without_message(&JADX_RUNTIME_EXCEPTION)
}

/// `JadxRuntimeException(String message)`: `super(message)`.
pub fn new_string(message: Option<JStr>) -> JavaThrowable {
	match message {
		Some(message) => JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message),
		None => JavaThrowable::without_message(&JADX_RUNTIME_EXCEPTION),
	}
}

/// `JadxRuntimeException(String message, Throwable cause)`: `super(message, cause)`.
pub fn new_string_throwable(message: Option<JStr>, cause: Option<JavaThrowable>) -> JavaThrowable {
	let throwable = new_string(message);
	match cause {
		Some(cause) => throwable.with_cause(cause),
		None => throwable,
	}
}
