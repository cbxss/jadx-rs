// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/JadxException.java

//! `public class JadxException extends Exception` (checked: returned as `Err(..)` from methods
//! declaring `throws JadxException`). The Java constructors are free functions building the
//! exception object. Subclasses (`DecodeException`, `CodegenException`) call these for their
//! Java `super(..)` and then set their own runtime class.

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, MethodId};
use crate::java::exceptions::{JavaThrowable, ThrowableClass, EXCEPTION};
use crate::java::jstr::JStr;

/// The Java class `jadx.core.utils.exceptions.JadxException`.
pub static JADX_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "jadx.core.utils.exceptions.JadxException", parent: Some(&EXCEPTION) };

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = 3577449089978463557;

/// Java `super(message, cause)` where `cause` may be `null` (no cause set).
fn with_optional_cause(t: JavaThrowable, cause: Option<JavaThrowable>) -> JavaThrowable {
	match cause {
		Some(c) => t.with_cause(c),
		None => t,
	}
}

/// `public JadxException(String message)`: `super(message)`.
pub fn new_string(message: Option<JStr>) -> JavaThrowable {
	match message {
		Some(message) => JavaThrowable::new(&JADX_EXCEPTION, message),
		None => JavaThrowable::without_message(&JADX_EXCEPTION),
	}
}

/// `public JadxException(String message, Throwable cause)`: `super(message, cause)`.
pub fn new_string_throwable(message: Option<JStr>, cause: Option<JavaThrowable>) -> JavaThrowable {
	let throwable = match message {
		Some(message) => JavaThrowable::new(&JADX_EXCEPTION, message),
		None => JavaThrowable::without_message(&JADX_EXCEPTION),
	};
	with_optional_cause(throwable, cause)
}

/// `public JadxException(ClassNode cls, String msg, Throwable th)`:
/// `super(ErrorsCounter.formatMsg(cls, msg), th)`. `th` may be `null` in Java.
pub fn new_class_node_string_throwable(
	root: &RootNode,
	cls: ClassId,
	msg: Option<JStr>,
	th: Option<JavaThrowable>,
) -> JavaThrowable {
	let msg = msg.unwrap_or_else(|| JStr::from("null"));
	let message: JStr = todo!("JadxException.java:20: needs authoritative IDexNode representation and ErrorsCounter.formatMsg contract for root, cls, and msg");
	with_optional_cause(JavaThrowable::new(&JADX_EXCEPTION, message), th)
}

/// `public JadxException(MethodNode mth, String msg, Throwable th)`:
/// `super(ErrorsCounter.formatMsg(mth, msg), th)`. `th` may be `null` in Java
/// (`DecodeException(MethodNode, String)` passes `null`).
pub fn new_method_node_string_throwable(
	root: &RootNode,
	mth: MethodId,
	msg: Option<JStr>,
	th: Option<JavaThrowable>,
) -> JavaThrowable {
	let msg = msg.unwrap_or_else(|| JStr::from("null"));
	let message: JStr = todo!("JadxException.java:24: needs authoritative IDexNode representation and ErrorsCounter.formatMsg contract for root, mth, and msg");
	with_optional_cause(JavaThrowable::new(&JADX_EXCEPTION, message), th)
}
