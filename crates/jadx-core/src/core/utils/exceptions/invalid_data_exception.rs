// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/InvalidDataException.java

use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{JavaThrowable, ThrowableClass};
use crate::java::jstr::JStr;

/// `class InvalidDataException extends JadxRuntimeException` (unchecked: thrown via
/// `jthrow!(INVALID_DATA_EXCEPTION, ..)` / `exceptions::throw(..)`).
pub static INVALID_DATA_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "jadx.core.utils.exceptions.InvalidDataException",
	parent: Some(&JADX_RUNTIME_EXCEPTION),
};

/// Constructor namespace for `InvalidDataException`.
pub struct InvalidDataException;

impl InvalidDataException {
	/// `public InvalidDataException(String message) { super(message); }`
	pub fn new(message: Option<JStr>) -> JavaThrowable {
		match message {
			Some(message) => JavaThrowable::new(&INVALID_DATA_EXCEPTION, message),
			None => JavaThrowable::without_message(&INVALID_DATA_EXCEPTION),
		}
	}
}
