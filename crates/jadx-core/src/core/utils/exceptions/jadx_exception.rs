// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/JadxException.java

//! `public class JadxException extends Exception` (checked: returned as `Err(..)` from methods
//! declaring `throws JadxException`). The Java constructors are free functions building the
//! exception object. Subclasses (`DecodeException`, `CodegenException`) call these for their
//! Java `super(..)` and then set their own runtime class.

use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::errors_counter;
use crate::ir::ids::{ClassId, MethodId};
use crate::java::exceptions::{JavaThrowable, ThrowableClass, EXCEPTION};
use crate::java::jstr::JStr;

/// The Java class `jadx.core.utils.exceptions.JadxException`.
pub static JADX_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "jadx.core.utils.exceptions.JadxException", parent: Some(&EXCEPTION) };

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = 3577449089978463557;

/// `public JadxException(String message)`: `super(message)`.
/// No Java caller passes a null message (guide v2.1 resolved question 3).
pub fn new_string(message: JStr) -> JavaThrowable {
	JavaThrowable::new(&JADX_EXCEPTION, message)
}

/// `public JadxException(String message, Throwable cause)`: `super(message, cause)`.
/// Java callers always pass a non-null message and a caught (non-null) cause.
pub fn new_string_throwable(message: JStr, cause: JavaThrowable) -> JavaThrowable {
	JavaThrowable::new(&JADX_EXCEPTION, message).with_cause(cause)
}

/// `public JadxException(ClassNode cls, String msg, Throwable th)`:
/// `super(ErrorsCounter.formatMsg(cls, msg), th)`. `th` is `null` from
/// `CodegenException(ClassNode, String)`.
pub fn new_class_node_string_throwable(
	root: &RootNode,
	cls: ClassId,
	msg: JStr,
	th: Option<JavaThrowable>,
) -> JavaThrowable {
	let message = errors_counter::format_msg(root, &cls, msg);
	let t = JavaThrowable::new(&JADX_EXCEPTION, message);
	// JAVA: Throwable(String, Throwable) with a null cause leaves no cause set
	match th {
		Some(c) => t.with_cause(c),
		None => t,
	}
}

/// `public JadxException(MethodNode mth, String msg, Throwable th)`:
/// `super(ErrorsCounter.formatMsg(mth, msg), th)`. `th` is `null` from
/// `DecodeException(MethodNode, String)` / `CodegenException(MethodNode, String)`.
pub fn new_method_node_string_throwable(
	root: &RootNode,
	mth: MethodId,
	msg: JStr,
	th: Option<JavaThrowable>,
) -> JavaThrowable {
	let message = errors_counter::format_msg(root, &mth, msg);
	let t = JavaThrowable::new(&JADX_EXCEPTION, message);
	// JAVA: Throwable(String, Throwable) with a null cause leaves no cause set
	match th {
		Some(c) => t.with_cause(c),
		None => t,
	}
}
