// Ported from jadx-core/src/main/java/jadx/core/deobf/FileTypeDetector.java

use std::sync::{LazyLock, Mutex};

use crate::core::utils::file_signature::{self, FileSignature};
use crate::core::utils::string_utils;
use crate::java::exceptions::{java_try, JResult, EXCEPTION};
use crate::java::io::ByteArrayInputStream;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::list::JList;
use crate::java::xml::dom::DocumentBuilderFactory;

/// `public class FileTypeDetector` — only static members.
pub struct FileTypeDetector;

// JAVA: private static final Pattern DOCTYPE_PATTERN =
//     Pattern.compile("\\s*<!doctype *(\\w+)[ >]", Pattern.CASE_INSENSITIVE);
// No regex engine in crate::java; the pattern is matched by `doctype_pattern_looking_at` below,
// which reproduces `Matcher.lookingAt()` + `group(1)` for exactly this pattern.
const DOCTYPE_PATTERN: &str = "\\s*<!doctype *(\\w+)[ >]";

// JAVA: private static final List<FileSignature> FILE_SIGNATURES = new ArrayList<>();
// JAVA: static mutable list, appended to by the public static `register`. Its only caller is the
// static initializer below, so it stays a process-wide static (not a RootNode field).
static FILE_SIGNATURES: LazyLock<Mutex<JList<FileSignature>>> = LazyLock::new(|| {
	let mut list = JList::new();
	static_init(&mut list);
	Mutex::new(list)
});

/// JAVA: `static { register(...); ... }` — `register` would re-enter the `LazyLock`, so the
/// initializer adds to the list under construction with `register`'s exact body.
fn static_init(list: &mut JList<FileSignature>) {
	let mut register = |file_type: &str, signature: &str| {
		list.add(FileSignature::new(JStr::from(file_type), JStr::from(signature)));
	};
	register("png", "89 50 4E 47");
	register("jpg", "FF D8 FF");
	register("gif", "47 49 46 38");
	register("webp", "52 49 46 46 ?? ?? ?? ?? 57 45 42 50 56 50 38");
	register("bmp", "42 4D");
	register("bmp", "42 41");
	register("bmp", "43 49");
	register("bmp", "43 50");
	register("bmp", "49 43");
	register("bmp", "50 54");
	register("mp4", "00 00 00 ?? 66 74 79 70 69 73 6F 36");
	register("mp4", "00 00 00 ?? 66 74 79 70 6D 70 34 32");
	register("m4a", "00 00 00 ?? 66 74 79 70 4D 34 41 20");
	register("mp3", "49 44 33");
	register("ogg", "4F 67 67 53");
	register("wav", "52 49 46 46 ?? ?? ?? ?? 57 41 56 45");
	register("ttf", "00 01 00 00");
	register("ttc", "74 74 63 66");
	register("otf", "4F 54 54 4F");
	register("xml", "03 00 08 00");
}

/// `public static void register(String fileType, String signature)`
pub fn register(file_type: JStr, signature: JStr) {
	FILE_SIGNATURES.lock().unwrap().add(FileSignature::new(file_type, signature));
}

/// `private static String detectByHeaders(byte[] data)`
fn detect_by_headers(data: &[i8]) -> Option<JStr> {
	let sigs = FILE_SIGNATURES.lock().unwrap();
	for sig in sigs.iter() {
		if file_signature::matches(sig, data) {
			if sig.get_file_type() == "png" && is_nine_patch(data) {
				return Some(JStr::from(".9.png"));
			}
			return Some(JStr::from(".").concat(&sig.get_file_type()));
		}
	}
	None
}

/// `public static String detectFileExtension(byte[] data)`
pub fn detect_file_extension(data: &[i8]) -> Option<JStr> {
	// detect ext by headers
	let ext_by_headers = detect_by_headers(data);
	if !string_utils::is_empty(ext_by_headers.as_ref()) {
		return ext_by_headers;
	}

	// detect ext by readable text
	// JAVA: new String(data, StandardCharsets.UTF_8) — malformed input becomes U+FFFD.
	let bytes: Vec<u8> = data.iter().map(|&b| b as u8).collect();
	let text = JStr::from(String::from_utf8_lossy(&bytes).into_owned());
	if text.starts_with(&JStr::from("-----BEGIN CERTIFICATE-----")) {
		return Some(JStr::from(".cer"));
	}
	if text.starts_with(&JStr::from("-----BEGIN PRIVATE KEY-----")) {
		return Some(JStr::from(".key"));
	}
	if text.contains(&JStr::from("<html>")) {
		return Some(JStr::from(".html"));
	}
	// JAVA: Matcher m = DOCTYPE_PATTERN.matcher(text); if (m.lookingAt()) { ... }
	if let Some(group1) = doctype_pattern_looking_at(&text) {
		// JAVA: m.group(1).toLowerCase() — group 1 is `\w+` (ASCII only), so ASCII lowercasing
		// is exact.
		return Some(JStr::from(".").concat(&ascii_to_lower_case(&group1)));
	}

	// JAVA: try { ... } catch (Exception ignored) { }
	match java_try(|| detect_by_xml_root(data)) {
		Ok(ext) => return Some(ext),
		Err(e) if e.is_instance_of(&EXCEPTION) => {}
		Err(e) => {
			let _: JResult<()> = e.rethrow();
		}
	}

	let _ = DOCTYPE_PATTERN;
	None
}

/// Body of the Java `try` block in `detectFileExtension`; the caller runs it under `java_try`
/// and ignores any `Exception` (checked or unchecked).
fn detect_by_xml_root(data: &[i8]) -> JResult<JStr> {
	let mut factory = DocumentBuilderFactory::new_instance();
	factory.set_namespace_aware(true);
	factory.set_feature("http://apache.org/xml/features/disallow-doctype-decl", true)?;
	factory.set_feature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false)?;
	factory.set_feature("http://xml.org/sax/features/external-general-entities", false)?;
	factory.set_feature("http://xml.org/sax/features/external-parameter-entities", false)?;
	factory.set_x_include_aware(false);
	factory.set_expand_entity_references(false);

	let builder = factory.new_document_builder()?;
	let doc = builder.parse(&mut ByteArrayInputStream::new(data.to_vec()))?;
	let root_tag = doc.get_document_element().get_node_name();

	if JStr::from("svg").equals_ignore_case(&root_tag) {
		return Ok(JStr::from(".svg"));
	}
	if JStr::from("plist").equals_ignore_case(&root_tag) {
		return Ok(JStr::from(".plist"));
	}
	if JStr::from("kml").equals_ignore_case(&root_tag) {
		return Ok(JStr::from(".kml"));
	}
	Ok(JStr::from(".xml"))
}

/// `Matcher.lookingAt()` for `\s*<!doctype *(\w+)[ >]` with `CASE_INSENSITIVE` (ASCII-only case
/// folding, no `UNICODE_CHARACTER_CLASS`): returns `group(1)` on a match anchored at index 0.
/// The pattern needs no backtracking: `\s*` is followed by `<`, and `\w+` by `[ >]` (non-`\w`).
fn doctype_pattern_looking_at(text: &JStr) -> Option<JStr> {
	let s = text.as_utf16();
	let mut i = 0usize;
	// \s* — Java \s is [ \t\n\x0B\f\r]
	while i < s.len() && matches!(s[i], 0x20 | 0x09 | 0x0A | 0x0B | 0x0C | 0x0D) {
		i += 1;
	}
	// "<!doctype", case-insensitive (ASCII)
	for &c in "<!doctype".as_bytes() {
		if i >= s.len() || ascii_lower(s[i]) != c as u16 {
			return None;
		}
		i += 1;
	}
	// " *"
	while i < s.len() && s[i] == 0x20 {
		i += 1;
	}
	// (\w+) — Java \w is [a-zA-Z_0-9]
	let start = i;
	while i < s.len() && is_word_char(s[i]) {
		i += 1;
	}
	if i == start {
		return None;
	}
	let end = i;
	// [ >]
	if i >= s.len() || !(s[i] == 0x20 || s[i] == '>' as u16) {
		return None;
	}
	Some(text.substring(start as i32, end as i32))
}

fn is_word_char(c: u16) -> bool {
	(c >= 'a' as u16 && c <= 'z' as u16)
		|| (c >= 'A' as u16 && c <= 'Z' as u16)
		|| (c >= '0' as u16 && c <= '9' as u16)
		|| c == '_' as u16
}

fn ascii_lower(c: u16) -> u16 {
	if c >= 'A' as u16 && c <= 'Z' as u16 {
		c + 0x20
	} else {
		c
	}
}

fn ascii_to_lower_case(s: &JStr) -> JStr {
	let mut sb = JStrBuilder::new();
	for c in s.units().iter() {
		sb.append_char(ascii_lower(c));
	}
	sb.build()
}

/// `private static int readInt(byte[] data, int offset)`
fn read_int(data: &[i8], offset: i32) -> i32 {
	// JAVA: ArrayIndexOutOfBounds on a negative/too-large offset -> indexing panic.
	((data[offset as usize] as i32 & 0xFF) << 24)
		| ((data[offset.wrapping_add(1) as usize] as i32 & 0xFF) << 16)
		| ((data[offset.wrapping_add(2) as usize] as i32 & 0xFF) << 8)
		| (data[offset.wrapping_add(3) as usize] as i32 & 0xFF)
}

/// `private static boolean isNinePatch(byte[] data)`
fn is_nine_patch(data: &[i8]) -> bool {
	let mut offset: i32 = 8;
	while offset.wrapping_add(8) < data.len() as i32 {
		let chunk_length = read_int(data, offset);
		let chunk_type = read_int(data, offset.wrapping_add(4));
		if chunk_type == 0x6e705463 {
			// 'npTc'
			return true;
		}
		offset = offset.wrapping_add(8i32.wrapping_add(chunk_length).wrapping_add(4)); // chunk + data + CRC
	}
	false
}
