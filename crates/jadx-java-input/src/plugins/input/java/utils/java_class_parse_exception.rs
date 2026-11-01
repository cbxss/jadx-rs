// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/utils/JavaClassParseException.java

//! `public class JavaClassParseException extends RuntimeException` (unchecked): thrown with
//! `exceptions::throw(..)`, never returned as `Err`. The Java constructors are free functions
//! building the thrown object.

use jadx_java::java::exceptions::{JavaThrowable, ThrowableClass, RUNTIME_EXCEPTION};
use jadx_java::java::JStr;

/// The Java class `jadx.plugins.input.java.utils.JavaClassParseException`.
pub static JAVA_CLASS_PARSE_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "jadx.plugins.input.java.utils.JavaClassParseException",
	parent: Some(&RUNTIME_EXCEPTION),
};

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = -8452845601753645491;

/// `public JavaClassParseException(String message, Throwable cause)`.
pub fn new_string_throwable(message: JStr, cause: JavaThrowable) -> JavaThrowable {
	JavaThrowable::new(&JAVA_CLASS_PARSE_EXCEPTION, message).with_cause(cause)
}

/// `public JavaClassParseException(String message)`.
pub fn new_string(message: JStr) -> JavaThrowable {
	JavaThrowable::new(&JAVA_CLASS_PARSE_EXCEPTION, message)
}

/// `throw new JavaClassParseException(message)`.
pub fn throw_new(message: impl Into<JStr>) -> ! {
	jadx_java::java::exceptions::throw(new_string(message.into()))
}
