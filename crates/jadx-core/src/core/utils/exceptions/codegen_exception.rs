// Ported from jadx-core/src/main/java/jadx/core/utils/exceptions/CodegenException.java

//! `public class CodegenException extends JadxException` (checked: returned as `Err(..)` from
//! methods declaring `throws CodegenException`). The Java constructors are free functions
//! building the shared exception object. Node constructors delegate to `JadxException` and set
//! the runtime class; plain constructors retain nullable messages in the shared representation.

use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_exception::{self, JADX_EXCEPTION};
use crate::ir::ids::{ClassId, MethodId};
use crate::java::exceptions::{JavaThrowable, ThrowableClass};
use crate::java::jstr::JStr;

/// The Java class `jadx.core.utils.exceptions.CodegenException`.
pub static CODEGEN_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "jadx.core.utils.exceptions.CodegenException", parent: Some(&JADX_EXCEPTION) };

#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = 39344288912966824;

/// The object built by `super(..)` gets this class as its runtime class (`getClass()`).
fn as_codegen_exception(mut t: JavaThrowable) -> JavaThrowable {
	t.class = &CODEGEN_EXCEPTION;
	t
}

/// `public CodegenException(String message)`: `super(message)`.
pub fn new_string(message: Option<JStr>) -> JavaThrowable {
	JavaThrowable { class: &CODEGEN_EXCEPTION, message, cause: None }
}

/// `public CodegenException(String message, Throwable cause)`: `super(message, cause)`.
pub fn new_string_throwable(message: Option<JStr>, cause: Option<JavaThrowable>) -> JavaThrowable {
	JavaThrowable { class: &CODEGEN_EXCEPTION, message, cause: cause.map(Box::new) }
}

/// `public CodegenException(ClassNode mth, String msg)`: `super(mth, msg, null)`.
pub fn new_class_node_string(root: &RootNode, mth: ClassId, msg: Option<JStr>) -> JavaThrowable {
	as_codegen_exception(jadx_exception::new_class_node_string_throwable(root, mth, msg, None))
}

/// `public CodegenException(ClassNode mth, String msg, Throwable th)`: `super(mth, msg, th)`.
pub fn new_class_node_string_throwable(
	root: &RootNode,
	mth: ClassId,
	msg: Option<JStr>,
	th: Option<JavaThrowable>,
) -> JavaThrowable {
	as_codegen_exception(jadx_exception::new_class_node_string_throwable(root, mth, msg, th))
}

/// `public CodegenException(MethodNode mth, String msg)`: `super(mth, msg, null)`.
pub fn new_method_node_string(root: &RootNode, mth: MethodId, msg: Option<JStr>) -> JavaThrowable {
	as_codegen_exception(jadx_exception::new_method_node_string_throwable(root, mth, msg, None))
}

/// `public CodegenException(MethodNode mth, String msg, Throwable th)`: `super(mth, msg, th)`.
pub fn new_method_node_string_throwable(
	root: &RootNode,
	mth: MethodId,
	msg: Option<JStr>,
	th: Option<JavaThrowable>,
) -> JavaThrowable {
	as_codegen_exception(jadx_exception::new_method_node_string_throwable(root, mth, msg, th))
}
