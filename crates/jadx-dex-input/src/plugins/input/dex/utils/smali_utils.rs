// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/SmaliUtils.java

//! `public class SmaliUtils` (static utility, no instances).
//!
//! `LOG` (`LoggerFactory.getLogger(SmaliUtils.class)`) → `tracing::error!` with the same text
//! when the port is complete (PORTING.md "Java → Rust patterns": `log.warn/debug` → tracing).

use jadx_java::java::JStr;

/// `public static String getSmaliCode(byte[] dexBuf, int clsDefOffset)`.
///
/// Java (kept as the reference shape for the phase-4 port):
/// ```text
/// StringWriter stringWriter = new StringWriter();
/// try {
///     DexBackedDexFile dexFile = new DexBackedDexFile(null, dexBuf);
///     DexBackedClassDef dexBackedClassDef = new DexBackedClassDef(dexFile, clsDefOffset, 0);
///     ClassDefinition classDefinition = new ClassDefinition(new BaksmaliOptions(), dexBackedClassDef);
///     classDefinition.writeTo(new BaksmaliWriter(stringWriter));
/// } catch (Exception e) {
///     LOG.error("Error generating smali", e);
///     stringWriter.append("Error generating smali code: ");
///     stringWriter.append(e.getMessage());
///     stringWriter.append(System.lineSeparator());
///     e.printStackTrace(new PrintWriter(stringWriter, true));
/// }
/// return stringWriter.toString();
/// ```
///
/// Blocked: the body is entirely the external smali/baksmali library (`DexBackedDexFile`,
/// `DexBackedClassDef`, `ClassDefinition`, `BaksmaliOptions`, `BaksmaliWriter`), which has no
/// rows in `TYPES.tsv`. The catch arm also needs `e.printStackTrace` (stack traces are
/// `DIVERGENCES.md` territory). A `java_try` wrapper is deliberately not used here: it would
/// convert the `todo!` panic into a RuntimeException and the `catch (Exception)` would swallow it
/// as generated smali text.
///
/// Guide gap (not blocking): external smali/dexlib2/baksmali types and `java.io`
/// `StringWriter`/`PrintWriter` have no `TYPES.tsv` rows, so the guide needs a rule for
/// external-library and `java.io` types. When completed, preserve the catch arm exactly:
/// `StringWriter.append(e.getMessage())` appends the literal `"null"` when `getMessage()` is null
/// (`JavaThrowable::get_message` returns `Option`); `System.lineSeparator()` is `"\n"` on Linux;
/// `e.printStackTrace` output is a `DIVERGENCES.md` item.
pub fn get_smali_code(dex_buf: &[i8], cls_def_offset: i32) -> JStr {
	let _ = (dex_buf, cls_def_offset);
	todo!(
		"SmaliUtils.java:20: needs the smali/baksmali library types (DexBackedDexFile, DexBackedClassDef, \
		 ClassDefinition, BaksmaliOptions, BaksmaliWriter) and printStackTrace; not in TYPES.tsv"
	)
}
