// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/fallback/FallbackException.java

//! `public class FallbackException extends IOException` (checked: returned as `Err(..)` from
//! methods declaring `throws FallbackException`). The single Java constructor is a free
//! function building the exception object (Java `super(message, cause)`).

use jadx_java::java::exceptions::{JavaThrowable, ThrowableClass, IO_EXCEPTION};
use jadx_java::java::JStr;

/// The Java class `jadx.zip.fallback.FallbackException`.
pub static FALLBACK_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "jadx.zip.fallback.FallbackException", parent: Some(&IO_EXCEPTION) };

/// `public FallbackException(String message, Throwable cause)`: `super(message, cause)`.
/// Java callers always pass a non-null message and a caught (non-null) cause.
pub fn new(message: JStr, cause: JavaThrowable) -> JavaThrowable {
	JavaThrowable::new(&FALLBACK_EXCEPTION, message).with_cause(cause)
}
