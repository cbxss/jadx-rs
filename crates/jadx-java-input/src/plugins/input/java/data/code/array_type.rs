// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/ArrayType.java

use jadx_java::java::JStr;

use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public static String byValue(int val)`.
pub fn by_value(val: i32) -> JStr {
	JStr::from(match val {
		4 => "Z",
		5 => "C",
		6 => "F",
		7 => "D",
		8 => "B",
		9 => "S",
		10 => "I",
		11 => "J",
		_ => java_class_parse_exception::throw_new(format!("Unknown array type value: {}", val)),
	})
}
