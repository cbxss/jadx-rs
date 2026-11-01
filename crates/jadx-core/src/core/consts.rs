// Ported from jadx-core/src/main/java/jadx/core/Consts.java

// Java class `Consts` has only static members and a private constructor: no struct, no instance state.
// `static final` literals -> `const`; `DEBUG_EVENTS` is initialized by a method call (not a
// compile-time constant), so it is a `LazyLock<bool>` read as `*consts::DEBUG_EVENTS`.

use std::sync::LazyLock;

use crate::core::jadx;

pub const DEBUG: bool = false;
pub const DEBUG_WITH_ERRORS: bool = false; // TODO: fix errors
pub const DEBUG_USAGE: bool = false;
pub const DEBUG_TYPE_INFERENCE: bool = false;
pub const DEBUG_OVERLOADED_CASTS: bool = false;
pub const DEBUG_EXC_HANDLERS: bool = false;
pub const DEBUG_FINALLY: bool = false;
pub const DEBUG_ATTRIBUTES: bool = false;
pub const DEBUG_RESTRUCTURE: bool = false;
pub static DEBUG_EVENTS: LazyLock<bool> = LazyLock::new(|| jadx::is_dev_version());

pub const CLASS_OBJECT: &str = "java.lang.Object";
pub const CLASS_STRING: &str = "java.lang.String";
pub const CLASS_CLASS: &str = "java.lang.Class";
pub const CLASS_THROWABLE: &str = "java.lang.Throwable";
pub const CLASS_ERROR: &str = "java.lang.Error";
pub const CLASS_EXCEPTION: &str = "java.lang.Exception";
pub const CLASS_RUNTIME_EXCEPTION: &str = "java.lang.RuntimeException";
pub const CLASS_ENUM: &str = "java.lang.Enum";

pub const CLASS_STRING_BUILDER: &str = "java.lang.StringBuilder";
pub const OVERRIDE_ANNOTATION: &str = "Ljava/lang/Override;";

pub const DEFAULT_PACKAGE_NAME: &str = "defpackage";
pub const ANONYMOUS_CLASS_PREFIX: &str = "AnonymousClass";

pub const MTH_TOSTRING_SIGNATURE: &str = "toString()Ljava/lang/String;";
