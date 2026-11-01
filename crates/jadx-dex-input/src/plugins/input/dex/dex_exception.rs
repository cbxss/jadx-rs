// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/DexException.java

//! `public class DexException extends RuntimeException` (unchecked): thrown with
//! `jthrow!(DEX_EXCEPTION, ..)` / `exceptions::throw(..)`, never returned as `Err`.
//! The Java constructors are free functions building the thrown object.

use jadx_java::java::exceptions::{JavaThrowable, ThrowableClass, RUNTIME_EXCEPTION};
use jadx_java::java::JStr;

/// The Java class `jadx.plugins.input.dex.DexException`.
pub static DEX_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "jadx.plugins.input.dex.DexException", parent: Some(&RUNTIME_EXCEPTION) };

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = -5575702801815409269;

/// `public DexException(String message)`: `super(message)`.
/// No Java caller passes a null message (guide v2.1 resolved question 3).
pub fn new_string(message: JStr) -> JavaThrowable {
	JavaThrowable::new(&DEX_EXCEPTION, message)
}

/// `public DexException(String message, Throwable cause)`: `super(message, cause)`.
/// Java callers always pass a non-null message and a caught (non-null) cause.
pub fn new_string_throwable(message: JStr, cause: JavaThrowable) -> JavaThrowable {
	JavaThrowable::new(&DEX_EXCEPTION, message).with_cause(cause)
}
