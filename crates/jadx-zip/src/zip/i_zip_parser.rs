// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/IZipParser.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.Closeable`). This file uses
// `jadx_java::java::io::Closeable` with the shape the rest of the port assumes:
// `fn close(&mut self) -> JResult<()>` plus `to_jstring`, as in jadx-core's `file_utils::close`.
// todo!("needs crate::java::io::Closeable: java.io.Closeable not in jadx-java yet"): the supertrait
// below cannot carry a `todo!`, so this import is the unresolved point; phase 4 reports it.
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::Closeable;
use jadx_java::shared::Shared;

use crate::zip::zip_content::ZipContent;

/// Java `public interface IZipParser extends Closeable`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity` and an empty Rust column, so PORTING.md rule 9
/// makes every holder `Shared<dyn IZipParser>` (`ZipContent.zipParser`, `FallbackZipEntry.parser`
/// and the parser's own `fallbackZipContent` chain alias the same object in Java). Implementors:
/// `FallbackZipParser` (`jadx.zip.fallback.FallbackZipParser`) and `JadxZipParser`
/// (`jadx.zip.parser.JadxZipParser`).
///
/// Mutation: `JadxZipParser` mutates in `open()` (`load()`, `fallbackZipContent = ..`) and in
/// `close()` (`fileChannel` and `file` are closed). `FallbackZipParser` mutates only in
/// `close()` (`zipFile.close()`); its `open()` assigns no fields. The methods take `&mut self`
/// for `JadxZipParser`, and callers reach them through `Shared::get()`.
///
/// `Closeable` is a supertrait, mirroring Java's `extends Closeable`. The Java `throws IOException`
/// on `open()` is a checked exception, so it returns `JResult<ZipContent>`.
///
/// `open()` takes the handle the caller holds as `this`: Java's `new ZipContent(this, ..)` stores
/// the parser object itself in the returned `ZipContent`, so the returned value must alias the
/// same object, which a plain `&mut self` cannot provide.
///
/// `to_jstring()` is the Java `toString()` of the dynamic implementor, reached through the
/// `Found duplicate entry` warning in `ZipContent`. `JadxZipParser` overrides it as
/// `JadxZipParser{<zip path>}`. `FallbackZipParser` does not override it, so it uses the
/// `Object.toString()` stand-in (JAVA-NONDET, DIVERGENCES.md).
pub trait IZipParser: Closeable {
	/// Java `ZipContent open() throws IOException`. `this` is Java's implicit `this` handle, which
	/// the returned `ZipContent` keeps.
	fn open(&mut self, this: Shared<dyn IZipParser>) -> JResult<ZipContent>;
}
