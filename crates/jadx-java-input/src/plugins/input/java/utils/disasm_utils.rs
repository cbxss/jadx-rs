// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/utils/DisasmUtils.java

use jadx_java::java::exceptions::{throw, JavaThrowable, UNSUPPORTED_OPERATION_EXCEPTION};
use jadx_java::java::JStr;

/// Java `public static String get(byte[] bytes)`.
pub fn get(bytes: &[i8]) -> JStr {
	use_raung(bytes)
}

/// Java `private static String useRaung(byte[] bytes)`:
/// `RaungDisasm.create().executeForBytes(bytes)`.
///
/// DIVERGENCE (DIVERGENCES.md `DisasmUtils.useRaung`; PORTING.md "External libraries": raung-disasm
/// not ported): Java returns the raung disassembly text; the port throws
/// `UnsupportedOperationException`, which `ClassNode.getDisassembledCode` catches like any other
/// disassembler failure ("Failed to disassemble class:" + stack trace).
fn use_raung(_bytes: &[i8]) -> JStr {
	throw(JavaThrowable::new(
		&UNSUPPORTED_OPERATION_EXCEPTION,
		JStr::from("raung-disasm is not ported: Java class disassembly is unavailable"),
	))
}

// JAVA: `useSystemJavaP(byte[])` (debug-only helper running the system `javap`, "Don't remove!
// Useful for debug.") and `inputStreamToString(InputStream)` have no callers in jadx; not ported.
