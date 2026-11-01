// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/TraverserException.java

//! `public class TraverserException extends Exception` (checked: returned as `Err(..)` from
//! methods declaring `throws TraverserException`). The single Java constructor is a free
//! function building the exception object (Java `super(msg)`).

use crate::java::exceptions::{JavaThrowable, ThrowableClass, EXCEPTION};
use crate::java::jstr::JStr;

/// The Java class `jadx.core.dex.visitors.finaly.traverser.TraverserException`.
pub static TRAVERSER_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "jadx.core.dex.visitors.finaly.traverser.TraverserException",
	parent: Some(&EXCEPTION),
};

/// `public TraverserException(String msg)`: `super(msg)`.
pub fn new(msg: JStr) -> JavaThrowable {
	JavaThrowable::new(&TRAVERSER_EXCEPTION, msg)
}
