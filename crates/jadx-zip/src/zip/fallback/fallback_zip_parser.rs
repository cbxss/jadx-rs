// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/fallback/FallbackZipParser.java

// NOTE (guide gap): `java.util.zip.ZipFile` / `ZipEntry` have no Rust type yet: they are not in
// TYPES.tsv and `jadx_java::java` has no `util::zip` module. The fields use
// `jadx_java::java::util::zip::{ZipEntry, ZipFile}` as the shape (same as fallback_zip_entry.rs);
// every call on them is a `todo!` below.
// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.File`, `InputStream`,
// `BufferedInputStream`, `Closeable`). Same shapes as `i_zip_entry.rs` / `i_zip_parser.rs`: `File` as
// an owned value, `InputStream` as `Box<dyn InputStream>`, `Closeable` with
// `fn close(&mut self) -> JResult<()>`.
//
// `LOG` (slf4j) is `tracing`, per PORTING.md (`LOG.warn` -> `tracing::warn!`).
use jadx_java::java::exceptions::{java_try, throw, JResult, JavaThrowable, EXCEPTION, ILLEGAL_STATE_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::io::{Closeable, File, InputStream};
use jadx_java::java::util::zip::ZipFile;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::zip::fallback::fallback_exception;
use crate::zip::fallback::fallback_zip_entry::FallbackZipEntry;
use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::i_zip_parser::IZipParser;
use crate::zip::io::limited_input_stream::LimitedInputStream;
use crate::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use crate::zip::zip_content::ZipContent;
use crate::zip::zip_reader_options::ZipReaderOptions;

/// Java `public class FallbackZipParser implements IZipParser`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Field types from OWNERSHIP.tsv (`file`,
/// `zipFile` and `zipSecurity` are `Option` there). `zipSecurity` is an identity interface with an
/// empty Rust column, so it is a `Shared<dyn IJadxZipSecurity>` handle (PORTING.md rule 9).
/// Holders of the parser object: `FallbackZipEntry.parser` as `Shared<FallbackZipParser>` and
/// `ZipContent.zipParser` as `Shared<dyn IZipParser>` (the same allocation, upcast).
pub struct FallbackZipParser {
	file: Option<File>,
	zip_file: Option<ZipFile>,
	zip_security: Option<Shared<dyn IJadxZipSecurity>>,
	use_limited_data_stream: bool,
}

impl FallbackZipParser {
	/// Java `public FallbackZipParser(File file, ZipReaderOptions options) throws FallbackException`.
	/// Single constructor, so `new`. The checked `FallbackException` is returned as `Err`.
	pub fn new(file: File, options: &ZipReaderOptions) -> JResult<FallbackZipParser> {
		match java_try(|| {
			// JAVA: this.file = file;
			// JAVA: this.zipFile = new ZipFile(file);
			let zip_file: ZipFile =
				todo!("FallbackZipParser.java:35: needs java.util.zip.ZipFile(File) (no Rust type for ZipFile yet)");
			#[allow(unreachable_code)]
			{
				// JAVA: this.zipSecurity = options.getZipSecurity();
				let zip_security = options.get_zip_security();
				// JAVA: this.useLimitedDataStream = zipSecurity.useLimitedDataStream();
				let use_limited_data_stream = zip_security.get().use_limited_data_stream();
				Ok(FallbackZipParser {
					file: Some(file.clone()),
					zip_file: Some(zip_file),
					zip_security: Some(zip_security),
					use_limited_data_stream,
				})
			}
		}) {
			Ok(v) => Ok(v),
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStr::from("Error opening zip file: ");
				msg = msg.concat(&file.get_absolute_path());
				Err(fallback_exception::new(msg, e))
			}
			Err(e) => e.rethrow(),
		}
	}

	/// Java `private boolean isValidEntry(IZipEntry zipEntry)`.
	fn is_valid_entry(&self, zip_entry: &dyn IZipEntry) -> bool {
		let zip_security = self.zip_security.as_ref().expect("NPE: zipSecurity");
		let valid_entry = zip_security.get().is_valid_entry(zip_entry);
		if !valid_entry {
			tracing::warn!("Zip entry '{}' is invalid and excluded from processing", zip_entry.to_jstring());
		}
		valid_entry
	}

	/// Java `public byte[] getBytes(FallbackZipEntry entry)`.
	pub fn get_bytes(&self, entry: &FallbackZipEntry) -> Box<[i8]> {
		// JAVA: try (InputStream is = getEntryStream(entry)) { return is.readAllBytes(); }
		// JAVA: catch (Exception e) { throw new RuntimeException(...) }
		let r = java_try(|| {
			let mut is = self.get_entry_stream(entry)?;
			// try-with-resources: body, then close; a close failure after a body failure is
			// suppressed (Java's addSuppressed; not observable here).
			let body: JResult<Box<[i8]>> = java_try(|| {
				let _ = &mut is;
				todo!("FallbackZipParser.java:77: needs crate::java::io::InputStream: readAllBytes()")
			});
			let close_result: JResult<()> = java_try(|| {
				let _ = &mut is;
				todo!("FallbackZipParser.java:76: needs crate::java::io::InputStream: close() (try-with-resources)")
			});
			match body {
				Ok(bytes) => {
					close_result?;
					Ok(bytes)
				}
				Err(e) => Err(e),
			}
		});
		match r {
			Ok(bytes) => bytes,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStr::from("Failed to read bytes for entry: ");
				msg = msg.concat(&entry.get_name());
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg).with_cause(e))
			}
			Err(e) => match e.rethrow() {
				Ok(v) => v,
				Err(e) => throw(e),
			},
		}
	}

	/// Java `public InputStream getInputStream(FallbackZipEntry entry)`.
	pub fn get_input_stream(&self, entry: &FallbackZipEntry) -> Box<dyn InputStream> {
		match java_try(|| self.get_entry_stream(entry)) {
			Ok(stream) => stream,
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStr::from("Failed to open input stream for entry: ");
				msg = msg.concat(&entry.get_name());
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg).with_cause(e))
			}
			Err(e) => match e.rethrow() {
				Ok(v) => v,
				Err(e) => throw(e),
			},
		}
	}

	/// Java `private InputStream getEntryStream(FallbackZipEntry entry) throws IOException`.
	fn get_entry_stream(&self, entry: &FallbackZipEntry) -> JResult<Box<dyn InputStream>> {
		// JAVA: InputStream entryStream = zipFile.getInputStream(entry.getZipEntry());
		let _zip_file = self.zip_file.as_ref().expect("NPE: zipFile");
		let _ = entry.get_zip_entry();
		let entry_stream: Box<dyn InputStream> =
			todo!("FallbackZipParser.java:91: needs java.util.zip.ZipFile.getInputStream(ZipEntry) (no Rust type for ZipFile yet)");
		#[allow(unreachable_code)]
		{
			let stream: Box<dyn InputStream>;
			if self.use_limited_data_stream {
				stream = Box::new(LimitedInputStream::new(entry_stream, entry.get_uncompressed_size()));
			} else {
				stream = entry_stream;
			}
			// JAVA: return new BufferedInputStream(stream);
			let _ = stream;
			todo!("FallbackZipParser.java:98: needs crate::java::io::BufferedInputStream(InputStream)")
		}
	}

	/// Java `public File getZipFile()`: returns the `file` field.
	// JAVA: `file` is null only if the constructor threw, in which case no object exists;
	// OWNERSHIP.tsv types it `Option<File>`, so the never-taken null path is an NPE stand-in.
	pub fn get_zip_file(&self) -> File {
		self.file.clone().expect("NPE: file")
	}

	/// Java `Object.toString()` (not overridden): `jadx.zip.fallback.FallbackZipParser@<hex identity
	/// hash>`. Reached by `ZipContent`'s `Found duplicate entry` warning.
	pub fn to_jstring(&self) -> JStr {
		todo!("FallbackZipParser.java:23: Object.toString() identity hash: no stand-in for a non-arena object (DIVERGENCES.md identity hash)")
	}
}

impl IZipParser for FallbackZipParser {
	/// Java `@Override public ZipContent open() throws IOException`.
	fn open(&mut self, this: Shared<dyn IZipParser>) -> JResult<ZipContent> {
		let this_ref: &FallbackZipParser = self;
		match java_try(|| {
			let zip_security = this_ref.zip_security.as_ref().expect("NPE: zipSecurity");
			let mut max_entries_count = zip_security.get().get_max_entries_count();
			if max_entries_count == -1 {
				max_entries_count = i32::MAX;
			}
			let mut list: Vec<Shared<dyn IZipEntry>> = Vec::new();
			// `new FallbackZipEntry(this, ..)` needs the concrete `Shared<FallbackZipParser>` for
			// the same object as `this`. `Shared::downcast` locks the object, which the caller
			// already holds (it reached `open` through `this.get()`), so it would deadlock.
			let this_parser: Shared<FallbackZipParser> = todo!(
				"FallbackZipParser.java:52: needs Shared<FallbackZipParser> for `this` while its guard is held (downcast would re-lock)"
			);
			#[allow(unreachable_code)]
			{
				// JAVA: Enumeration<? extends ZipEntry> entries = zipFile.entries();
				let _zip_file = this_ref.zip_file.as_ref().expect("NPE: zipFile");
				loop {
					// JAVA: while (entries.hasMoreElements())
					let has_more: bool =
						todo!("FallbackZipParser.java:50: needs java.util.zip.ZipFile.entries() / Enumeration.hasMoreElements()");
					if !has_more {
						break;
					}
					let next = todo!("FallbackZipParser.java:51: needs Enumeration<ZipEntry>.nextElement()");
					let zip_entry = FallbackZipEntry::new(this_parser.clone(), next);
					if this_ref.is_valid_entry(&zip_entry) {
						list.push(Shared::new(zip_entry).upcast(|a| a as _));
						if (list.len() as i32) > max_entries_count {
							throw(JavaThrowable::new(
								&ILLEGAL_STATE_EXCEPTION,
								format!("Max entries count limit exceeded: {}", list.len()),
							));
						}
					}
				}
				Ok(ZipContent::new(this.clone(), list))
			}
		}) {
			Ok(v) => Ok(v),
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let file = this_ref.file.as_ref().expect("NPE: file");
				let mut msg = JStr::from("Error opening zip file: ");
				msg = msg.concat(&file.get_absolute_path());
				Err(fallback_exception::new(msg, e))
			}
			Err(e) => e.rethrow(),
		}
	}
}

impl Closeable for FallbackZipParser {
	/// Java `@Override public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		if let Some(zip_file) = self.zip_file.as_mut() {
			// JAVA: zipFile.close();
			let _ = zip_file;
			todo!("FallbackZipParser.java:107: needs java.util.zip.ZipFile.close() (no Rust type for ZipFile yet)")
		}
		Ok(())
	}
}
