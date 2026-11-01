// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/DecodeException.java

//! `public class DecodeException extends JadxException` (checked: returned as `Err(..)` from
//! methods declaring `throws DecodeException`). The Java constructors are free functions
//! building the exception object; each delegates to the matching `JadxException` constructor
//! (Java `super(..)`) and then sets the runtime class to `DecodeException`.

use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_exception::{self, JADX_EXCEPTION};
use crate::ir::ids::MethodId;
use crate::java::exceptions::{JavaThrowable, ThrowableClass};
use crate::java::jstr::JStr;

/// The Java class `jadx.core.utils.exceptions.DecodeException`.
pub static DECODE_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "jadx.core.utils.exceptions.DecodeException", parent: Some(&JADX_EXCEPTION) };

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = -6611189094923499636;

/// The object built by `super(..)` gets this class as its runtime class (`getClass()`).
fn as_decode_exception(mut t: JavaThrowable) -> JavaThrowable {
	t.class = &DECODE_EXCEPTION;
	t
}

/// `public DecodeException(String message)`: `super(message)`.
pub fn new_string(message: Option<JStr>) -> JavaThrowable {
	as_decode_exception(jadx_exception::new_string(message))
}

/// `public DecodeException(String message, Throwable cause)`: `super(message, cause)`.
pub fn new_string_throwable(message: Option<JStr>, cause: Option<JavaThrowable>) -> JavaThrowable {
	as_decode_exception(jadx_exception::new_string_throwable(message, cause))
}

/// `public DecodeException(MethodNode mth, String msg)`: `super(mth, msg, null)`.
pub fn new_method_node_string(root: &RootNode, mth: MethodId, msg: Option<JStr>) -> JavaThrowable {
	as_decode_exception(jadx_exception::new_method_node_string_throwable(root, mth, msg, None))
}

/// `public DecodeException(MethodNode mth, String msg, Throwable th)`: `super(mth, msg, th)`.
pub fn new_method_node_string_throwable(
	root: &RootNode,
	mth: MethodId,
	msg: Option<JStr>,
	th: Option<JavaThrowable>,
) -> JavaThrowable {
	as_decode_exception(jadx_exception::new_method_node_string_throwable(root, mth, msg, th))
}
