// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/ZipReader.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.File`, `InputStream`,
// `Closeable`, `FileNotFoundException`). Same shapes as the other jadx-zip files: `File` as an owned
// value (`exists()`, `get_absolute_path()`, `get_name()`, `get_path()`), `InputStream` as
// `Box<dyn InputStream>` with `Closeable::close(&mut self) -> JResult<()>`.
use jadx_java::java::exceptions::{java_try, throw, JResult, JavaThrowable, EXCEPTION, IO_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::io::{Closeable, File, InputStream};
use jadx_java::java::util::HashSet;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::zip::fallback::fallback_exception::FALLBACK_EXCEPTION;
use crate::zip::fallback::fallback_zip_parser::FallbackZipParser;
use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::i_zip_parser::IZipParser;
use crate::zip::parser::jadx_zip_parser::JadxZipParser;
use crate::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use crate::zip::security::jadx_zip_security::JadxZipSecurity;
use crate::zip::zip_content::ZipContent;
use crate::zip::zip_reader_flags::ZipReaderFlags;
use crate::zip::zip_reader_options::ZipReaderOptions;

/// Jadx wrapper to provide custom zip parser (`JadxZipParser`)
/// with fallback to default Java implementation.
///
/// TYPES.tsv: scope `value`, equality `identity`. Field type from OWNERSHIP.tsv.
pub struct ZipReader {
	options: ZipReaderOptions,
}

impl ZipReader {
	/// Java `public ZipReader()`.
	pub fn new() -> ZipReader {
		ZipReader::new_zip_reader_options(ZipReaderOptions::get_default())
	}

	/// Java `public ZipReader(Set<ZipReaderFlags> flags)`.
	pub fn new_set(flags: HashSet<ZipReaderFlags>) -> ZipReader {
		let security: Shared<dyn IJadxZipSecurity> = Shared::new(JadxZipSecurity::new()).upcast(|a| a as _);
		ZipReader::new_zip_reader_options(ZipReaderOptions::new(security, flags))
	}

	/// Java `public ZipReader(IJadxZipSecurity security)`.
	pub fn new_i_jadx_zip_security(security: Shared<dyn IJadxZipSecurity>) -> ZipReader {
		ZipReader::new_zip_reader_options(ZipReaderOptions::new(security, ZipReaderFlags::none()))
	}

	/// Java `public ZipReader(ZipReaderOptions options)`.
	pub fn new_zip_reader_options(options: ZipReaderOptions) -> ZipReader {
		ZipReader { options }
	}

	/// Java `public ZipContent open(File zipFile) throws IOException`.
	pub fn open(&self, zip_file: &File) -> JResult<ZipContent> {
		if !zip_file.exists() {
			// JAVA: throw new FileNotFoundException(zipFile.getAbsolutePath());
			let _ = zip_file.get_absolute_path();
			todo!("ZipReader.java:45: needs crate::java::exceptions::FILE_NOT_FOUND_EXCEPTION (java.io.FileNotFoundException)")
		}
		match java_try(|| {
			// JAVA: JadxZipParser jadxParser = new JadxZipParser(zipFile, options);
			let jadx_parser: Shared<JadxZipParser> = Shared::new(JadxZipParser::new(zip_file.clone(), &self.options));
			// JAVA: IZipParser detectedParser = detectParser(zipFile, jadxParser);
			let detected_parser: Shared<dyn IZipParser> = self.detect_parser(zip_file, jadx_parser)?;
			// JAVA: return detectedParser.open();
			let this = detected_parser.clone();
			let r = detected_parser.get().open(this);
			r
		}) {
			Ok(v) => Ok(v),
			// JAVA: catch (FallbackException e) { throw e; }
			Err(e) if e.is_instance_of(&FALLBACK_EXCEPTION) => Err(e),
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				if self.options.get_flags().contains(&ZipReaderFlags::DONT_USE_FALLBACK) {
					// JAVA: "Failed to open zip: " + zipFile  (File.toString() = getPath())
					let msg = JStr::from("Failed to open zip: ").concat(&zip_file.get_path());
					return Err(JavaThrowable::new(&IO_EXCEPTION, msg).with_cause(e));
				}
				// switch to fallback parser
				let fallback: Shared<dyn IZipParser> =
					Shared::new(self.build_fallback_parser(zip_file)?).upcast(|a| a as _);
				let this = fallback.clone();
				let r = fallback.get().open(this);
				r
			}
			Err(e) => e.rethrow(),
		}
	}

	/// Visit valid entries in a zip file.
	/// Return not null value from visitor to stop iteration.
	///
	/// Java `public <R> @Nullable R visitEntries(File file, Function<IZipEntry, R> visitor)`;
	/// a Java `null` result is `None`.
	pub fn visit_entries<R>(&self, file: &File, mut visitor: impl FnMut(&Shared<dyn IZipEntry>) -> Option<R>) -> Option<R> {
		match java_try(|| {
			// JAVA: try (ZipContent content = open(file)) { ... }
			let mut content = self.open(file)?;
			let body = java_try(|| {
				for entry in content.get_entries() {
					let result = visitor(entry);
					if result.is_some() {
						return Ok(result);
					}
				}
				Ok(None)
			});
			// try-with-resources: close always runs; a close failure after a body failure is
			// suppressed (Java `addSuppressed`), so the body's exception wins.
			let close_result = content.close();
			match body {
				Ok(v) => {
					close_result?;
					Ok(v)
				}
				Err(e) => Err(e),
			}
		}) {
			Ok(v) => v,
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let msg = JStr::from("Failed to process zip file: ").concat(&file.get_absolute_path());
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg).with_cause(e))
			}
			Err(e) => {
				let _: JResult<()> = e.rethrow();
				unreachable!("non-Exception throwable is unchecked and unwinds in rethrow")
			}
		}
	}

	/// Java `public void readEntries(File file, BiConsumer<IZipEntry, InputStream> visitor)`.
	pub fn read_entries(&self, file: &File, mut visitor: impl FnMut(&Shared<dyn IZipEntry>, &mut dyn InputStream)) {
		self.visit_entries(file, |entry: &Shared<dyn IZipEntry>| -> Option<()> {
			// Guard dropped at end of statement: the visitor may reach the same entry.
			let is_directory = entry.get().is_directory();
			if !is_directory {
				match java_try(|| {
					// JAVA: try (InputStream in = entry.getInputStream()) { visitor.accept(entry, in); }
					let mut in_: Box<dyn InputStream> = entry.get().get_input_stream();
					let body = java_try(|| {
						visitor(entry, &mut *in_);
						Ok(())
					});
					let close_result = in_.close();
					match body {
						Ok(()) => close_result,
						Err(e) => Err(e),
					}
				}) {
					Ok(()) => {}
					// JAVA: catch (Exception e)
					Err(e) if e.is_instance_of(&EXCEPTION) => {
						let entry_str = entry.get().to_jstring();
						let msg = JStr::from("Failed to process zip entry: ").concat(&entry_str);
						throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg).with_cause(e))
					}
					Err(e) => {
						let _: JResult<()> = e.rethrow();
						unreachable!("non-Exception throwable is unchecked and unwinds in rethrow")
					}
				}
			}
			None
		});
	}

	/// Java `public ZipReaderOptions getOptions()`.
	pub fn get_options(&self) -> &ZipReaderOptions {
		&self.options
	}

	/// Java `private IZipParser detectParser(File zipFile, JadxZipParser jadxParser) throws IOException`.
	fn detect_parser(&self, zip_file: &File, jadx_parser: Shared<JadxZipParser>) -> JResult<Shared<dyn IZipParser>> {
		if zip_file.get_name().ends_with(&JStr::from(".apk"))
			|| self.options.get_flags().contains(&ZipReaderFlags::DONT_USE_FALLBACK)
		{
			return Ok(jadx_parser.upcast(|a| a as _));
		}
		let can_open = jadx_parser.get().can_open();
		if !can_open {
			return Ok(Shared::new(self.build_fallback_parser(zip_file)?).upcast(|a| a as _));
		}
		// default
		if self.options.get_flags().contains(&ZipReaderFlags::FALLBACK_AS_DEFAULT) {
			return Ok(Shared::new(self.build_fallback_parser(zip_file)?).upcast(|a| a as _));
		}
		Ok(jadx_parser.upcast(|a| a as _))
	}

	/// Java `private FallbackZipParser buildFallbackParser(File zipFile) throws IOException`.
	fn build_fallback_parser(&self, zip_file: &File) -> JResult<FallbackZipParser> {
		FallbackZipParser::new(zip_file.clone(), &self.options)
	}
}
