// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/ArrayType.java

//! `public class ArrayType`: a holder of the static `byValue`; it has no state, so the
//! class is just a module with a free function.

use jadx_java::java::exceptions;
use jadx_java::java::JStr;

use crate::plugins::input::java::utils::java_class_parse_exception;

/// `public static String byValue(int val)`: the `newarray` `atype` operand -> the element type
/// descriptor.
// JAVA: never returns null, so the result is a plain `JStr`; the default branch throws the
// unchecked JavaClassParseException (unwinds, never an `Err`).
pub fn by_value(val: i32) -> JStr {
	match val {
		4 => JStr::from("Z"),
		5 => JStr::from("C"),
		6 => JStr::from("F"),
		7 => JStr::from("D"),
		8 => JStr::from("B"),
		9 => JStr::from("S"),
		10 => JStr::from("I"),
		11 => JStr::from("J"),

		_ => exceptions::throw(java_class_parse_exception::new_string(JStr::from(format!(
			"Unknown array type value: {}",
			val
		)))),
	}
}
