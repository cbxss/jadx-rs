// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/ZipContent.java

// `ZipContent implements Closeable` is ported as `impl Closeable for ZipContent` (forwarding to the
// inherent `close()` / `to_jstring()`, so callers need not import the trait). The parser's
// `toString()` (needed by `LOG.warn`) is `Closeable::to_jstring` on the `dyn IZipParser`.
//
// `LOG` (slf4j) is `tracing`, per PORTING.md (`log.warn` -> `tracing::warn!`).
use jadx_java::java::exceptions::JResult;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::hash::identity_hash_stand_in;
use jadx_java::java::io::Closeable;
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::i_zip_parser::IZipParser;

/// Java `public class ZipContent implements Closeable`.
///
/// Fields (OWNERSHIP.tsv: all `final`, scope `value`):
/// - `zipParser: IZipParser`: TYPES.tsv gives `identity` equality, and the caller passes its own
///   `this` (`new ZipContent(this, entries)`), so the parser is aliased by its entries and by
///   `ZipContent`. It is a `Shared<dyn IZipParser>` handle (PORTING.md: identity non-arena object).
/// - `entries: List<IZipEntry>`: the entry objects are shared with `entriesMap` (the same object is
///   in both), so each is a `Shared<dyn IZipEntry>` handle (see the convention in
///   `i_zip_entry.rs`). `getEntries()` returns the live list as a slice.
/// - `entriesMap: Map<String, IZipEntry>`: `java_util::HashMap<JStr, Shared<dyn IZipEntry>>`.
pub struct ZipContent {
	zip_parser: Shared<dyn IZipParser>,
	entries: Vec<Shared<dyn IZipEntry>>,
	entries_map: HashMap<JStr, Shared<dyn IZipEntry>>,
}

impl ZipContent {
	/// Java `public ZipContent(IZipParser zipParser, List<IZipEntry> entries)`.
	/// Single constructor, not overloaded in OVERLOADS.tsv, so `new`.
	pub fn new(zip_parser: Shared<dyn IZipParser>, entries: Vec<Shared<dyn IZipEntry>>) -> ZipContent {
		// JAVA: this.zipParser = zipParser; this.entries = entries;
		// JAVA: this.entriesMap = buildNameMap(zipParser, entries);
		let entries_map = build_name_map(&zip_parser, &entries);
		ZipContent { zip_parser, entries, entries_map }
	}

	/// Java `public List<IZipEntry> getEntries()`: returns the internal list (live view).
	pub fn get_entries(&self) -> &[Shared<dyn IZipEntry>] {
		&self.entries
	}

	/// Java `public @Nullable IZipEntry searchEntry(String fileName)`.
	/// Returns the same object as in `entries` (handle clone).
	pub fn search_entry(&self, file_name: &JStr) -> Option<Shared<dyn IZipEntry>> {
		self.entries_map.get(file_name).cloned()
	}

	/// Java `@Override public void close() throws IOException { zipParser.close(); }` (`Closeable`).
	pub fn close(&mut self) -> JResult<()> {
		// JAVA: zipParser.close();
		self.zip_parser.get().close()
	}

	/// Java `Object.toString()` (ZipContent does not override it): `getClass().getName() + "@" +
	/// hex(identityHash)`.
	pub fn to_jstring(&self) -> JStr {
		// JAVA-NONDET: the identity hash differs per JVM run; this stand-in is the object address
		// (DIVERGENCES.md "identity hash").
		let hash = identity_hash_stand_in(self as *const ZipContent as usize);
		JStr::from(format!("jadx.zip.ZipContent@{}", int_to_hex_string(hash)).as_str())
	}
}

/// Java `implements Closeable`.
impl Closeable for ZipContent {
	fn close(&mut self) -> JResult<()> {
		ZipContent::close(self)
	}

	fn to_jstring(&self) -> JStr {
		ZipContent::to_jstring(self)
	}
}

/// Java `private static Map<String, IZipEntry> buildNameMap(IZipParser zipParser, List<IZipEntry> entries)`.
fn build_name_map(zip_parser: &Shared<dyn IZipParser>, entries: &[Shared<dyn IZipEntry>]) -> HashMap<JStr, Shared<dyn IZipEntry>> {
	// JAVA: new HashMap<>(entries.size())
	let mut map: HashMap<JStr, Shared<dyn IZipEntry>> = HashMap::with_capacity(entries.len());
	for entry in entries {
		// JAVA: String name = entry.getName();
		let name = entry.get().get_name();
		// JAVA: IZipEntry prevEntry = map.put(name, entry);
		let prev_entry = map.insert(name.clone(), entry.clone());
		if prev_entry.is_some() {
			// JAVA: LOG.warn("Found duplicate entry: {} in {}", name, zipParser);
			// `{}` on the parser is its `toString()` (`Closeable::to_jstring` of the implementor):
			//   tracing::warn!("Found duplicate entry: {} in {}", name, zip_parser.get().to_jstring());
			// NOTE (design gap): every caller of `ZipContent::new` runs inside `IZipParser::open`,
			// whose caller holds the parser's guard (`detected_parser.get().open(this)` in
			// zip_reader.rs, `parser.get().open(..)` in jadx_zip_parser.rs). `zip_parser.get()` here
			// would re-lock that non-reentrant mutex and deadlock. Needs either a non-locking
			// accessor on `Shared` or the parser text passed into `new` by the implementor.
			let _ = zip_parser;
			todo!("ZipContent.java:32: parser toString() for LOG.warn(\"Found duplicate entry\") would re-lock the IZipParser guard held by the open() caller (needs Shared::try_get or parser text passed in)")
		}
	}
	map
}
