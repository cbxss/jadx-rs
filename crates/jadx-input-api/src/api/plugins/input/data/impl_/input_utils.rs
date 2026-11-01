// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/InputUtils.java

use jadx_java::java::JStr;

/// Java `public class InputUtils`.
///
/// Utility class with only static members and no fields or constructors. Java's `final`-less
/// class with no instances maps to free functions in this module (PORTING.md, "Java `static`
/// methods -> free functions").
///
/// Java `public static String formatOffset(int offset)`.
///
/// Java `String.format("0x%04x", offset)`: `%x` on an `int` prints the 32-bit two's complement
/// value as unsigned hex, zero-padded to a minimum width of 4. `offset as u32` gives the same
/// digits for negative values as well.
pub fn format_offset(offset: i32) -> JStr {
	JStr::from(format!("0x{:04x}", offset as u32))
}
