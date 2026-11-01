// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/fallback/FallbackZipParser.java

// `java.util.zip.ZipFile` / `ZipEntry` are the `jadx_java::java::util::zip` shims; `java.io`
// types (`File`, `InputStream`, `BufferedInputStream`, `Closeable`) are `jadx_java::java::io`.
// `InputStream` is `Box<dyn InputStream>`, `Closeable` is `fn close(&mut self) -> JResult<()>`.
//
// `LOG` (slf4j) is `tracing`, per PORTING.md (`LOG.warn` -> `tracing::warn!`).
use jadx_java::java::exceptions::{java_try, throw, JResult, JavaThrowable, EXCEPTION, ILLEGAL_STATE_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::io::{BufferedInputStream, Closeable, File, InputStream};
use jadx_java::java::util::zip::ZipFile;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::hash::identity_hash_stand_in;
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
			let zip_file: ZipFile = ZipFile::new(file.to_path())?;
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
			// JAVA: return is.readAllBytes();
			let body: JResult<Box<[i8]>> = java_try(|| is.read_all_bytes().map(|v| v.into_boxed_slice()));
			// JAVA: is.close() (try-with-resources)
			let close_result: JResult<()> = java_try(|| is.close());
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
		let zip_file = self.zip_file.as_ref().expect("NPE: zipFile");
		let entry_stream: Box<dyn InputStream> = zip_file.get_input_stream(entry.get_zip_entry())?;
		let stream: Box<dyn InputStream>;
		if self.use_limited_data_stream {
			stream = Box::new(LimitedInputStream::new(entry_stream, entry.get_uncompressed_size()));
		} else {
			stream = entry_stream;
		}
		// JAVA: return new BufferedInputStream(stream);
		Ok(Box::new(BufferedInputStream::new(stream)))
	}

	/// Java `public File getZipFile()`: returns the `file` field.
	// JAVA: `file` is null only if the constructor threw, in which case no object exists;
	// OWNERSHIP.tsv types it `Option<File>`, so the never-taken null path is an NPE stand-in.
	pub fn get_zip_file(&self) -> File {
		self.file.clone().expect("NPE: file")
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
			// the same object as `this`. `Shared::downcast` never borrows the object, so it is safe
			// while the caller holds the guard it used to reach `open`.
			let this_parser: Shared<FallbackZipParser> = this
				.downcast::<FallbackZipParser>(|_| unreachable!("Shared::downcast does not call as_any"))
				.expect("FallbackZipParser.open: `this` is not this FallbackZipParser");
			{
				// JAVA: Enumeration<? extends ZipEntry> entries = zipFile.entries();
				let zip_file = this_ref.zip_file.as_ref().expect("NPE: zipFile");
				let mut entries = zip_file.entries();
				// JAVA: while (entries.hasMoreElements())
				while entries.has_more_elements() {
					let next = entries.next_element();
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
				// The caller holds this parser's guard, so `toString()` goes through `this_ref`
				// rather than `this.get_ref()` (which would panic on a duplicate entry).
				Ok(ZipContent::new_with_parser_text(this.clone(), list, || Closeable::to_jstring(this_ref)))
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
			zip_file.close()?;
		}
		Ok(())
	}

	/// Java `Object.toString()` (not overridden): `jadx.zip.fallback.FallbackZipParser@<hex identity
	/// hash>`. Reached by `ZipContent`'s `Found duplicate entry` warning through the
	/// `dyn IZipParser` (`Closeable::to_jstring`). JAVA-NONDET: the identity hash differs per JVM
	/// run; same address-based stand-in as the `Closeable` default, with this class's name
	/// (DIVERGENCES.md "identity hash").
	fn to_jstring(&self) -> JStr {
		let addr = self as *const Self as *const () as usize;
		JStr::from(format!(
			"jadx.zip.fallback.FallbackZipParser@{}",
			int_to_hex_string(identity_hash_stand_in(addr))
		))
	}
}
