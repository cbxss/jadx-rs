// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/intellij/MigrationMapFileReader.java
//! `public final class MigrationMapFileReader` (private constructor) → free functions. Reads an
//! IntelliJ migration map (`<migrationMap>` with `<name>`/`<order>`/`<description>` metadata and
//! `<entry oldName=".." newName=".." type="class|package"/>` rows) through StAX.
//!
//! Overloads named by OwnershipGen's rule: `read(Reader, MappingVisitor)` →
//! `read_reader_mapping_visitor`, `read(Reader, String, String, MappingVisitor)` →
//! `read_reader_string_string_mapping_visitor`, the private `read(BufferedReader, String,
//! String, MappingVisitor)` → `read_buffered_reader_string_string_mapping_visitor`. Java's
//! `Reader` is the shared-core `BufferedReader` (as for every mapping-io reader), so the
//! `reader instanceof BufferedReader` wrap is a no-op. The private `CustomBufferedReader` (a
//! `BufferedReader` whose `close()` does nothing) only keeps the StAX reader from closing the
//! multi-pass `CharArrayReader`; nothing is ever closed here, so it has no Rust counterpart:
//! each pass reads the char buffer directly.
//!
//! StAX: `XMLInputFactory.newInstance().createXMLStreamReader(reader)` is the JDK's built-in
//! SJSXP (`XMLStreamReaderImpl` over Xerces' `XMLNSDocumentScannerImpl`). `crate::java::xml`
//! only has the DOM subset, and a DOM can't reproduce the streaming behavior that reaches
//! mapping-io's output (visits made before a later well-formedness error, `getLocation()` line
//! numbers in its `IOException` texts), so the private [`XmlStreamReader`] below re-implements
//! the part of the JDK 25 scanner this reader touches: the scanner drivers (XML declaration at
//! creation, prolog, content, trailing misc), the entity-scanner primitives on Xerces' chunked
//! buffer (64 chars until the XML declaration is done, then up to 8192) with its line/column
//! bookkeeping and quirks (`scanChar` of a newline leaves the column at 2, a lone `\r` in a
//! newline run counts twice against the column unless the run ends one char before the end of
//! the chunk, `<?xmlfoo` keeps the 5 skipped columns, a `prefix:` ending the input checks the
//! stale buffer char after it), namespace binding, and the fatal-error texts
//! (`XMLMessages.properties` through `MessageFormat`; XMLNS-domain keys in the
//! `domain#key?args` fallback form), thrown as
//! `XMLStreamException("ParseError at [row,col]:[r,c]\nMessage: ..")`. Character data, comments
//! and PIs are scanned for well-formedness only (their events carry no data here). Checked
//! against JDK 25 with jshell: `testdata/MigrationMapFileReaderDump.jsh` (reader level, real
//! mapping-io 0.8.0), `testdata/StaxProbe.jsh` (stream level), and ~10k generated documents
//! (mutated, LF/CR/CRLF, across chunk boundaries) diffed the same way.
//!
//! Known differences from SJSXP (none reachable from a well-formed migration map without a
//! DTD): the input is read from the caller's reader at creation (a reader `IOException` is
//! thrown by `createXMLStreamReader`, as the shared-core `BufferedReader` decodes everything on
//! its first read anyway); `version="1.1"` keeps the XML 1.0 scanner (Java switches to the XML
//! 1.1 name/NEL rules); an external DTD is never fetched (Java tries to and, as `isValidating`
//! is false, continues when it can't be read); the internal DTD subset is only skipped, keeping
//! `<!ENTITY name "value">` general entities, which expand in attribute values (errors located
//! at the reference, not inside the entity) and are ignored in content (Java scans their
//! replacement text as content); parameter entity references are not expanded, and most DTD
//! syntax errors report `MSG_MARKUP_NOT_RECOGNIZED_IN_DTD`.

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ThrowableClass, EXCEPTION, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, NULL_POINTER_EXCEPTION,
	RUNTIME_EXCEPTION,
};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::format::intellij::migration_map_constants::{MISSING_NAME, ORDER_KEY};
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

/// `javax.xml.stream.XMLStreamException` (checked; `extends Exception`).
pub static XML_STREAM_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "javax.xml.stream.XMLStreamException", parent: Some(&EXCEPTION) };
/// `java.util.NoSuchElementException` (`XMLStreamReader.next()` past the end).
static NO_SUCH_ELEMENT_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "java.util.NoSuchElementException", parent: Some(&RUNTIME_EXCEPTION) };

/// `public static void read(Reader reader, MappingVisitor visitor) throws IOException`
pub fn read_reader_mapping_visitor(reader: &mut BufferedReader<'_>, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_reader_string_string_mapping_visitor(reader, &NS_SOURCE_FALLBACK, &NS_TARGET_FALLBACK, visitor)
}

/// `public static void read(Reader reader, String sourceNs, String targetNs, MappingVisitor
/// visitor) throws IOException`
pub fn read_reader_string_string_mapping_visitor(
	reader: &mut BufferedReader<'_>,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	// BufferedReader br = reader instanceof BufferedReader ? (BufferedReader) reader : new BufferedReader(reader);
	read_buffered_reader_string_string_mapping_visitor(reader, source_ns, target_ns, visitor)
}

/// `private static void read(BufferedReader reader, String sourceNs, String targetNs,
/// MappingVisitor visitor) throws IOException`: `catch (XMLStreamException e) { throw new
/// IOException(e); }` (message = `e.toString()`).
fn read_buffered_reader_string_string_mapping_visitor(
	reader: &mut BufferedReader<'_>,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	match read0(reader, source_ns, target_ns, visitor) {
		Err(e) if e.is_instance_of(&XML_STREAM_EXCEPTION) => {
			Err(JavaThrowable::new(&IO_EXCEPTION, e.to_string()).with_cause(e))
		}
		r => r,
	}
}

/// `private static void read0(BufferedReader reader, String sourceNs, String targetNs,
/// MappingVisitor visitor) throws XMLStreamException, IOException`
fn read0(
	reader: &mut BufferedReader<'_>,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	// `CharArrayReader parentReader`: the buffered input of a multi-pass read.
	let mut parent_reader: Option<Vec<u16>> = None;

	if visitor.get_flags().contains(MappingFlag::NeedsMultiplePasses) {
		let mut buffer = vec![0u16; 100_000];
		let mut pos: i32 = 0;

		loop {
			let remaining = buffer.len() as i32 - pos;
			let len = reader.read_char_arr_int_int(&mut buffer, pos, remaining)?;
			if len < 0 {
				break;
			}
			pos += len;

			if pos as usize == buffer.len() {
				// buffer = Arrays.copyOf(buffer, buffer.length * 2);
				let new_len = buffer.len() * 2;
				buffer.resize(new_len, 0);
			}
		}

		buffer.truncate(pos as usize);
		parent_reader = Some(buffer); // reader = new CustomBufferedReader(parentReader);
	}

	// XMLInputFactory factory = XMLInputFactory.newInstance();
	let target_namespaces = [target_ns.clone()]; // Collections.singletonList(targetNs)

	loop {
		let mut xml_reader = match &parent_reader {
			Some(chars) => XmlStreamReader::create(chars.clone())?,
			None => XmlStreamReader::create_from_reader(reader)?,
		};
		let visit_header = visitor.visit_header()?;

		if visit_header {
			visitor.visit_namespaces(source_ns, &target_namespaces)?;
		}

		if visitor.visit_content()? {
			let mut depth = 0;

			while xml_reader.has_next() {
				let event = xml_reader.next()?;

				match event {
					START_ELEMENT => {
						let mut name = xml_reader.get_local_name();

						if depth != (if name == "migrationMap" { 0 } else { 1 }) {
							return Err(io_exception(format!(
								"unexpected depth at line {}",
								xml_reader.get_location_line_number()
							)));
						}

						depth += 1;

						if name == "name" || name == "order" || name == "description" {
							if visit_header {
								let value = xml_reader.get_attribute_value(None, "value");

								if name == "order" {
									name = ORDER_KEY.clone();
								}

								// if (!name.equals("name") || !value.equals(MigrationMapConstants.MISSING_NAME))
								let missing_name = name == "name"
									&& match &value {
										Some(v) => *v == *MISSING_NAME,
										None => throw(JavaThrowable::new(
											&NULL_POINTER_EXCEPTION,
											"Cannot invoke \"String.equals(Object)\" because \"value\" is null",
										)),
									};

								if !missing_name {
									visitor.visit_metadata(&name, value.as_ref())?;
								}
							}
						} else if name == "entry" {
							let type_ = xml_reader.get_attribute_value(None, "type");

							let Some(type_) = type_.filter(|t| !t.is_empty()) else {
								return Err(io_exception(format!(
									"missing/empty type attribute at line {}",
									xml_reader.get_location_line_number()
								)));
							};

							if type_ == "package" {
								continue; // TODO: support
							} else if type_ != "class" {
								return Err(io_exception(format!(
									"unexpected entry type {} at line {}",
									type_,
									xml_reader.get_location_line_number()
								)));
							}

							let src_name = xml_reader.get_attribute_value(None, "oldName");
							let dst_name = xml_reader.get_attribute_value(None, "newName");

							let Some(src_name) = src_name.filter(|s| !s.is_empty()) else {
								return Err(io_exception(format!(
									"missing/empty oldName attribute at line {}",
									xml_reader.get_location_line_number()
								)));
							};

							let Some(dst_name) = dst_name.filter(|s| !s.is_empty()) else {
								return Err(io_exception(format!(
									"missing/empty newName attribute at line {}",
									xml_reader.get_location_line_number()
								)));
							};

							let src_name = replace_dots(&src_name);
							let dst_name = replace_dots(&dst_name);

							if visitor.visit_class(&src_name)? {
								visitor.visit_dst_name(MappedElementKind::Class, 0, &dst_name)?;
								visitor.visit_element_content(MappedElementKind::Class)?;
							}
						}
					}
					END_ELEMENT => {
						depth -= 1;
					}
					_ => {}
				}
			}
		}

		if visitor.visit_end()? {
			// if (parentReader != null) ((CustomBufferedReader) reader).forceClose(); — closes
			// the CharArrayReader only
			return Ok(());
		}

		if parent_reader.is_none() {
			throw(JavaThrowable::new(
				&ILLEGAL_STATE_EXCEPTION,
				"repeated visitation requested without NEEDS_MULTIPLE_PASSES",
			));
		}

		// parentReader.reset(); reader = new CustomBufferedReader(parentReader);
	}
}

fn io_exception(message: String) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, message)
}

/// `String.replace('.', '/')`.
fn replace_dots(s: &JStr) -> JStr {
	let units: Vec<u16> = s.as_utf16().iter().map(|&c| if c == b'.' as u16 { b'/' as u16 } else { c }).collect();
	JStr::from_utf16(&units)
}

// ---------------------------------------------------------------------------------------------
// SJSXP subset (JDK 25 `XMLStreamReaderImpl` + `XMLNSDocumentScannerImpl`)
// ---------------------------------------------------------------------------------------------

/// `XMLStreamConstants`.
const START_ELEMENT: i32 = 1;
const END_ELEMENT: i32 = 2;
const PROCESSING_INSTRUCTION: i32 = 3;
const CHARACTERS: i32 = 4;
const COMMENT: i32 = 5;
const START_DOCUMENT: i32 = 7;
const END_DOCUMENT: i32 = 8;
const ENTITY_REFERENCE: i32 = 9;
const DTD: i32 = 11;

const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;

const XML_URI: &str = "http://www.w3.org/XML/1998/namespace";
const XMLNS_URI: &str = "http://www.w3.org/2000/xmlns/";
/// `XMLMessageFormatter.XMLNS_DOMAIN`: SJSXP registers no formatter for it, so
/// `XMLErrorReporter` builds `domain#key?arg0&arg1..`.
const XMLNS_DOMAIN: &str = "http://www.w3.org/TR/1999/REC-xml-names-19990114";

/// `new XMLStreamException(msg, location)`: `"ParseError at [row,col]:[" + line + "," + col +
/// "]\nMessage: " + msg`.
fn xml_stream_exception(msg: &str, line: i32, col: i32) -> JavaThrowable {
	JavaThrowable::new(&XML_STREAM_EXCEPTION, format!("ParseError at [row,col]:[{},{}]\nMessage: {}", line, col, msg))
}

/// `XMLMessages.properties` (JDK 25, unescaped) for the keys this scanner reports.
fn xml_message_pattern(key: &str) -> &'static str {
	match key {
		"MarkupEntityMismatch" => "XML document structures must start and end within the same entity.",
		"PrematureEOF" => "Premature end of file.",
		"ContentIllegalInProlog" => "Content is not allowed in prolog.",
		"ReferenceIllegalInProlog" => "Reference is not allowed in prolog.",
		"MarkupNotRecognizedInProlog" => "The markup in the document preceding the root element must be well-formed.",
		"InvalidCommentStart" => "Comment must start with \"<!--\".",
		"MarkupNotRecognizedInMisc" => "The markup in the document following the root element must be well-formed.",
		"ContentIllegalInTrailingMisc" => "Content is not allowed in trailing section.",
		"MarkupNotRecognizedInContent" => {
			"The content of elements must consist of well-formed character data or markup."
		}
		"ElementUnterminated" => {
			"Element type \"{0}\" must be followed by either attribute specifications, \">\" or \"/>\"."
		}
		"EqRequiredInAttribute" => {
			"Attribute name \"{1}\" associated with an element type \"{0}\" must be followed by the '' = '' character."
		}
		"AttributeNotUnique" => "Attribute \"{1}\" was already specified for element \"{0}\".",
		"OpenQuoteExpected" => "Open quote is expected for attribute \"{1}\" associated with an  element type  \"{0}\".",
		"CloseQuoteExpected" => "Close quote is expected for attribute \"{1}\" associated with an element type \"{0}\".",
		"LessthanInAttValue" => {
			"The value of attribute \"{1}\" associated with an element type \"{0}\" must not contain the ''<'' character."
		}
		"InvalidCharInAttValue" => {
			"An invalid XML character (Unicode: 0x{2}) was found in the value of attribute \"{1}\" and element is \"{0}\"."
		}
		"NameRequiredInReference" => "The entity name must immediately follow the '&' in the entity reference.",
		"SemicolonRequiredInReference" => "The reference to entity \"{0}\" must end with the '';'' delimiter.",
		"EntityNotDeclared" => "The entity \"{0}\" was referenced, but not declared.",
		"ReferenceToExternalEntity" => "The external entity reference \"&{0};\" is not permitted in an attribute value.",
		"HexdigitRequiredInCharRef" => {
			"A hexadecimal representation must immediately follow the \"&#x\" in a character reference."
		}
		"DigitRequiredInCharRef" => "A decimal representation must immediately follow the \"&#\" in a character reference.",
		"SemicolonRequiredInCharRef" => "The character reference must end with the ';' delimiter.",
		"InvalidCharRef" => "Character reference \"&#{0}\" is an invalid XML character.",
		"ETagRequired" => "The element type \"{0}\" must be terminated by the matching end-tag \"</{0}>\".",
		"ETagUnterminated" => "The end-tag for element type \"{0}\" must end with a ''>'' delimiter.",
		"CDEndInContent" => {
			"The character sequence \"]]>\" must not appear in content unless used to mark the end of a CDATA section."
		}
		"InvalidCharInContent" => {
			"An invalid XML character (Unicode: 0x{0}) was found in the element content of the document."
		}
		"InvalidCharInCDSect" => "An invalid XML character (Unicode: 0x{0}) was found in the CDATA section.",
		"DashDashInComment" => "The string \"--\" is not permitted within comments.",
		"InvalidCharInComment" => "An invalid XML character (Unicode: 0x{0}) was found in the comment.",
		"ReservedPITarget" => "The processing instruction target matching \"[xX][mM][lL]\" is not allowed.",
		"SpaceRequiredInPI" => "White space is required between the processing instruction target and data.",
		"PITargetRequired" => "The processing instruction must begin with the name of the target.",
		"InvalidCharInPI" => "An invalid XML character (Unicode: 0x{0}) was found in the processing instruction.",
		"VersionNotSupported" => "XML version \"{0}\" is not supported, only XML 1.0 is supported.",
		"VersionInfoRequired" => "The version is required in the XML declaration.",
		"SpaceRequiredBeforeVersionInXMLDecl" => {
			"White space is required before the version pseudo attribute in the XML declaration."
		}
		"SpaceRequiredBeforeEncodingInXMLDecl" | "SpaceRequiredBeforeStandalone" => {
			"White space is required before the encoding pseudo attribute in the XML declaration."
		}
		"SDDeclInvalid" => "The standalone document declaration value must be \"yes\" or \"no\", not \"{0}\".",
		"SDDeclNameInvalid" => "The standalone name in XML declaration may be misspelled.",
		"NoMorePseudoAttributes" => "No more pseudo attributes are allowed.",
		"XMLDeclUnterminated" => "The XML declaration must end with \"?>\".",
		"PseudoAttrNameExpected" => "A pseudo attribute name is expected.",
		"EqRequiredInXMLDecl" => "The '' = '' character must follow \"{0}\" in the XML declaration.",
		"QuoteRequiredInXMLDecl" => "The value following \"{0}\" in the XML declaration must be a quoted string.",
		"InvalidCharInXMLDecl" => "An invalid XML character (Unicode: 0x{0}) was found in the XML declaration.",
		"EncodingDeclRequired" => "The encoding declaration is required in the text declaration.",
		"IllegalQName" => "Element or attribute \"{0}\" do not match QName production: QName::=(NCName':')?NCName.",
		"MSG_SPACE_REQUIRED_BEFORE_ROOT_ELEMENT_TYPE_IN_DOCTYPEDECL" => {
			"White space is required after \"<!DOCTYPE\" in the document type declaration."
		}
		"MSG_ROOT_ELEMENT_TYPE_REQUIRED" => {
			"The root element type must appear after \"<!DOCTYPE\" in the document type declaration."
		}
		"DoctypedeclUnterminated" => "The document type declaration for root element type \"{0}\" must end with ''>''.",
		"DoctypedeclNotClosed" => {
			"The document type declaration for root element type \"{0}\" must be closed with '']''."
		}
		"AlreadySeenDoctype" => "Already seen doctype.",
		"SpaceRequiredAfterPUBLIC" => "White spaces are required after keyword PUBLIC in DOCTYPE decl.",
		"SpaceRequiredBetweenPublicAndSystem" => "White spaces are required between publicId and systemId.",
		"SpaceRequiredAfterSYSTEM" => "White space is required after keyword SYSTEM in DOCTYPE decl.",
		"QuoteRequiredInSystemID" => "The system identifier must begin with either a single or double quote character.",
		"InvalidCharInSystemID" => "An invalid XML character (Unicode: 0x{0}) was found in the system identifier.",
		"SystemIDUnterminated" => "The system identifier must end with the matching quote character.",
		"QuoteRequiredInPublicID" => "The public identifier must begin with either a single or double quote character.",
		"PublicIDUnterminated" => "The public identifier must end with the matching quote character.",
		"InvalidCharInPublicID" => "An invalid XML character (Unicode: 0x{0}) was found in the public identifier.",
		"MSG_MARKUP_NOT_RECOGNIZED_IN_DTD" => {
			"The markup declarations contained or pointed to by the document type declaration must be well-formed."
		}
		"MSG_SPACE_REQUIRED_BEFORE_ENTITY_NAME_IN_ENTITYDECL" => {
			"White space is required after \"<!ENTITY\" in the entity declaration."
		}
		"EntityDeclUnterminated" => "The declaration for the entity \"{0}\" must end with ''>''.",
		// `CloseQuoteMissingInXMLDecl` has no entry (Java: MissingResourceException); unreachable,
		// as a literal scan only stops at its quote or at the end of the input
		_ => "",
	}
}

/// `XMLMessageFormatter.formatMessage`: the raw pattern when `arguments == null`, else
/// `MessageFormat.format` (`''` → `'`, `'..'` quoting, `{n}`).
fn xml_message(key: &str, args: Option<&[String]>) -> String {
	let pattern = xml_message_pattern(key);
	let Some(args) = args else {
		return pattern.to_string();
	};
	let chars: Vec<char> = pattern.chars().collect();
	let mut out = String::new();
	let mut in_quote = false;
	let mut i = 0;
	while i < chars.len() {
		let c = chars[i];
		if c == '\'' {
			if i + 1 < chars.len() && chars[i + 1] == '\'' {
				out.push('\'');
				i += 2;
				continue;
			}
			in_quote = !in_quote;
		} else if c == '{' && !in_quote {
			let mut j = i + 1;
			let mut n = 0usize;
			while j < chars.len() && chars[j].is_ascii_digit() {
				n = n * 10 + (chars[j] as usize - '0' as usize);
				j += 1;
			}
			match args.get(n) {
				Some(arg) => out.push_str(arg),
				None => out.push_str(&format!("{{{}}}", n)),
			}
			i = j + 1;
			continue;
		} else {
			out.push(c);
		}
		i += 1;
	}
	out
}

/// `Integer.toString(c, 16)` / `Integer.toHexString(c)` for the non-negative values reported.
fn hex(c: i32) -> String {
	format!("{:x}", c)
}

/// `XMLChar.MASK_NAME_START` ranges (inclusive), dumped from the JDK 25 `XMLChar` table.
const NAME_START_RANGES: [(u16, u16); 206] = [
	(0x003A, 0x003A), (0x0041, 0x005A), (0x005F, 0x005F), (0x0061, 0x007A), (0x00C0, 0x00D6), (0x00D8, 0x00F6),
	(0x00F8, 0x0131), (0x0134, 0x013E), (0x0141, 0x0148), (0x014A, 0x017E), (0x0180, 0x01C3), (0x01CD, 0x01F0),
	(0x01F4, 0x01F5), (0x01FA, 0x0217), (0x0250, 0x02A8), (0x02BB, 0x02C1), (0x0386, 0x0386), (0x0388, 0x038A),
	(0x038C, 0x038C), (0x038E, 0x03A1), (0x03A3, 0x03CE), (0x03D0, 0x03D6), (0x03DA, 0x03DA), (0x03DC, 0x03DC),
	(0x03DE, 0x03DE), (0x03E0, 0x03E0), (0x03E2, 0x03F3), (0x0401, 0x040C), (0x040E, 0x044F), (0x0451, 0x045C),
	(0x045E, 0x0481), (0x0490, 0x04C4), (0x04C7, 0x04C8), (0x04CB, 0x04CC), (0x04D0, 0x04EB), (0x04EE, 0x04F5),
	(0x04F8, 0x04F9), (0x0531, 0x0556), (0x0559, 0x0559), (0x0561, 0x0586), (0x05D0, 0x05EA), (0x05F0, 0x05F2),
	(0x0621, 0x063A), (0x0641, 0x064A), (0x0671, 0x06B7), (0x06BA, 0x06BE), (0x06C0, 0x06CE), (0x06D0, 0x06D3),
	(0x06D5, 0x06D5), (0x06E5, 0x06E6), (0x0905, 0x0939), (0x093D, 0x093D), (0x0958, 0x0961), (0x0985, 0x098C),
	(0x098F, 0x0990), (0x0993, 0x09A8), (0x09AA, 0x09B0), (0x09B2, 0x09B2), (0x09B6, 0x09B9), (0x09DC, 0x09DD),
	(0x09DF, 0x09E1), (0x09F0, 0x09F1), (0x0A05, 0x0A0A), (0x0A0F, 0x0A10), (0x0A13, 0x0A28), (0x0A2A, 0x0A30),
	(0x0A32, 0x0A33), (0x0A35, 0x0A36), (0x0A38, 0x0A39), (0x0A59, 0x0A5C), (0x0A5E, 0x0A5E), (0x0A72, 0x0A74),
	(0x0A85, 0x0A8B), (0x0A8D, 0x0A8D), (0x0A8F, 0x0A91), (0x0A93, 0x0AA8), (0x0AAA, 0x0AB0), (0x0AB2, 0x0AB3),
	(0x0AB5, 0x0AB9), (0x0ABD, 0x0ABD), (0x0AE0, 0x0AE0), (0x0B05, 0x0B0C), (0x0B0F, 0x0B10), (0x0B13, 0x0B28),
	(0x0B2A, 0x0B30), (0x0B32, 0x0B33), (0x0B36, 0x0B39), (0x0B3D, 0x0B3D), (0x0B5C, 0x0B5D), (0x0B5F, 0x0B61),
	(0x0B85, 0x0B8A), (0x0B8E, 0x0B90), (0x0B92, 0x0B95), (0x0B99, 0x0B9A), (0x0B9C, 0x0B9C), (0x0B9E, 0x0B9F),
	(0x0BA3, 0x0BA4), (0x0BA8, 0x0BAA), (0x0BAE, 0x0BB5), (0x0BB7, 0x0BB9), (0x0C05, 0x0C0C), (0x0C0E, 0x0C10),
	(0x0C12, 0x0C28), (0x0C2A, 0x0C33), (0x0C35, 0x0C39), (0x0C60, 0x0C61), (0x0C85, 0x0C8C), (0x0C8E, 0x0C90),
	(0x0C92, 0x0CA8), (0x0CAA, 0x0CB3), (0x0CB5, 0x0CB9), (0x0CDE, 0x0CDE), (0x0CE0, 0x0CE1), (0x0D05, 0x0D0C),
	(0x0D0E, 0x0D10), (0x0D12, 0x0D28), (0x0D2A, 0x0D39), (0x0D60, 0x0D61), (0x0E01, 0x0E2E), (0x0E30, 0x0E30),
	(0x0E32, 0x0E33), (0x0E40, 0x0E45), (0x0E81, 0x0E82), (0x0E84, 0x0E84), (0x0E87, 0x0E88), (0x0E8A, 0x0E8A),
	(0x0E8D, 0x0E8D), (0x0E94, 0x0E97), (0x0E99, 0x0E9F), (0x0EA1, 0x0EA3), (0x0EA5, 0x0EA5), (0x0EA7, 0x0EA7),
	(0x0EAA, 0x0EAB), (0x0EAD, 0x0EAE), (0x0EB0, 0x0EB0), (0x0EB2, 0x0EB3), (0x0EBD, 0x0EBD), (0x0EC0, 0x0EC4),
	(0x0F40, 0x0F47), (0x0F49, 0x0F69), (0x10A0, 0x10C5), (0x10D0, 0x10F6), (0x1100, 0x1100), (0x1102, 0x1103),
	(0x1105, 0x1107), (0x1109, 0x1109), (0x110B, 0x110C), (0x110E, 0x1112), (0x113C, 0x113C), (0x113E, 0x113E),
	(0x1140, 0x1140), (0x114C, 0x114C), (0x114E, 0x114E), (0x1150, 0x1150), (0x1154, 0x1155), (0x1159, 0x1159),
	(0x115F, 0x1161), (0x1163, 0x1163), (0x1165, 0x1165), (0x1167, 0x1167), (0x1169, 0x1169), (0x116D, 0x116E),
	(0x1172, 0x1173), (0x1175, 0x1175), (0x119E, 0x119E), (0x11A8, 0x11A8), (0x11AB, 0x11AB), (0x11AE, 0x11AF),
	(0x11B7, 0x11B8), (0x11BA, 0x11BA), (0x11BC, 0x11C2), (0x11EB, 0x11EB), (0x11F0, 0x11F0), (0x11F9, 0x11F9),
	(0x1E00, 0x1E9B), (0x1EA0, 0x1EF9), (0x1F00, 0x1F15), (0x1F18, 0x1F1D), (0x1F20, 0x1F45), (0x1F48, 0x1F4D),
	(0x1F50, 0x1F57), (0x1F59, 0x1F59), (0x1F5B, 0x1F5B), (0x1F5D, 0x1F5D), (0x1F5F, 0x1F7D), (0x1F80, 0x1FB4),
	(0x1FB6, 0x1FBC), (0x1FBE, 0x1FBE), (0x1FC2, 0x1FC4), (0x1FC6, 0x1FCC), (0x1FD0, 0x1FD3), (0x1FD6, 0x1FDB),
	(0x1FE0, 0x1FEC), (0x1FF2, 0x1FF4), (0x1FF6, 0x1FFC), (0x2126, 0x2126), (0x212A, 0x212B), (0x212E, 0x212E),
	(0x2180, 0x2182), (0x3007, 0x3007), (0x3021, 0x3029), (0x3041, 0x3094), (0x30A1, 0x30FA), (0x3105, 0x312C),
	(0x4E00, 0x9FA5), (0xAC00, 0xD7A3),
];
/// `XMLChar.MASK_NAME` ranges (inclusive), dumped from the JDK 25 `XMLChar` table.
const NAME_RANGES: [(u16, u16); 287] = [
	(0x002D, 0x002E), (0x0030, 0x003A), (0x0041, 0x005A), (0x005F, 0x005F), (0x0061, 0x007A), (0x00B7, 0x00B7),
	(0x00C0, 0x00D6), (0x00D8, 0x00F6), (0x00F8, 0x0131), (0x0134, 0x013E), (0x0141, 0x0148), (0x014A, 0x017E),
	(0x0180, 0x01C3), (0x01CD, 0x01F0), (0x01F4, 0x01F5), (0x01FA, 0x0217), (0x0250, 0x02A8), (0x02BB, 0x02C1),
	(0x02D0, 0x02D1), (0x0300, 0x0345), (0x0360, 0x0361), (0x0386, 0x038A), (0x038C, 0x038C), (0x038E, 0x03A1),
	(0x03A3, 0x03CE), (0x03D0, 0x03D6), (0x03DA, 0x03DA), (0x03DC, 0x03DC), (0x03DE, 0x03DE), (0x03E0, 0x03E0),
	(0x03E2, 0x03F3), (0x0401, 0x040C), (0x040E, 0x044F), (0x0451, 0x045C), (0x045E, 0x0481), (0x0483, 0x0486),
	(0x0490, 0x04C4), (0x04C7, 0x04C8), (0x04CB, 0x04CC), (0x04D0, 0x04EB), (0x04EE, 0x04F5), (0x04F8, 0x04F9),
	(0x0531, 0x0556), (0x0559, 0x0559), (0x0561, 0x0586), (0x0591, 0x05A1), (0x05A3, 0x05B9), (0x05BB, 0x05BD),
	(0x05BF, 0x05BF), (0x05C1, 0x05C2), (0x05C4, 0x05C4), (0x05D0, 0x05EA), (0x05F0, 0x05F2), (0x0621, 0x063A),
	(0x0640, 0x0652), (0x0660, 0x0669), (0x0670, 0x06B7), (0x06BA, 0x06BE), (0x06C0, 0x06CE), (0x06D0, 0x06D3),
	(0x06D5, 0x06E8), (0x06EA, 0x06ED), (0x06F0, 0x06F9), (0x0901, 0x0903), (0x0905, 0x0939), (0x093C, 0x094D),
	(0x0951, 0x0954), (0x0958, 0x0963), (0x0966, 0x096F), (0x0981, 0x0983), (0x0985, 0x098C), (0x098F, 0x0990),
	(0x0993, 0x09A8), (0x09AA, 0x09B0), (0x09B2, 0x09B2), (0x09B6, 0x09B9), (0x09BC, 0x09BC), (0x09BE, 0x09C4),
	(0x09C7, 0x09C8), (0x09CB, 0x09CD), (0x09D7, 0x09D7), (0x09DC, 0x09DD), (0x09DF, 0x09E3), (0x09E6, 0x09F1),
	(0x0A02, 0x0A02), (0x0A05, 0x0A0A), (0x0A0F, 0x0A10), (0x0A13, 0x0A28), (0x0A2A, 0x0A30), (0x0A32, 0x0A33),
	(0x0A35, 0x0A36), (0x0A38, 0x0A39), (0x0A3C, 0x0A3C), (0x0A3E, 0x0A42), (0x0A47, 0x0A48), (0x0A4B, 0x0A4D),
	(0x0A59, 0x0A5C), (0x0A5E, 0x0A5E), (0x0A66, 0x0A74), (0x0A81, 0x0A83), (0x0A85, 0x0A8B), (0x0A8D, 0x0A8D),
	(0x0A8F, 0x0A91), (0x0A93, 0x0AA8), (0x0AAA, 0x0AB0), (0x0AB2, 0x0AB3), (0x0AB5, 0x0AB9), (0x0ABC, 0x0AC5),
	(0x0AC7, 0x0AC9), (0x0ACB, 0x0ACD), (0x0AE0, 0x0AE0), (0x0AE6, 0x0AEF), (0x0B01, 0x0B03), (0x0B05, 0x0B0C),
	(0x0B0F, 0x0B10), (0x0B13, 0x0B28), (0x0B2A, 0x0B30), (0x0B32, 0x0B33), (0x0B36, 0x0B39), (0x0B3C, 0x0B43),
	(0x0B47, 0x0B48), (0x0B4B, 0x0B4D), (0x0B56, 0x0B57), (0x0B5C, 0x0B5D), (0x0B5F, 0x0B61), (0x0B66, 0x0B6F),
	(0x0B82, 0x0B83), (0x0B85, 0x0B8A), (0x0B8E, 0x0B90), (0x0B92, 0x0B95), (0x0B99, 0x0B9A), (0x0B9C, 0x0B9C),
	(0x0B9E, 0x0B9F), (0x0BA3, 0x0BA4), (0x0BA8, 0x0BAA), (0x0BAE, 0x0BB5), (0x0BB7, 0x0BB9), (0x0BBE, 0x0BC2),
	(0x0BC6, 0x0BC8), (0x0BCA, 0x0BCD), (0x0BD7, 0x0BD7), (0x0BE7, 0x0BEF), (0x0C01, 0x0C03), (0x0C05, 0x0C0C),
	(0x0C0E, 0x0C10), (0x0C12, 0x0C28), (0x0C2A, 0x0C33), (0x0C35, 0x0C39), (0x0C3E, 0x0C44), (0x0C46, 0x0C48),
	(0x0C4A, 0x0C4D), (0x0C55, 0x0C56), (0x0C60, 0x0C61), (0x0C66, 0x0C6F), (0x0C82, 0x0C83), (0x0C85, 0x0C8C),
	(0x0C8E, 0x0C90), (0x0C92, 0x0CA8), (0x0CAA, 0x0CB3), (0x0CB5, 0x0CB9), (0x0CBE, 0x0CC4), (0x0CC6, 0x0CC8),
	(0x0CCA, 0x0CCD), (0x0CD5, 0x0CD6), (0x0CDE, 0x0CDE), (0x0CE0, 0x0CE1), (0x0CE6, 0x0CEF), (0x0D02, 0x0D03),
	(0x0D05, 0x0D0C), (0x0D0E, 0x0D10), (0x0D12, 0x0D28), (0x0D2A, 0x0D39), (0x0D3E, 0x0D43), (0x0D46, 0x0D48),
	(0x0D4A, 0x0D4D), (0x0D57, 0x0D57), (0x0D60, 0x0D61), (0x0D66, 0x0D6F), (0x0E01, 0x0E2E), (0x0E30, 0x0E3A),
	(0x0E40, 0x0E4E), (0x0E50, 0x0E59), (0x0E81, 0x0E82), (0x0E84, 0x0E84), (0x0E87, 0x0E88), (0x0E8A, 0x0E8A),
	(0x0E8D, 0x0E8D), (0x0E94, 0x0E97), (0x0E99, 0x0E9F), (0x0EA1, 0x0EA3), (0x0EA5, 0x0EA5), (0x0EA7, 0x0EA7),
	(0x0EAA, 0x0EAB), (0x0EAD, 0x0EAE), (0x0EB0, 0x0EB9), (0x0EBB, 0x0EBD), (0x0EC0, 0x0EC4), (0x0EC6, 0x0EC6),
	(0x0EC8, 0x0ECD), (0x0ED0, 0x0ED9), (0x0F18, 0x0F19), (0x0F20, 0x0F29), (0x0F35, 0x0F35), (0x0F37, 0x0F37),
	(0x0F39, 0x0F39), (0x0F3E, 0x0F47), (0x0F49, 0x0F69), (0x0F71, 0x0F84), (0x0F86, 0x0F8B), (0x0F90, 0x0F95),
	(0x0F97, 0x0F97), (0x0F99, 0x0FAD), (0x0FB1, 0x0FB7), (0x0FB9, 0x0FB9), (0x10A0, 0x10C5), (0x10D0, 0x10F6),
	(0x1100, 0x1100), (0x1102, 0x1103), (0x1105, 0x1107), (0x1109, 0x1109), (0x110B, 0x110C), (0x110E, 0x1112),
	(0x113C, 0x113C), (0x113E, 0x113E), (0x1140, 0x1140), (0x114C, 0x114C), (0x114E, 0x114E), (0x1150, 0x1150),
	(0x1154, 0x1155), (0x1159, 0x1159), (0x115F, 0x1161), (0x1163, 0x1163), (0x1165, 0x1165), (0x1167, 0x1167),
	(0x1169, 0x1169), (0x116D, 0x116E), (0x1172, 0x1173), (0x1175, 0x1175), (0x119E, 0x119E), (0x11A8, 0x11A8),
	(0x11AB, 0x11AB), (0x11AE, 0x11AF), (0x11B7, 0x11B8), (0x11BA, 0x11BA), (0x11BC, 0x11C2), (0x11EB, 0x11EB),
	(0x11F0, 0x11F0), (0x11F9, 0x11F9), (0x1E00, 0x1E9B), (0x1EA0, 0x1EF9), (0x1F00, 0x1F15), (0x1F18, 0x1F1D),
	(0x1F20, 0x1F45), (0x1F48, 0x1F4D), (0x1F50, 0x1F57), (0x1F59, 0x1F59), (0x1F5B, 0x1F5B), (0x1F5D, 0x1F5D),
	(0x1F5F, 0x1F7D), (0x1F80, 0x1FB4), (0x1FB6, 0x1FBC), (0x1FBE, 0x1FBE), (0x1FC2, 0x1FC4), (0x1FC6, 0x1FCC),
	(0x1FD0, 0x1FD3), (0x1FD6, 0x1FDB), (0x1FE0, 0x1FEC), (0x1FF2, 0x1FF4), (0x1FF6, 0x1FFC), (0x20D0, 0x20DC),
	(0x20E1, 0x20E1), (0x2126, 0x2126), (0x212A, 0x212B), (0x212E, 0x212E), (0x2180, 0x2182), (0x3005, 0x3005),
	(0x3007, 0x3007), (0x3021, 0x302F), (0x3031, 0x3035), (0x3041, 0x3094), (0x3099, 0x309A), (0x309D, 0x309E),
	(0x30A1, 0x30FA), (0x30FC, 0x30FE), (0x3105, 0x312C), (0x4E00, 0x9FA5), (0xAC00, 0xD7A3),
];

/// `XMLChar.isValid(int)`.
fn is_valid(c: i32) -> bool {
	c == 0x9
		|| c == 0xA
		|| c == 0xD
		|| (0x20..=0xD7FF).contains(&c)
		|| (0xE000..=0xFFFD).contains(&c)
		|| (0x10000..=0x10FFFF).contains(&c)
}

/// `XMLChar.isInvalid(int)`.
fn is_invalid(c: i32) -> bool {
	!is_valid(c)
}

/// `XMLChar.isSpace(int)`.
fn is_space(c: u16) -> bool {
	c == 0x20 || c == 0x9 || c == 0xA || c == 0xD
}

/// `XMLChar.isContent(int)` (valid, not `<`, `&`, `]`, `\n`, `\r`, no surrogates).
fn is_content(c: u16) -> bool {
	c == 0x9
		|| (0x20..=0x25).contains(&c)
		|| (0x27..=0x3B).contains(&c)
		|| (0x3D..=0x5C).contains(&c)
		|| (0x5E..=0xD7FF).contains(&c)
		|| (0xE000..=0xFFFD).contains(&c)
}

/// `XMLChar.isPubid(int)`.
fn is_pubid(c: i32) -> bool {
	c == 0xA
		|| c == 0xD
		|| (0x20..=0x21).contains(&c)
		|| (0x23..=0x25).contains(&c)
		|| (0x27..=0x3B).contains(&c)
		|| c == 0x3D
		|| (0x3F..=0x5A).contains(&c)
		|| c == 0x5F
		|| (0x61..=0x7A).contains(&c)
}

fn in_ranges(c: u16, ranges: &[(u16, u16)]) -> bool {
	ranges
		.binary_search_by(|&(lo, hi)| {
			if hi < c {
				std::cmp::Ordering::Less
			} else if lo > c {
				std::cmp::Ordering::Greater
			} else {
				std::cmp::Ordering::Equal
			}
		})
		.is_ok()
}

/// `XMLChar.isNameStart(int)`.
fn is_name_start(c: u16) -> bool {
	in_ranges(c, &NAME_START_RANGES)
}

/// `XMLChar.isName(int)`.
fn is_name(c: u16) -> bool {
	in_ranges(c, &NAME_RANGES)
}

/// `XMLChar.isNCNameStart(int)` (= name start without `:`).
fn is_ncname_start(c: u16) -> bool {
	c != b':' as u16 && is_name_start(c)
}

fn is_high_surrogate(c: i32) -> bool {
	(0xD800..=0xDBFF).contains(&c)
}

fn is_low_surrogate(c: i32) -> bool {
	(0xDC00..=0xDFFF).contains(&c)
}

fn is_hex_digit(c: u16) -> bool {
	(b'0' as u16..=b'9' as u16).contains(&c)
		|| (b'a' as u16..=b'f' as u16).contains(&c)
		|| (b'A' as u16..=b'F' as u16).contains(&c)
}

fn is_digit(c: u16) -> bool {
	(b'0' as u16..=b'9' as u16).contains(&c)
}

/// Xerces `QName`.
#[derive(Clone, Debug, Default)]
struct QName {
	prefix: Option<JStr>,
	localpart: JStr,
	rawname: JStr,
	uri: Option<JStr>,
}

impl QName {
	/// `QName.toString()` (`localpart` and `rawname` are never null here).
	fn to_java_string(&self) -> String {
		let mut s = String::new();
		if let Some(p) = &self.prefix {
			s.push_str(&format!("prefix=\"{}\",", p));
		}
		s.push_str(&format!("localpart=\"{}\",rawname=\"{}\"", self.localpart, self.rawname));
		if let Some(u) = &self.uri {
			s.push_str(&format!(",uri=\"{}\"", u));
		}
		s
	}
}

struct Attribute {
	name: QName,
	value: JStr,
}

/// Xerces scanner states (`SCANNER_STATE_*`) the drivers use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
	StartOfMarkup,
	Content,
	Pi,
	Doctype,
	RootElement,
	Comment,
	Reference,
	Prolog,
	TrailingMisc,
	Terminated,
	NoSuchElementException,
	Cdata,
	CharacterData,
	StartElementTag,
	EndElementTag,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Driver {
	Prolog,
	Content,
	TrailingMisc,
}

/// How a scanner step ends abnormally: a fatal error (`XNIException`, already converted to the
/// `XMLStreamException` `XMLStreamReaderImpl.next()` throws, located at that point) or the end
/// of the document entity (`EOFException`), which each driver maps.
enum Stop {
	Fatal(JavaThrowable),
	Eof,
}

type Scan<T> = Result<T, Stop>;

/// Result of `XMLEntityScanner.normalizeNewlines`: start of the run (`offset`, moved past the
/// `\r` of each `\r\n`), the column adjustment count (`newlines`; a lone `\r` counts twice) and
/// whether it returned `true` (the run ended one char before the end of the buffer).
struct Newlines {
	offset: usize,
	newlines: i32,
	ret: bool,
}

/// `XMLStreamReader` from `XMLInputFactory.newInstance().createXMLStreamReader(Reader)`
/// (defaults: namespace aware, not coalescing, entity references replaced, DTD supported).
struct XmlStreamReader {
	/// The input, read in chunks into `ch` (the `Reader` behind the document entity).
	text: Vec<u16>,
	text_pos: usize,
	/// `ScannedEntity.ch` / `position` / `count` / `mayReadChunks`.
	ch: Vec<u16>,
	position: usize,
	count: usize,
	may_read_chunks: bool,
	line: i32,
	col: i32,
	markup_depth: i32,
	state: State,
	driver: Driver,
	event_type: i32,
	scanner_last_state: i32,
	empty_element: bool,
	element_stack: Vec<QName>,
	element_qname: QName,
	attributes: Vec<Attribute>,
	/// `NamespaceSupport` contexts, innermost last; bindings in declaration order.
	ns_contexts: Vec<Vec<(JStr, Option<JStr>)>>,
	bind_namespaces: bool,
	seen_doctype: bool,
	has_external_dtd: bool,
	standalone: bool,
	/// Internal-subset general entities: name, replacement text (`None` = external).
	entities: Vec<(JStr, Option<Vec<u16>>)>,
	/// Scanning the internal DTD subset (`DTDDriver` unsets the entity handler: no markup-depth
	/// check at the end of the input).
	in_dtd: bool,
}

impl XmlStreamReader {
	/// `createXMLStreamReader(reader)` reading the caller's reader: an `IOException` while
	/// loading becomes `new XMLStreamException(ex)` (message `ex.toString()`).
	fn create_from_reader(reader: &mut BufferedReader<'_>) -> JResult<XmlStreamReader> {
		let mut text: Vec<u16> = Vec::new();
		let mut buf = vec![0u16; 8192];
		loop {
			let read: JResult<i32> = reader.read_char_arr_int_int(&mut buf, 0, 8192);
			match read {
				Ok(n) if n < 0 => break,
				Ok(n) => text.extend_from_slice(&buf[..n as usize]),
				Err(e) => return Err(JavaThrowable::new(&XML_STREAM_EXCEPTION, e.to_string()).with_cause(e)),
			}
		}
		XmlStreamReader::create(text)
	}

	/// `XMLStreamReaderImpl(Reader, PropertyManager)` → `setInputSource` → the first
	/// `fScanner.next()` (`XMLDeclDriver`: the XML declaration is scanned at creation).
	fn create(text: Vec<u16>) -> JResult<XmlStreamReader> {
		let mut r = XmlStreamReader {
			text,
			text_pos: 0,
			ch: vec![0u16; 8192],
			position: 0,
			count: 0,
			may_read_chunks: false,
			line: 1,
			col: 1,
			markup_depth: 0,
			state: State::Prolog,
			driver: Driver::Prolog,
			event_type: -1,
			scanner_last_state: -1,
			empty_element: false,
			element_stack: Vec::new(),
			element_qname: QName::default(),
			attributes: Vec::new(),
			ns_contexts: vec![vec![
				(JStr::from("xml"), Some(JStr::from(XML_URI))),
				(JStr::from("xmlns"), Some(JStr::from(XMLNS_URI))),
			]],
			bind_namespaces: false,
			seen_doctype: false,
			has_external_dtd: false,
			standalone: false,
			entities: Vec::new(),
			in_dtd: false,
		};
		let ev = match r.xml_decl_driver_next() {
			Ok(ev) => ev,
			Err(Stop::Fatal(t)) => return Err(t),
			// XMLDeclDriver: catch (EOFException) → reportFatalError("PrematureEOF")
			Err(Stop::Eof) => return Err(r.fatal_exception("PrematureEOF", None)),
		};
		r.event_type = ev;
		r.scanner_last_state = ev;
		Ok(r)
	}

	/// `hasNext()`.
	fn has_next(&self) -> bool {
		!(self.event_type == -1 || self.event_type == END_DOCUMENT)
	}

	/// `next()` (`XMLNSDocumentScannerImpl.next()` first pops the namespace context of the
	/// element the previous event ended).
	fn next(&mut self) -> JResult<i32> {
		if !self.has_next() {
			if self.event_type != -1 {
				throw(JavaThrowable::new(&NO_SUCH_ELEMENT_EXCEPTION, "END_DOCUMENT reached: no more elements on the stream."));
			}
			return Err(JavaThrowable::new(
				&XML_STREAM_EXCEPTION,
				"Error processing input source. The input stream is not complete.",
			));
		}
		if self.scanner_last_state == END_ELEMENT && self.bind_namespaces {
			self.scanner_last_state = -1;
			self.ns_contexts.pop();
		}
		let r = match self.driver {
			Driver::Prolog => self.prolog_driver_next(),
			Driver::Content => self.content_driver_next(),
			Driver::TrailingMisc => self.trailing_misc_driver_next(),
		};
		match r {
			Ok(ev) => {
				self.event_type = ev;
				self.scanner_last_state = ev;
				Ok(ev)
			}
			Err(Stop::Fatal(t)) => Err(t),
			Err(Stop::Eof) => Err(self.fatal_exception("PrematureEOF", None)),
		}
	}

	/// `getLocalName()` on `START_ELEMENT` / `END_ELEMENT`.
	fn get_local_name(&self) -> JStr {
		self.element_qname.localpart.clone()
	}

	/// `getAttributeValue(namespaceURI, localName)`; a `null` namespace takes the first
	/// attribute with that local name (`getIndexByLocalName`). Namespace declarations are not
	/// attributes.
	fn get_attribute_value(&self, namespace_uri: Option<&str>, local_name: &str) -> Option<JStr> {
		self.attributes
			.iter()
			.find(|a| {
				a.name.localpart == local_name
					&& match namespace_uri {
						None => true,
						Some("") => a.name.uri.is_none(),
						Some(ns) => a.name.uri.as_ref().is_some_and(|u| *u == ns),
					}
			})
			.map(|a| a.value.clone())
	}

	/// `getLocation().getLineNumber()`.
	fn get_location_line_number(&self) -> i32 {
		self.line
	}

	// --- errors ---------------------------------------------------------------------------

	fn fatal_exception(&self, key: &str, args: Option<&[String]>) -> JavaThrowable {
		xml_stream_exception(&xml_message(key, args), self.line, self.col)
	}

	/// `reportFatalError(msgId, args)` (XML domain), located at the current position.
	fn fatal(&self, key: &str, args: Option<&[String]>) -> Stop {
		Stop::Fatal(self.fatal_exception(key, args))
	}

	/// `fErrorReporter.reportError(XMLNS_DOMAIN, key, args, SEVERITY_FATAL_ERROR)`.
	fn fatal_ns(&self, key: &str, args: &[String]) -> Stop {
		let mut msg = format!("{}#{}", XMLNS_DOMAIN, key);
		if !args.is_empty() {
			msg.push('?');
			msg.push_str(&args.join("&"));
		}
		Stop::Fatal(xml_stream_exception(&msg, self.line, self.col))
	}

	// --- XMLEntityScanner (the document entity's `ch` / `position` / `count` buffer) ------------

	/// `XMLEntityScanner.load(offset, changeEntity, notify)`: reads the next chunk (64 chars while
	/// `!mayReadChunks`, else up to the buffer end) after the `offset` chars kept at the buffer
	/// start. At the end of the input with `changeEntity`, the document entity ends
	/// (`XMLEntityManager.endEntity()` → scanner `endEntity("[xml]")`: markup must be balanced,
	/// then `EOFException`).
	fn load(&mut self, offset: usize, change_entity: bool) -> Scan<bool> {
		let mut length = self.ch.len() - offset;
		if !self.may_read_chunks && length > 64 {
			length = 64;
		}
		let n = length.min(self.text.len() - self.text_pos);
		if n == 0 {
			if length == 0 {
				return Ok(false);
			}
			self.count = offset;
			self.position = offset;
			if change_entity {
				return Err(self.end_entity());
			}
			return Ok(true);
		}
		self.ch[offset..offset + n].copy_from_slice(&self.text[self.text_pos..self.text_pos + n]);
		self.text_pos += n;
		self.count = offset + n;
		self.position = offset;
		Ok(false)
	}

	/// The end of the document entity, as reached by `load(.., true, ..)`.
	fn end_entity(&self) -> Stop {
		if !self.in_dtd && self.markup_depth != 0 {
			return self.fatal("MarkupEntityMismatch", None);
		}
		Stop::Eof
	}

	/// `peekChar()` (`\r` reads as `\n`).
	fn peek_char(&mut self) -> Scan<u16> {
		if self.position == self.count {
			self.load(0, true)?;
		}
		let c = self.ch[self.position];
		Ok(if c == CR { LF } else { c })
	}

	/// `scanChar(nt)`: a newline leaves the column at 2 (Xerces sets 1, then increments).
	fn scan_char(&mut self) -> Scan<u16> {
		if self.position == self.count {
			self.load(0, true)?;
		}
		let mut c = self.ch[self.position];
		self.position += 1;
		if c == LF || c == CR {
			self.line += 1;
			self.col = 1;
			if self.position == self.count {
				self.ch[0] = c;
				self.load(1, true)?;
			}
			if c == CR && self.position < self.count {
				if self.ch[self.position] == LF {
					self.position += 1;
				}
				c = LF;
			}
		}
		self.col += 1;
		Ok(c)
	}

	/// `skipChar(c, nt)`.
	fn skip_char(&mut self, c: u16) -> Scan<bool> {
		if self.position == self.count {
			self.load(0, true)?;
		}
		if self.ch[self.position] == c {
			self.position += 1;
			if c == LF {
				self.line += 1;
				self.col = 1;
			} else {
				self.col += 1;
			}
			return Ok(true);
		}
		Ok(false)
	}

	/// `skipSpaces()`.
	fn skip_spaces(&mut self) -> Scan<bool> {
		if self.position == self.count {
			self.load(0, true)?;
		}
		let mut c = self.ch[self.position];
		if !is_space(c) {
			return Ok(false);
		}
		loop {
			let mut entity_changed = false;
			if c == LF || c == CR {
				self.line += 1;
				self.col = 1;
				if self.position == self.count - 1 {
					self.ch[0] = c;
					entity_changed = self.load(1, true)?;
					if !entity_changed {
						self.position = 0;
					}
				}
				if c == CR {
					// if (ch[++position] != '\n') position--;
					if self.ch[self.position + 1] == LF {
						self.position += 1;
					}
				}
			} else {
				self.col += 1;
			}
			if !entity_changed {
				self.position += 1;
			}
			if self.position == self.count {
				self.load(0, true)?;
			}
			c = self.ch[self.position];
			if !is_space(c) {
				return Ok(true);
			}
		}
	}

	/// `arrangeCapacity(length, false)`.
	fn arrange_capacity(&mut self, length: usize) -> Scan<bool> {
		if self.count - self.position >= length {
			return Ok(true);
		}
		while self.count - self.position < length {
			if self.ch.len() - self.position < length {
				self.ch.copy_within(self.position..self.count, 0);
				self.count -= self.position;
				self.position = 0;
			}
			if self.count - self.position < length {
				let pos = self.position;
				let entity_changed = self.load(self.count, false)?;
				self.position = pos;
				if entity_changed {
					break;
				}
			}
		}
		Ok(self.count - self.position >= length)
	}

	/// `skipString(s)`.
	fn skip_string(&mut self, s: &str) -> Scan<bool> {
		let units: Vec<u16> = s.encode_utf16().collect();
		let n = units.len();
		if !self.arrange_capacity(n)? || self.ch[self.position..self.position + n] != units[..] {
			return Ok(false);
		}
		self.position += n;
		self.col += n as i32;
		Ok(true)
	}

	/// `checkBeforeLoad(entity, offset, nameOffset)`: at the buffer end, the name moves to the
	/// buffer start (a full buffer doubles); returns its length (0 = not at the end).
	fn check_before_load(&mut self, offset: usize) -> usize {
		self.position += 1;
		if self.position != self.count {
			return 0;
		}
		let length = self.position - offset;
		if length == self.ch.len() {
			let mut tmp = vec![0u16; self.ch.len() * 2];
			tmp[..length].copy_from_slice(&self.ch[offset..offset + length]);
			self.ch = tmp;
		} else {
			self.ch.copy_within(offset..offset + length, 0);
		}
		length
	}

	/// `scanName(nt)`.
	fn scan_name(&mut self) -> Scan<Option<JStr>> {
		if self.position == self.count {
			self.load(0, true)?;
		}
		let mut offset = self.position;
		if is_name_start(self.ch[offset]) {
			self.position += 1;
			if self.position == self.count {
				self.ch[0] = self.ch[offset];
				offset = 0;
				if self.load(1, false)? {
					self.col += 1;
					return Ok(Some(JStr::from_utf16(&self.ch[0..1])));
				}
			}
			while is_name(self.ch[self.position]) {
				let length = self.check_before_load(offset);
				if length > 0 {
					offset = 0;
					if self.load(length, false)? {
						break;
					}
				}
			}
		}
		let length = self.position - offset;
		self.col += length as i32;
		Ok(if length > 0 { Some(JStr::from_utf16(&self.ch[offset..self.position])) } else { None })
	}

	/// `scanQName(qname, nt)`: the colon is looked for from the second char on, a second colon
	/// ends the name, a colon not followed by an NCName start char (read from the buffer, even
	/// past `count`) is `IllegalQName`.
	fn scan_qname(&mut self) -> Scan<Option<QName>> {
		if self.position == self.count {
			self.load(0, true)?;
		}
		let mut offset = self.position;
		if !is_name_start(self.ch[offset]) {
			return Ok(None);
		}
		self.position += 1;
		if self.position == self.count {
			self.ch[0] = self.ch[offset];
			offset = 0;
			if self.load(1, false)? {
				self.col += 1;
				let name = JStr::from_utf16(&self.ch[0..1]);
				return Ok(Some(QName { prefix: None, localpart: name.clone(), rawname: name, uri: None }));
			}
		}
		let mut index: Option<usize> = None;
		loop {
			let c = self.ch[self.position];
			if !is_name(c) {
				break;
			}
			if c == b':' as u16 {
				if index.is_some() {
					break;
				}
				index = Some(self.position);
			}
			let length = self.check_before_load(offset);
			if length > 0 {
				if let Some(i) = index.as_mut() {
					*i -= offset;
				}
				offset = 0;
				if self.load(length, false)? {
					break;
				}
			}
		}
		let length = self.position - offset;
		self.col += length as i32;
		let rawname = JStr::from_utf16(&self.ch[offset..self.position]);
		let (prefix, localpart) = match index {
			Some(i) => {
				if !is_ncname_start(self.ch[i + 1]) {
					return Err(self.fatal("IllegalQName", Some(&[rawname.to_string()])));
				}
				(Some(JStr::from_utf16(&self.ch[offset..i])), JStr::from_utf16(&self.ch[i + 1..self.position]))
			}
			None => (None, rawname.clone()),
		};
		Ok(Some(QName { prefix, localpart, rawname, uri: None }))
	}

	/// `normalizeNewlines(XML_VERSION_1_0, ..)`: the newline run at `position` becomes `\n`s in
	/// the buffer.
	fn normalize_newlines(&mut self) -> Scan<Newlines> {
		let mut offset = self.position;
		let mut newlines: i32 = 0;
		let first = self.ch[offset];
		if first != LF && first != CR {
			return Ok(Newlines { offset, newlines, ret: false });
		}
		loop {
			let c = self.ch[self.position];
			self.position += 1;
			if c == LF || c == CR {
				newlines += 1;
				self.line += 1;
				self.col = 1;
				if self.position == self.count {
					offset = 0;
					self.position = newlines as usize;
					if self.load(newlines as usize, false)? {
						break;
					}
				}
				if c == CR {
					if self.ch[self.position] == LF {
						self.position += 1;
						offset += 1;
					} else {
						newlines += 1;
					}
				}
			} else {
				self.position -= 1;
				break;
			}
			if self.position + 1 >= self.count {
				break;
			}
		}
		for i in offset..self.position {
			self.ch[i] = LF;
		}
		Ok(Newlines { offset, newlines, ret: self.position + 1 == self.count })
	}

	/// The `position == count - 1` preamble of `scanContent` / `scanLiteral`: the last char moves
	/// to the buffer start before the next chunk.
	fn load_for_content(&mut self) -> Scan<()> {
		if self.position == self.count {
			self.load(0, true)?;
		} else if self.position == self.count - 1 {
			self.ch[0] = self.ch[self.count - 1];
			self.load(1, false)?;
			self.position = 0;
		}
		Ok(())
	}

	/// `XMLEntityScanner.scanContent(content)`: the char that stopped the scan (`\r` as `\n`),
	/// or -1 at the buffer end.
	fn scan_content(&mut self) -> Scan<i32> {
		self.load_for_content()?;
		let nl = self.normalize_newlines()?;
		if nl.ret {
			return Ok(-1);
		}
		while self.position < self.count && is_content(self.ch[self.position]) {
			self.position += 1;
		}
		let length = (self.position - nl.offset) as i32;
		self.col += length - nl.newlines;
		if self.position == self.count {
			return Ok(-1);
		}
		let c = self.ch[self.position];
		Ok(if c == CR { LF as i32 } else { c as i32 })
	}

	/// `scanLiteral(quote, content, isNSURI)`: the scanned text (newlines normalized) and the
	/// char that stopped it (`quote`, another char, or -1 at the buffer end).
	fn scan_literal(&mut self, quote: u16) -> Scan<(Vec<u16>, i32)> {
		self.load_for_content()?;
		let nl = self.normalize_newlines()?;
		if nl.ret {
			return Ok((self.ch[nl.offset..self.position].to_vec(), -1));
		}
		while self.position < self.count {
			let c = self.ch[self.position];
			if c == quote || c == b'%' as u16 || !is_content(c) {
				break;
			}
			self.position += 1;
		}
		let length = (self.position - nl.offset) as i32;
		self.col += length - nl.newlines;
		let text = self.ch[nl.offset..self.position].to_vec();
		let c = if self.position == self.count { -1 } else { self.ch[self.position] as i32 };
		Ok((text, c))
	}

	/// `scanData(delimiter, buffer, 0)`: `Ok(true)` = more to scan (a newline run up to the
	/// buffer end, or an invalid char ahead), `Ok(false)` = delimiter consumed.
	fn scan_data(&mut self, delimiter: &str) -> Scan<bool> {
		let delim: Vec<u16> = delimiter.encode_utf16().collect();
		let delim_len = delim.len();
		loop {
			if self.position == self.count {
				self.load(0, true)?;
			}
			let mut next_entity = false;
			while self.position + delim_len > self.count && !next_entity {
				self.ch.copy_within(self.position..self.count, 0);
				next_entity = self.load(self.count - self.position, false)?;
				self.position = 0;
			}
			if self.position + delim_len > self.count {
				// buffer.append(ch, position, count - position); columnNumber += count
				self.col += self.count as i32;
				self.position = self.count;
				self.load(0, true)?;
				return Ok(false);
			}
			let nl = self.normalize_newlines()?;
			if nl.ret {
				return Ok(true);
			}
			let mut done = false;
			'outer: while self.position < self.count {
				let c = self.ch[self.position];
				self.position += 1;
				if c == delim[0] {
					let delim_offset = self.position - 1;
					for i in 1..delim_len {
						if self.position == self.count {
							self.position -= i;
							break 'outer;
						}
						let c2 = self.ch[self.position];
						self.position += 1;
						if delim[i] != c2 {
							self.position -= i;
							break;
						}
					}
					if self.position == delim_offset + delim_len {
						done = true;
						break;
					}
				} else if c == LF || c == CR {
					self.position -= 1;
					break;
				} else if is_invalid(c as i32) {
					self.position -= 1;
					let length = (self.position - nl.offset) as i32;
					self.col += length - nl.newlines;
					return Ok(true);
				}
			}
			let length = (self.position - nl.offset) as i32;
			self.col += length - nl.newlines;
			if done {
				return Ok(false);
			}
		}
	}

	// --- XMLScanner ------------------------------------------------------------------------

	/// `scanSurrogates(buf)`.
	fn scan_surrogates(&mut self, buf: &mut Vec<u16>) -> Scan<()> {
		let high = self.scan_char()?;
		let low = self.peek_char()?;
		if !is_low_surrogate(low as i32) {
			return Err(self.fatal("InvalidCharInContent", Some(&[hex(high as i32)])));
		}
		self.scan_char()?;
		buf.push(high);
		buf.push(low);
		Ok(())
	}

	/// `scanXMLDeclOrTextDecl(false, ..)` (+ the document scanner's `fMarkupDepth--`).
	fn scan_xml_decl(&mut self) -> Scan<()> {
		let mut version: Option<JStr> = None;
		let mut state = 0;
		let mut data_found_for_target = false;
		let mut saw_space = self.skip_spaces()?;
		while self.peek_char()? != b'?' as u16 {
			data_found_for_target = true;
			let (name, value) = self.scan_pseudo_attribute()?;
			match state {
				0 => {
					if name == "version" {
						if !saw_space {
							return Err(self.fatal("SpaceRequiredBeforeVersionInXMLDecl", None));
						}
						state = 1;
						if value != "1.0" && value != "1.1" {
							return Err(self.fatal("VersionNotSupported", Some(&[value.to_string()])));
						}
						version = Some(value);
					} else {
						// `encoding` first, or anything else: VersionInfoRequired
						return Err(self.fatal("VersionInfoRequired", None));
					}
				}
				1 => {
					if name == "encoding" {
						if !saw_space {
							return Err(self.fatal("SpaceRequiredBeforeEncodingInXMLDecl", None));
						}
						state = 2;
					} else if name == "standalone" {
						if !saw_space {
							return Err(self.fatal("SpaceRequiredBeforeStandalone", None));
						}
						state = 3;
						if value != "yes" && value != "no" {
							return Err(self.fatal("SDDeclInvalid", Some(&[value.to_string()])));
						}
						self.standalone = value == "yes";
					} else {
						return Err(self.fatal("EncodingDeclRequired", None));
					}
				}
				2 => {
					if name == "standalone" {
						if !saw_space {
							return Err(self.fatal("SpaceRequiredBeforeStandalone", None));
						}
						state = 3;
						if value != "yes" && value != "no" {
							return Err(self.fatal("SDDeclInvalid", Some(&[value.to_string()])));
						}
						self.standalone = value == "yes";
					} else {
						return Err(self.fatal("SDDeclNameInvalid", None));
					}
				}
				_ => return Err(self.fatal("NoMorePseudoAttributes", None)),
			}
			saw_space = self.skip_spaces()?;
		}
		if !data_found_for_target && version.is_none() {
			return Err(self.fatal("VersionInfoRequired", None));
		}
		if !self.skip_char(b'?' as u16)? {
			return Err(self.fatal("XMLDeclUnterminated", None));
		}
		if !self.skip_char(b'>' as u16)? {
			return Err(self.fatal("XMLDeclUnterminated", None));
		}
		self.markup_depth -= 1;
		Ok(())
	}

	/// `scanPseudoAttribute(false, value)`: name (`version`/`encoding`/`standalone`) and value.
	fn scan_pseudo_attribute(&mut self) -> Scan<(JStr, JStr)> {
		let c = self.peek_char()?;
		let name = if c == b'e' as u16 && self.skip_string("encoding")? {
			"encoding"
		} else if c == b's' as u16 && self.skip_string("standalone")? {
			"standalone"
		} else if c == b'v' as u16 && self.skip_string("version")? {
			"version"
		} else {
			return Err(self.fatal("PseudoAttrNameExpected", None));
		};
		self.skip_spaces()?;
		if !self.skip_char(b'=' as u16)? {
			return Err(self.fatal("EqRequiredInXMLDecl", Some(&[name.to_string()])));
		}
		self.skip_spaces()?;
		let quote = self.peek_char()?;
		if quote != b'\'' as u16 && quote != b'"' as u16 {
			return Err(self.fatal("QuoteRequiredInXMLDecl", Some(&[name.to_string()])));
		}
		self.scan_char()?;
		let (mut value, mut c) = self.scan_literal(quote)?;
		if c != quote as i32 {
			let mut buf: Vec<u16> = Vec::new();
			loop {
				buf.extend_from_slice(&value);
				if c != -1 {
					if c == b'&' as i32 || c == b'%' as i32 || c == b'<' as i32 || c == b']' as i32 {
						let sc = self.scan_char()?;
						buf.push(sc);
					} else if is_high_surrogate(c) {
						self.scan_surrogates(&mut buf)?;
					} else if is_invalid(c) {
						return Err(self.fatal("InvalidCharInXMLDecl", Some(&[hex(c)])));
					}
				}
				let (v, c2) = self.scan_literal(quote)?;
				value = v;
				c = c2;
				if c == quote as i32 {
					break;
				}
			}
			buf.extend_from_slice(&value);
			value = buf;
		}
		if !self.skip_char(quote)? {
			// `CloseQuoteMissingInXMLDecl` (not in XMLMessages.properties; unreachable)
			return Err(self.fatal("CloseQuoteMissingInXMLDecl", None));
		}
		Ok((JStr::from(name), JStr::from_utf16(&value)))
	}

	/// `scanPI(data)`.
	fn scan_pi(&mut self) -> Scan<()> {
		let Some(target) = self.scan_name()? else {
			return Err(self.fatal("PITargetRequired", None));
		};
		self.scan_pi_data(&target)
	}

	/// `scanPIData(target, data)` (+ `fMarkupDepth--`).
	fn scan_pi_data(&mut self, target: &JStr) -> Scan<()> {
		let t = &*target.as_utf16();
		if t.len() == 3 {
			// Character.toLowerCase on each char
			let lower = |c: u16| char::from_u32(c as u32).and_then(|ch| ch.to_lowercase().next());
			if lower(t[0]) == Some('x') && lower(t[1]) == Some('m') && lower(t[2]) == Some('l') {
				return Err(self.fatal("ReservedPITarget", None));
			}
		}
		if !self.skip_spaces()? {
			if self.skip_string("?>")? {
				self.markup_depth -= 1;
				return Ok(());
			}
			return Err(self.fatal("SpaceRequiredInPI", None));
		}
		if self.scan_data("?>")? {
			loop {
				let c = self.peek_char()? as i32;
				if is_high_surrogate(c) {
					self.scan_surrogates(&mut Vec::new())?;
				} else if is_invalid(c) {
					return Err(self.fatal("InvalidCharInPI", Some(&[hex(c)])));
				}
				if !self.scan_data("?>")? {
					break;
				}
			}
		}
		self.markup_depth -= 1;
		Ok(())
	}

	/// `scanComment()` (+ `fMarkupDepth--`).
	fn scan_comment(&mut self) -> Scan<()> {
		while self.scan_data("--")? {
			let c = self.peek_char()? as i32;
			if is_high_surrogate(c) {
				self.scan_surrogates(&mut Vec::new())?;
			} else if is_invalid(c) {
				return Err(self.fatal("InvalidCharInComment", Some(&[hex(c)])));
			}
		}
		if !self.skip_char(b'>' as u16)? {
			return Err(self.fatal("DashDashInComment", None));
		}
		self.markup_depth -= 1;
		Ok(())
	}

	/// `scanCDATASection(contentBuffer, true)` for the whole section (chunking only splits
	/// events).
	fn scan_cdata_section(&mut self) -> Scan<()> {
		loop {
			if !self.scan_data("]]>")? {
				self.markup_depth -= 1;
				return Ok(());
			}
			let c = self.peek_char()? as i32;
			if is_invalid(c) {
				if is_high_surrogate(c) {
					self.scan_surrogates(&mut Vec::new())?;
				} else {
					return Err(self.fatal("InvalidCharInCDSect", Some(&[hex(c)])));
				}
			}
		}
	}

	/// `scanCharReferenceValue(buf, null)` (after `&#`).
	fn scan_char_reference_value(&mut self, buf: &mut Vec<u16>) -> Scan<i32> {
		let hex_ref = self.skip_char(b'x' as u16)?;
		let is_ref_digit: fn(u16) -> bool = if hex_ref { is_hex_digit } else { is_digit };
		let mut digits = String::new();
		let c = self.peek_char()?;
		if is_ref_digit(c) {
			self.scan_char()?;
			digits.push(c as u8 as char);
			loop {
				let c = self.peek_char()?;
				if !is_ref_digit(c) {
					break;
				}
				self.scan_char()?;
				digits.push(c as u8 as char);
			}
		} else if hex_ref {
			return Err(self.fatal("HexdigitRequiredInCharRef", None));
		} else {
			return Err(self.fatal("DigitRequiredInCharRef", None));
		}
		if !self.skip_char(b';' as u16)? {
			return Err(self.fatal("SemicolonRequiredInCharRef", None));
		}
		// Integer.parseInt; an overflow (NumberFormatException) is InvalidCharRef too
		let value = match i32::from_str_radix(&digits, if hex_ref { 16 } else { 10 }) {
			Ok(v) if !is_invalid(v) => v,
			_ => {
				let literal = format!("{}{}", if hex_ref { "x" } else { "" }, digits);
				return Err(self.fatal("InvalidCharRef", Some(&[literal])));
			}
		};
		push_code_point(buf, value);
		Ok(value)
	}

	/// `fHasExternalDTD && !fStandalone`: an undeclared entity is then not a well-formedness
	/// error.
	fn check_entities(&self) -> bool {
		self.has_external_dtd && !self.standalone
	}

	/// A declared general entity (`Some(None)` = external).
	fn entity(&self, name: &JStr) -> Option<Option<Vec<u16>>> {
		self.entities.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
	}

	/// `scanAttributeValue(..)`: the normalized value.
	fn scan_attribute_value(&mut self, ele_name: &JStr, at_name: &JStr) -> Scan<JStr> {
		let names = || [ele_name.to_string(), at_name.to_string()];
		let quote = self.peek_char()?;
		if quote != b'\'' as u16 && quote != b'"' as u16 {
			return Err(self.fatal("OpenQuoteExpected", Some(&names())));
		}
		self.scan_char()?;
		let (seg, mut c) = self.scan_literal(quote)?;
		let mut value = normalize_whitespace(seg);
		if c != quote as i32 {
			let mut buf: Vec<u16> = Vec::new();
			loop {
				buf.extend_from_slice(&value);
				if c == b'&' as i32 {
					self.skip_char(b'&' as u16)?;
					if self.skip_char(b'#' as u16)? {
						self.scan_char_reference_value(&mut buf)?;
					} else {
						let Some(entity_name) = self.scan_name()? else {
							return Err(self.fatal("NameRequiredInReference", None));
						};
						if !self.skip_char(b';' as u16)? {
							return Err(self.fatal("SemicolonRequiredInReference", Some(&[entity_name.to_string()])));
						}
						self.resolve_attribute_entity(&entity_name, &mut buf, ele_name, at_name, 0)?;
					}
				} else if c == b'<' as i32 {
					return Err(self.fatal("LessthanInAttValue", Some(&names())));
				} else if c == b'%' as i32 || c == b']' as i32 {
					self.scan_char()?;
					buf.push(c as u16);
				} else if c != -1 && is_high_surrogate(c) {
					self.scan_surrogates(&mut buf)?;
				} else if c != -1 && is_invalid(c) {
					return Err(self.fatal(
						"InvalidCharInAttValue",
						Some(&[ele_name.to_string(), at_name.to_string(), hex(c)]),
					));
				}
				let (seg, c2) = self.scan_literal(quote)?;
				value = normalize_whitespace(seg);
				c = c2;
				if c == quote as i32 {
					break;
				}
			}
			buf.extend_from_slice(&value);
			value = buf;
		}
		let cquote = self.scan_char()?;
		if cquote != quote {
			return Err(self.fatal("CloseQuoteExpected", Some(&names())));
		}
		Ok(JStr::from_utf16(&value))
	}

	/// `resolveCharacter` / the entity lookup of an attribute value reference.
	fn resolve_attribute_entity(
		&mut self,
		entity_name: &JStr,
		buf: &mut Vec<u16>,
		ele_name: &JStr,
		at_name: &JStr,
		depth: usize,
	) -> Scan<()> {
		if let Some(c) = builtin_entity(entity_name) {
			buf.push(c);
			return Ok(());
		}
		match self.entity(entity_name) {
			Some(None) => Err(self.fatal("ReferenceToExternalEntity", Some(&[entity_name.to_string()]))),
			Some(Some(text)) => {
				if depth < 32 {
					self.expand_attribute_entity(&text, buf, ele_name, at_name, depth + 1)?;
				}
				Ok(())
			}
			// with checkEntities only a validity error (validation is off)
			None if !self.check_entities() => {
				Err(self.fatal("EntityNotDeclared", Some(&[entity_name.to_string()])))
			}
			None => Ok(()),
		}
	}

	/// An internal entity's replacement text read as attribute value (whitespace normalized,
	/// references resolved, `<` rejected).
	fn expand_attribute_entity(
		&mut self,
		text: &[u16],
		buf: &mut Vec<u16>,
		ele_name: &JStr,
		at_name: &JStr,
		depth: usize,
	) -> Scan<()> {
		let mut i = 0;
		while i < text.len() {
			let c = text[i];
			i += 1;
			if c == b'<' as u16 {
				return Err(self.fatal("LessthanInAttValue", Some(&[ele_name.to_string(), at_name.to_string()])));
			} else if c == b'&' as u16 {
				let Some(end) = text[i..].iter().position(|&x| x == b';' as u16).map(|p| i + p) else {
					return Err(self.fatal("MSG_MARKUP_NOT_RECOGNIZED_IN_DTD", None));
				};
				let name = &text[i..end];
				i = end + 1;
				if name.first() == Some(&(b'#' as u16)) {
					let (radix, digits) =
						if name.get(1) == Some(&(b'x' as u16)) { (16, &name[2..]) } else { (10, &name[1..]) };
					let s = String::from_utf16_lossy(digits);
					match i32::from_str_radix(&s, radix) {
						Ok(v) if !is_invalid(v) => push_code_point(buf, v),
						_ => return Err(self.fatal("InvalidCharRef", Some(&[String::from_utf16_lossy(&name[1..])]))),
					}
				} else {
					self.resolve_attribute_entity(&JStr::from_utf16(name), buf, ele_name, at_name, depth)?;
				}
			} else if c == LF || c == CR || c == 0x9 {
				if c == CR && text.get(i) == Some(&LF) {
					i += 1;
				}
				buf.push(b' ' as u16);
			} else {
				buf.push(c);
			}
		}
		Ok(())
	}

	/// `scanExternalID(identifiers, false)`: the system id.
	fn scan_external_id(&mut self) -> Scan<Option<JStr>> {
		let mut public_id: Option<JStr> = None;
		if self.skip_string("PUBLIC")? {
			if !self.skip_spaces()? {
				return Err(self.fatal("SpaceRequiredAfterPUBLIC", None));
			}
			public_id = Some(self.scan_pubid_literal()?);
			if !self.skip_spaces()? {
				return Err(self.fatal("SpaceRequiredBetweenPublicAndSystem", None));
			}
		}
		if public_id.is_none() && !self.skip_string("SYSTEM")? {
			return Ok(None);
		}
		if public_id.is_none() && !self.skip_spaces()? {
			return Err(self.fatal("SpaceRequiredAfterSYSTEM", None));
		}
		let quote = self.peek_char()?;
		if quote != b'\'' as u16 && quote != b'"' as u16 {
			return Err(self.fatal("QuoteRequiredInSystemID", None));
		}
		self.scan_char()?;
		let (mut ident, mut c) = self.scan_literal(quote)?;
		if c != quote as i32 {
			let mut buf: Vec<u16> = Vec::new();
			loop {
				buf.extend_from_slice(&ident);
				let pc = self.peek_char()? as i32;
				if pc == b'<' as i32 || pc == b'&' as i32 || pc == b'%' as i32 || pc == b']' as i32 {
					let sc = self.scan_char()?;
					buf.push(sc);
				} else if is_invalid(pc) {
					return Err(self.fatal("InvalidCharInSystemID", Some(&[hex(pc)])));
				}
				let (v, c2) = self.scan_literal(quote)?;
				ident = v;
				c = c2;
				if c == quote as i32 {
					break;
				}
			}
			buf.extend_from_slice(&ident);
			ident = buf;
		}
		if !self.skip_char(quote)? {
			return Err(self.fatal("SystemIDUnterminated", None));
		}
		Ok(Some(JStr::from_utf16(&ident)))
	}

	/// `scanPubidLiteral(literal)`.
	fn scan_pubid_literal(&mut self) -> Scan<JStr> {
		let quote = self.scan_char()? as i32;
		if quote != b'\'' as i32 && quote != b'"' as i32 {
			return Err(self.fatal("QuoteRequiredInPublicID", None));
		}
		let mut buf: Vec<u16> = Vec::new();
		let mut skip_space = true;
		loop {
			let c = self.scan_char()? as i32;
			if c == 0x20 || c == 0xA || c == 0xD {
				if !skip_space {
					buf.push(b' ' as u16);
					skip_space = true;
				}
			} else if c == quote {
				if skip_space {
					buf.pop();
				}
				return Ok(JStr::from_utf16(&buf));
			} else if is_pubid(c) {
				buf.push(c as u16);
				skip_space = false;
			} else {
				return Err(self.fatal("InvalidCharInPublicID", Some(&[hex(c)])));
			}
		}
	}

	// --- XMLDocumentScannerImpl drivers ---------------------------------------------------

	/// `XMLDeclDriver.next()`.
	fn xml_decl_driver_next(&mut self) -> Scan<i32> {
		self.state = State::Prolog;
		self.driver = Driver::Prolog;
		if self.skip_string("<?xml")? {
			if is_space(self.peek_char()?) {
				self.markup_depth += 1;
				self.scan_xml_decl()?;
			} else {
				// fCurrentEntity.position = 0 (the column keeps the 5 skipped chars)
				self.position = 0;
			}
		}
		self.may_read_chunks = true;
		Ok(START_DOCUMENT)
	}

	/// `PrologDriver.next()`.
	fn prolog_driver_next(&mut self) -> Scan<i32> {
		match self.prolog_driver_next0() {
			Err(Stop::Eof) => Err(self.fatal("PrematureEOF", None)),
			r => r,
		}
	}

	fn prolog_driver_next0(&mut self) -> Scan<i32> {
		loop {
			match self.state {
				State::Prolog => {
					self.skip_spaces()?;
					if self.skip_char(b'<' as u16)? {
						self.state = State::StartOfMarkup;
					} else if self.skip_char(b'&' as u16)? {
						self.state = State::Reference;
					} else {
						self.state = State::Content;
					}
				}
				State::StartOfMarkup => {
					self.markup_depth += 1;
					if is_name_start(self.peek_char()?) {
						self.state = State::RootElement;
						self.driver = Driver::Content;
						return self.content_driver_next();
					} else if self.skip_char(b'!' as u16)? {
						if self.skip_char(b'-' as u16)? {
							if !self.skip_char(b'-' as u16)? {
								return Err(self.fatal("InvalidCommentStart", None));
							}
							self.state = State::Comment;
						} else if self.skip_string("DOCTYPE")? {
							self.state = State::Doctype;
						} else {
							return Err(self.fatal("MarkupNotRecognizedInProlog", None));
						}
					} else if self.skip_char(b'?' as u16)? {
						self.state = State::Pi;
					} else {
						return Err(self.fatal("MarkupNotRecognizedInProlog", None));
					}
				}
				_ => {}
			}
			match self.state {
				State::Prolog | State::StartOfMarkup => {}
				State::Content => return Err(self.fatal("ContentIllegalInProlog", None)),
				State::Pi => {
					self.scan_pi()?;
					self.state = State::Prolog;
					return Ok(PROCESSING_INSTRUCTION);
				}
				State::Doctype => {
					if self.seen_doctype {
						return Err(self.fatal("AlreadySeenDoctype", None));
					}
					self.seen_doctype = true;
					self.scan_doctype()?;
					self.state = State::Prolog;
					return Ok(DTD);
				}
				State::Comment => {
					self.scan_comment()?;
					self.state = State::Prolog;
					return Ok(COMMENT);
				}
				State::Reference => return Err(self.fatal("ReferenceIllegalInProlog", None)),
				_ => return Ok(-1),
			}
		}
	}

	/// `scanDoctypeDecl(true)`, the internal subset (`DTDDriver`, simplified) and its `]>`.
	fn scan_doctype(&mut self) -> Scan<()> {
		if !self.skip_spaces()? {
			return Err(self.fatal("MSG_SPACE_REQUIRED_BEFORE_ROOT_ELEMENT_TYPE_IN_DOCTYPEDECL", None));
		}
		let Some(doctype_name) = self.scan_name()? else {
			return Err(self.fatal("MSG_ROOT_ELEMENT_TYPE_REQUIRED", None));
		};
		let mut system_id: Option<JStr> = None;
		if self.skip_spaces()? {
			system_id = self.scan_external_id()?;
			self.skip_spaces()?;
		}
		self.has_external_dtd = system_id.is_some();
		if !self.skip_char(b'[' as u16)? {
			self.skip_spaces()?;
			if !self.skip_char(b'>' as u16)? {
				return Err(self.fatal("DoctypedeclUnterminated", Some(&[doctype_name.to_string()])));
			}
			self.markup_depth -= 1;
			return Ok(());
		}
		self.in_dtd = true;
		let r = self.scan_internal_subset();
		self.in_dtd = false;
		match r {
			Ok(()) => {}
			// DTDDriver: catch (EOFException) → PrematureEOF, located at [-1,-1]
			Err(Stop::Eof) => {
				return Err(Stop::Fatal(xml_stream_exception(&xml_message("PrematureEOF", None), -1, -1)));
			}
			Err(e) => return Err(e),
		}
		if !self.skip_char(b']' as u16)? {
			return Err(self.fatal("DoctypedeclNotClosed", Some(&[doctype_name.to_string()])));
		}
		self.skip_spaces()?;
		if !self.skip_char(b'>' as u16)? {
			return Err(self.fatal("DoctypedeclUnterminated", Some(&[doctype_name.to_string()])));
		}
		self.markup_depth -= 1;
		Ok(())
	}

	/// The internal DTD subset up to (not including) its `]`: comments and PIs are scanned,
	/// general `<!ENTITY>` declarations recorded, other declarations skipped.
	fn scan_internal_subset(&mut self) -> Scan<()> {
		loop {
			self.skip_spaces()?;
			let c = self.peek_char()?;
			if c == b']' as u16 {
				return Ok(());
			}
			if c == b'%' as u16 {
				self.scan_char()?;
				if self.scan_name()?.is_none() || !self.skip_char(b';' as u16)? {
					return Err(self.fatal("MSG_MARKUP_NOT_RECOGNIZED_IN_DTD", None));
				}
			} else if self.skip_char(b'<' as u16)? {
				if self.skip_char(b'?' as u16)? {
					self.markup_depth += 1;
					self.scan_pi()?;
				} else if self.skip_char(b'!' as u16)? {
					if self.skip_char(b'-' as u16)? {
						if !self.skip_char(b'-' as u16)? {
							return Err(self.fatal("MSG_MARKUP_NOT_RECOGNIZED_IN_DTD", None));
						}
						self.markup_depth += 1;
						self.scan_comment()?;
					} else if self.skip_string("ENTITY")? {
						self.scan_entity_decl()?;
					} else if self.skip_string("ELEMENT")? || self.skip_string("ATTLIST")? || self.skip_string("NOTATION")? {
						self.skip_markup_decl()?;
					} else {
						return Err(self.fatal("MSG_MARKUP_NOT_RECOGNIZED_IN_DTD", None));
					}
				} else {
					return Err(self.fatal("MSG_MARKUP_NOT_RECOGNIZED_IN_DTD", None));
				}
			} else {
				return Err(self.fatal("MSG_MARKUP_NOT_RECOGNIZED_IN_DTD", None));
			}
		}
	}

	/// `<!ENTITY [%] name ("value" | ExternalID [NDATA n]) >`.
	fn scan_entity_decl(&mut self) -> Scan<()> {
		if !self.skip_spaces()? {
			return Err(self.fatal("MSG_SPACE_REQUIRED_BEFORE_ENTITY_NAME_IN_ENTITYDECL", None));
		}
		let parameter = self.skip_char(b'%' as u16)?;
		if parameter {
			self.skip_spaces()?;
		}
		let Some(name) = self.scan_name()? else {
			return Err(self.fatal("MSG_MARKUP_NOT_RECOGNIZED_IN_DTD", None));
		};
		self.skip_spaces()?;
		let quote = self.peek_char()?;
		let value = if quote == b'"' as u16 || quote == b'\'' as u16 {
			self.scan_char()?;
			let mut text: Vec<u16> = Vec::new();
			loop {
				let c = self.scan_char()?;
				if c == quote {
					break;
				}
				if c == b'&' as u16 && self.peek_char()? == b'#' as u16 {
					self.scan_char()?;
					self.scan_char_reference_value(&mut text)?;
				} else {
					text.push(c);
				}
			}
			Some(text)
		} else if self.scan_external_id()?.is_some() {
			self.skip_spaces()?;
			if self.skip_string("NDATA")? {
				self.skip_spaces()?;
				self.scan_name()?;
			}
			None
		} else {
			// scanEntityValue: `scanChar()` is not a quote → "OpenQuoteMissingInDecl" (a key the
			// SJSXP error reporter prints as is)
			self.scan_char()?;
			return Err(Stop::Fatal(xml_stream_exception("OpenQuoteMissingInDecl", self.line, self.col)));
		};
		self.skip_spaces()?;
		if !self.skip_char(b'>' as u16)? {
			return Err(self.fatal("EntityDeclUnterminated", Some(&[name.to_string()])));
		}
		// the first declaration of an entity is binding
		if !parameter && self.entity(&name).is_none() {
			self.entities.push((name, value));
		}
		Ok(())
	}

	/// Any other `<!..>` declaration, skipped to its `>` (quoted strings honored).
	fn skip_markup_decl(&mut self) -> Scan<()> {
		loop {
			let c = self.scan_char()?;
			if c == b'>' as u16 {
				return Ok(());
			}
			if c == b'"' as u16 || c == b'\'' as u16 {
				while self.scan_char()? != c {}
			}
		}
	}

	/// `NSContentDriver` (`FragmentContentDriver`) `next()`.
	fn content_driver_next(&mut self) -> Scan<i32> {
		match self.content_driver_next0() {
			// ContentDriver.endOfFileHook: reportFatalError("PrematureEOF")
			Err(Stop::Eof) => Err(self.fatal("PrematureEOF", None)),
			r => r,
		}
	}

	fn content_driver_next0(&mut self) -> Scan<i32> {
		if self.state == State::Content {
			let c = self.peek_char()?;
			if c == b'<' as u16 {
				self.scan_char()?;
				self.state = State::StartOfMarkup;
			} else if c == b'&' as u16 {
				self.scan_char()?;
				self.state = State::Reference;
			} else {
				self.state = State::CharacterData;
			}
		}
		if self.state == State::StartOfMarkup {
			self.start_of_markup()?;
		}
		match self.state {
			State::Pi => {
				self.scan_pi()?;
				self.state = State::Content;
				Ok(PROCESSING_INSTRUCTION)
			}
			State::RootElement => {
				// NSContentDriver.scanRootElementHook → reconfigurePipeline
				self.bind_namespaces = true;
				if self.scan_start_element()? {
					self.state = State::TrailingMisc;
					self.driver = Driver::TrailingMisc;
					self.empty_element = true;
				} else {
					self.state = State::Content;
				}
				Ok(START_ELEMENT)
			}
			State::Comment => {
				self.scan_comment()?;
				self.state = State::Content;
				Ok(COMMENT)
			}
			State::Reference => {
				self.markup_depth += 1;
				if self.skip_char(b'#' as u16)? {
					self.scan_char_reference_value(&mut Vec::new())?;
					self.markup_depth -= 1;
					self.state = State::Content;
					return Ok(CHARACTERS);
				}
				let builtin = self.scan_entity_reference()?;
				self.state = State::Content;
				Ok(if builtin { CHARACTERS } else { ENTITY_REFERENCE })
			}
			State::Cdata => {
				self.scan_cdata_section()?;
				self.state = State::Content;
				Ok(CHARACTERS)
			}
			State::CharacterData => {
				let mut c = self.scan_content()?;
				if self.skip_char(b'<' as u16)? {
					if self.skip_char(b'/' as u16)? {
						self.markup_depth += 1;
						self.state = State::EndElementTag;
					} else if is_name_start(self.peek_char()?) {
						self.markup_depth += 1;
						self.state = State::StartElementTag;
					} else {
						self.state = State::StartOfMarkup;
					}
					return Ok(CHARACTERS);
				}
				if c == b']' as i32 {
					self.scan_char()?;
					self.check_cd_end_in_content()?;
					c = -1;
				}
				if c == b'&' as i32 {
					self.scan_char()?;
					self.state = State::Reference;
				} else if c != -1 && is_invalid(c) {
					if !is_high_surrogate(c) {
						return Err(self.fatal("InvalidCharInContent", Some(&[hex(c)])));
					}
					self.scan_surrogates(&mut Vec::new())?;
					self.state = State::Content;
				} else {
					// XMLDocumentFragmentScannerImpl.scanContent(fContentBuffer)
					if self.scan_content()? == b']' as i32 {
						self.scan_char()?;
						self.check_cd_end_in_content()?;
					}
					self.state = State::Content;
				}
				Ok(CHARACTERS)
			}
			State::StartElementTag => {
				self.empty_element = self.scan_start_element()?;
				self.state = if self.empty_element { State::EndElementTag } else { State::Content };
				Ok(START_ELEMENT)
			}
			State::EndElementTag => {
				if self.empty_element {
					self.empty_element = false;
					self.state = State::Content;
					if self.markup_depth == 0 {
						self.element_depth_is_zero_hook();
					}
					return Ok(END_ELEMENT);
				}
				if self.scan_end_element()? == 0 {
					self.element_depth_is_zero_hook();
				} else {
					self.state = State::Content;
				}
				Ok(END_ELEMENT)
			}
			// the switch default: SCANNER_STATE_DOCTYPE (set by scanForDoctypeHook) is not handled
			_ => Err(Stop::Fatal(xml_stream_exception("Scanner State 24 not Recognized ", self.line, self.col))),
		}
	}

	/// After a `]` in character data: `]]>` is `CDEndInContent`.
	fn check_cd_end_in_content(&mut self) -> Scan<()> {
		if self.skip_char(b']' as u16)? {
			while self.skip_char(b']' as u16)? {}
			if self.skip_char(b'>' as u16)? {
				return Err(self.fatal("CDEndInContent", None));
			}
		}
		Ok(())
	}

	/// `ContentDriver.elementDepthIsZeroHook()`.
	fn element_depth_is_zero_hook(&mut self) {
		self.state = State::TrailingMisc;
		self.driver = Driver::TrailingMisc;
	}

	/// `FragmentContentDriver.startOfMarkup()`.
	fn start_of_markup(&mut self) -> Scan<()> {
		self.markup_depth += 1;
		let c = self.peek_char()?;
		if is_name_start(c) {
			self.state = State::StartElementTag;
		} else if c == b'!' as u16 {
			self.skip_char(c)?;
			if self.skip_char(b'-' as u16)? {
				if !self.skip_char(b'-' as u16)? {
					return Err(self.fatal("InvalidCommentStart", None));
				}
				self.state = State::Comment;
			} else if self.skip_string("[CDATA[")? {
				self.state = State::Cdata;
			} else if self.skip_string("DOCTYPE")? {
				// ContentDriver.scanForDoctypeHook
				self.state = State::Doctype;
			} else {
				return Err(self.fatal("MarkupNotRecognizedInContent", None));
			}
		} else if c == b'/' as u16 {
			self.state = State::EndElementTag;
			self.skip_char(c)?;
		} else if c == b'?' as u16 {
			self.state = State::Pi;
			self.skip_char(c)?;
		} else {
			return Err(self.fatal("MarkupNotRecognizedInContent", None));
		}
		Ok(())
	}

	/// `scanEntityReference(content)` (after `&`): whether it was a predefined entity.
	fn scan_entity_reference(&mut self) -> Scan<bool> {
		let Some(name) = self.scan_name()? else {
			return Err(self.fatal("NameRequiredInReference", None));
		};
		if !self.skip_char(b';' as u16)? {
			return Err(self.fatal("SemicolonRequiredInReference", Some(&[name.to_string()])));
		}
		self.markup_depth -= 1;
		if builtin_entity(&name).is_some() {
			return Ok(true);
		}
		if self.entity(&name).is_none() && !self.check_entities() {
			return Err(self.fatal("EntityNotDeclared", Some(&[name.to_string()])));
		}
		Ok(false)
	}

	/// `XMLNSDocumentScannerImpl.scanStartElement()`: whether the element is empty.
	fn scan_start_element(&mut self) -> Scan<bool> {
		let mut qname = self.scan_qname()?.unwrap_or_default();
		let rawname = qname.rawname.clone();
		if self.bind_namespaces {
			self.ns_contexts.push(Vec::new());
		}
		self.empty_element = false;
		self.attributes.clear();
		let mut xmlns_declared = false;
		if !self.seek_close_of_start_tag(&rawname)? {
			loop {
				self.scan_attribute(&rawname, &mut xmlns_declared)?;
				if self.seek_close_of_start_tag(&rawname)? {
					break;
				}
			}
		}
		if self.bind_namespaces {
			if qname.prefix.as_ref().is_some_and(|p| *p == "xmlns") {
				return Err(self.fatal_ns("ElementXMLNSPrefix", &[rawname.to_string()]));
			}
			let prefix = qname.prefix.clone().unwrap_or_default();
			qname.uri = self.get_uri(&prefix);
			if qname.prefix.is_none() && qname.uri.is_some() {
				qname.prefix = Some(JStr::from(""));
			}
			if let (Some(p), None) = (&qname.prefix, &qname.uri) {
				return Err(self.fatal_ns("ElementPrefixUnbound", &[p.to_string(), rawname.to_string()]));
			}
			for i in 0..self.attributes.len() {
				let aprefix = self.attributes[i].name.prefix.clone().unwrap_or_default();
				let uri = self.get_uri(&aprefix);
				if (self.attributes[i].name.uri.is_none() || self.attributes[i].name.uri != uri) && !aprefix.is_empty() {
					if uri.is_none() {
						let araw = self.attributes[i].name.rawname.to_string();
						return Err(self.fatal_ns("AttributePrefixUnbound", &[rawname.to_string(), araw, aprefix.to_string()]));
					}
					self.attributes[i].name.uri = uri;
				}
			}
			if let Some(name) = self.check_duplicates_ns().filter(|_| self.attributes.len() > 1) {
				return Err(match &name.uri {
					Some(uri) => self.fatal_ns(
						"AttributeNSNotUnique",
						&[rawname.to_string(), name.localpart.to_string(), uri.to_string()],
					),
					None => self.fatal_ns("AttributeNotUnique", &[rawname.to_string(), name.rawname.to_string()]),
				});
			}
		}
		self.element_qname = qname.clone();
		if self.empty_element {
			self.markup_depth -= 1;
		} else {
			self.element_stack.push(qname);
		}
		Ok(self.empty_element)
	}

	/// `XMLAttributesImpl.checkDuplicatesNS()`: the later attribute of the first duplicate pair.
	fn check_duplicates_ns(&self) -> Option<QName> {
		let attrs = &self.attributes;
		for i in 0..attrs.len().saturating_sub(1) {
			for j in i + 1..attrs.len() {
				if attrs[i].name.localpart == attrs[j].name.localpart && attrs[i].name.uri == attrs[j].name.uri {
					return Some(attrs[j].name.clone());
				}
			}
		}
		None
	}

	/// `seekCloseOfStartTag()`.
	fn seek_close_of_start_tag(&mut self, rawname: &JStr) -> Scan<bool> {
		let saw_space = self.skip_spaces()?;
		let c = self.peek_char()?;
		if c == b'>' as u16 {
			self.scan_char()?;
			return Ok(true);
		}
		if c == b'/' as u16 {
			self.scan_char()?;
			if !self.skip_char(b'>' as u16)? {
				return Err(self.fatal("ElementUnterminated", Some(&[rawname.to_string()])));
			}
			self.empty_element = true;
			return Ok(true);
		}
		if !is_name_start(c) || !saw_space {
			return Err(self.fatal("ElementUnterminated", Some(&[rawname.to_string()])));
		}
		Ok(false)
	}

	/// `XMLNSDocumentScannerImpl.scanAttribute(attributes)` (namespace declarations are bound,
	/// not added: `fNotAddNSDeclAsAttribute`).
	fn scan_attribute(&mut self, ele_raw: &JStr, xmlns_declared: &mut bool) -> Scan<()> {
		let mut aq = self.scan_qname()?.unwrap_or_default();
		self.skip_spaces()?;
		if !self.skip_char(b'=' as u16)? {
			return Err(self.fatal("EqRequiredInAttribute", Some(&[ele_raw.to_string(), aq.rawname.to_string()])));
		}
		self.skip_spaces()?;
		let prefix = aq.prefix.clone().unwrap_or_default();
		let localpart = aq.localpart.clone();
		let is_ns_decl = self.bind_namespaces && (prefix == "xmlns" || (prefix.is_empty() && localpart == "xmlns"));
		let value = self.scan_attribute_value(ele_raw, &aq.rawname)?;
		if is_ns_decl {
			let uri = value;
			if prefix == "xmlns" && localpart == "xmlns" {
				return Err(self.fatal_ns("CantBindXMLNS", &[aq.to_java_string()]));
			}
			if uri == XMLNS_URI {
				return Err(self.fatal_ns("CantBindXMLNS", &[aq.to_java_string()]));
			}
			if localpart == "xml" {
				if uri != XML_URI {
					return Err(self.fatal_ns("CantBindXML", &[aq.to_java_string()]));
				}
			} else if uri == XML_URI {
				return Err(self.fatal_ns("CantBindXML", &[aq.to_java_string()]));
			}
			let prefix2 = if localpart != "xmlns" { localpart.clone() } else { JStr::from("") };
			if uri.is_empty() && localpart != "xmlns" {
				return Err(self.fatal_ns("EmptyPrefixedAttName", &[aq.to_java_string()]));
			}
			if self.contains_prefix_in_current_context(&prefix2) {
				return Err(self.fatal("AttributeNotUnique", Some(&[ele_raw.to_string(), aq.rawname.to_string()])));
			}
			let declared = self.declare_prefix(prefix2, if uri.is_empty() { None } else { Some(uri) });
			if !declared {
				if *xmlns_declared {
					return Err(self.fatal("AttributeNotUnique", Some(&[ele_raw.to_string(), aq.rawname.to_string()])));
				}
				*xmlns_declared = true;
			}
			return Ok(());
		}
		if let Some(p) = &aq.prefix {
			aq.uri = self.get_uri(p);
		}
		self.attributes.push(Attribute { name: aq, value });
		Ok(())
	}

	/// `scanEndElement()`: the markup depth left.
	fn scan_end_element(&mut self) -> Scan<i32> {
		let end_element_name = self.element_stack.pop().unwrap_or_default();
		let rawname = end_element_name.rawname.to_string();
		if !self.skip_string(&rawname)? {
			return Err(self.fatal("ETagRequired", Some(&[rawname])));
		}
		self.skip_spaces()?;
		if !self.skip_char(b'>' as u16)? {
			return Err(self.fatal("ETagUnterminated", Some(&[rawname])));
		}
		self.markup_depth -= 2;
		self.element_qname = end_element_name;
		Ok(self.markup_depth)
	}

	/// `TrailingMiscDriver.next()`.
	fn trailing_misc_driver_next(&mut self) -> Scan<i32> {
		if self.empty_element {
			self.empty_element = false;
			return Ok(END_ELEMENT);
		}
		match self.trailing_misc_driver_next0() {
			Err(Stop::Eof) => {
				if self.markup_depth != 0 {
					return Err(self.fatal("PrematureEOF", None));
				}
				self.state = State::Terminated;
				Ok(END_DOCUMENT)
			}
			r => r,
		}
	}

	fn trailing_misc_driver_next0(&mut self) -> Scan<i32> {
		if self.state == State::Terminated {
			return Ok(END_DOCUMENT);
		}
		loop {
			match self.state {
				State::StartOfMarkup => {
					self.markup_depth += 1;
					if self.skip_char(b'?' as u16)? {
						self.state = State::Pi;
					} else if self.skip_char(b'!' as u16)? {
						self.state = State::Comment;
					} else {
						// `/` (consumed first), a name start or anything else
						self.skip_char(b'/' as u16)?;
						return Err(self.fatal("MarkupNotRecognizedInMisc", None));
					}
				}
				State::TrailingMisc => {
					self.skip_spaces()?;
					if self.skip_char(b'<' as u16)? {
						self.state = State::StartOfMarkup;
					} else {
						self.state = State::Content;
					}
				}
				_ => {}
			}
			match self.state {
				State::StartOfMarkup | State::TrailingMisc => {}
				State::Content => {
					self.peek_char()?;
					return Err(self.fatal("ContentIllegalInTrailingMisc", None));
				}
				State::Pi => {
					self.scan_pi()?;
					self.state = State::TrailingMisc;
					return Ok(PROCESSING_INSTRUCTION);
				}
				State::Comment => {
					if !self.skip_string("--")? {
						return Err(self.fatal("InvalidCommentStart", None));
					}
					self.scan_comment()?;
					self.state = State::TrailingMisc;
					return Ok(COMMENT);
				}
				State::Terminated => {
					self.state = State::NoSuchElementException;
					return Ok(END_DOCUMENT);
				}
				_ => throw(JavaThrowable::new(&NO_SUCH_ELEMENT_EXCEPTION, "No more events to be parsed")),
			}
		}
	}

	// --- NamespaceSupport -----------------------------------------------------------------

	/// `getURI(prefix)`: the latest binding, innermost context first.
	fn get_uri(&self, prefix: &JStr) -> Option<JStr> {
		self.ns_contexts
			.iter()
			.rev()
			.find_map(|ctx| ctx.iter().rev().find(|(p, _)| p == prefix))
			.and_then(|(_, uri)| uri.clone())
	}

	fn contains_prefix_in_current_context(&self, prefix: &JStr) -> bool {
		self.ns_contexts.last().is_some_and(|ctx| ctx.iter().any(|(p, _)| p == prefix))
	}

	/// `declarePrefix(prefix, uri)`: `xml` and `xmlns` are refused.
	fn declare_prefix(&mut self, prefix: JStr, uri: Option<JStr>) -> bool {
		if prefix == "xml" || prefix == "xmlns" {
			return false;
		}
		let Some(ctx) = self.ns_contexts.last_mut() else {
			return false;
		};
		match ctx.iter_mut().find(|(p, _)| *p == prefix) {
			Some(binding) => binding.1 = uri,
			None => ctx.push((prefix, uri)),
		}
		true
	}
}

/// `normalizeWhitespace(value)`: the tabs and (normalized) newlines of a literal segment become
/// spaces.
fn normalize_whitespace(mut seg: Vec<u16>) -> Vec<u16> {
	for c in seg.iter_mut() {
		if *c == 0x9 || *c == LF {
			*c = b' ' as u16;
		}
	}
	seg
}

/// Appends a code point (`XMLChar.highSurrogate` / `lowSurrogate` for supplementary ones).
fn push_code_point(buf: &mut Vec<u16>, value: i32) {
	if value >= 0x10000 {
		let v = (value - 0x10000) as u32;
		buf.push((0xD800 + (v >> 10)) as u16);
		buf.push((0xDC00 + (v & 0x3FF)) as u16);
	} else {
		buf.push(value as u16);
	}
}

/// The five predefined entities.
fn builtin_entity(name: &JStr) -> Option<u16> {
	match name.to_string().as_str() {
		"amp" => Some(b'&' as u16),
		"apos" => Some(b'\'' as u16),
		"lt" => Some(b'<' as u16),
		"gt" => Some(b'>' as u16),
		"quot" => Some(b'"' as u16),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;
	use std::fmt::Write as _;
	use std::path::{Path, PathBuf};

	fn testdata() -> PathBuf {
		Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ext/mapping_io/format/intellij/testdata")
	}

	/// `new String(Files.readAllBytes(path), "UTF-8")`.
	fn read_fixture(path: &Path) -> JStr {
		JStr::from(String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned())
	}

	fn sorted_fixtures(dir: &Path) -> Vec<String> {
		let mut names: Vec<String> =
			std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
		names.sort();
		names
	}

	/// Recording visitor, a line-for-line copy of `Rec` in
	/// `testdata/MigrationMapFileReaderDump.jsh`.
	struct Rec {
		sb: String,
		flags: EnumSet<MappingFlag>,
		passes: i32,
		header_ret: bool,
		content_ret: bool,
		class_ret: bool,
		elem_ret: bool,
	}

	impl Rec {
		fn l(&mut self, s: String) {
			self.sb.push_str(&s);
			self.sb.push('\n');
		}
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or("null".to_string(), |v| v.to_string())
	}

	impl MappingVisitor for Rec {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			self.flags
		}

		fn visit_header(&mut self) -> JResult<bool> {
			self.l("header".into());
			Ok(self.header_ret)
		}

		fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
			let d: Vec<String> = dst_namespaces.iter().map(|s| s.to_string()).collect();
			self.l(format!("ns {} [{}]", src_namespace, d.join(", ")));
			Ok(())
		}

		fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
			self.l(format!("meta {} {}", key, opt(value)));
			Ok(())
		}

		fn visit_content(&mut self) -> JResult<bool> {
			self.l("content".into());
			Ok(self.content_ret)
		}

		fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
			self.l(format!("class {}", src_name));
			Ok(self.class_ret)
		}

		fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.l(format!("field {} {}", src_name, opt(src_desc)));
			Ok(true)
		}

		fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.l(format!("method {} {}", src_name, opt(src_desc)));
			Ok(true)
		}

		fn visit_method_arg(&mut self, _: i32, _: i32, _: Option<&JStr>) -> JResult<bool> {
			self.l("arg".into());
			Ok(true)
		}

		fn visit_method_var(&mut self, _: i32, _: i32, _: i32, _: i32, _: Option<&JStr>) -> JResult<bool> {
			self.l("var".into());
			Ok(true)
		}

		fn visit_end(&mut self) -> JResult<bool> {
			self.l("end".into());
			self.passes -= 1;
			Ok(self.passes <= 0)
		}

		fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
			self.l(format!("dst {} {} {}", target_kind.name(), namespace, name));
			Ok(())
		}

		fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
			self.l(format!("dstdesc {} {} {}", target_kind.name(), namespace, desc));
			Ok(())
		}

		fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
			self.l(format!("elem {}", target_kind.name()));
			Ok(self.elem_ret)
		}

		fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
			self.l(format!("comment {} {}", target_kind.name(), comment));
			Ok(())
		}
	}

	/// `MigrationMapFileReaderDump.jsh` `run(mode, in)`.
	fn run(mode: &str, input: &JStr) -> String {
		let mut flags = EnumSet::none_of();
		let mut passes = 1;
		if mode == "multi" {
			flags.add(MappingFlag::NeedsMultiplePasses);
			passes = 2;
		}
		if mode == "nomark" {
			passes = 2;
		}
		let mut r = Rec {
			sb: String::new(),
			flags,
			passes,
			header_ret: mode != "noheader",
			content_ret: mode != "nocontent",
			class_ret: mode != "noclass",
			elem_ret: mode != "noelem",
		};
		let result = java_try(|| {
			let mut reader = BufferedReader::from_jstr(input);
			if mode == "ns" {
				read_reader_string_string_mapping_visitor(&mut reader, &JStr::from("official"), &JStr::from("named"), &mut r)
			} else {
				read_reader_mapping_visitor(&mut reader, &mut r)
			}
		});
		if let Err(t) = result {
			r.l(format!("! {}", t));
		}
		r.sb
	}

	/// Every fixture of `testdata/migration_map_file_reader` in each visitor mode, against
	/// `testdata/migration_map_file_reader_dump.txt` (real mapping-io 0.8.0 on JDK 25).
	#[test]
	fn reader_matches_mapping_io_dump() {
		let dir = testdata().join("migration_map_file_reader");
		let expected = std::fs::read_to_string(testdata().join("migration_map_file_reader_dump.txt")).unwrap();
		let modes = ["plain", "ns", "multi", "nomark", "noclass", "noelem", "nocontent", "noheader"];
		let mut out = String::new();
		for n in sorted_fixtures(&dir) {
			let content = read_fixture(&dir.join(&n));
			write!(out, "== {}\n", n).unwrap();
			for m in modes {
				write!(out, "-- {}\n{}", m, run(m, &content)).unwrap();
			}
		}
		assert_lines_eq(&out, &expected);
	}

	fn assert_lines_eq(actual: &str, expected: &str) {
		if actual != expected {
			let a: Vec<&str> = actual.lines().collect();
			let e: Vec<&str> = expected.lines().collect();
			for i in 0..a.len().max(e.len()) {
				if a.get(i) != e.get(i) {
					let ctx = |v: &[&str]| v[i.saturating_sub(6)..(i + 3).min(v.len())].join("\n");
					panic!("first difference at line {}:\n--- actual\n{}\n--- expected\n{}", i + 1, ctx(&a), ctx(&e));
				}
			}
			panic!("outputs differ (trailing newline)");
		}
	}

	/// `StaxProbe.jsh` `esc(s)`.
	fn esc(s: &str) -> String {
		let mut b = String::new();
		for c in s.encode_utf16() {
			if !(0x20..=0x7e).contains(&c) {
				write!(b, "\\u{:04x}", c).unwrap();
			} else {
				b.push(c as u8 as char);
			}
		}
		b
	}

	impl XmlStreamReader {
		/// `getLocation().getColumnNumber()`.
		fn get_location_column_number(&self) -> i32 {
			self.col
		}
	}

	/// `StaxProbe.jsh` `run(in)`.
	fn stax_run(input: &JStr) -> String {
		let mut sb = String::new();
		let result = java_try(|| {
			let mut r = XmlStreamReader::create(input.as_utf16().to_vec())?;
			sb.push_str("created\n");
			while r.has_next() {
				let ev = r.next()?;
				if ev == START_ELEMENT {
					write!(
						sb,
						"S {} {}:{}",
						r.get_local_name(),
						r.get_location_line_number(),
						r.get_location_column_number()
					)
					.unwrap();
					for a in ["value", "type", "oldName", "newName"] {
						if let Some(v) = r.get_attribute_value(None, a) {
							write!(sb, " {}={}", a, esc(&v.to_string())).unwrap();
						}
					}
					sb.push('\n');
				} else if ev == END_ELEMENT {
					writeln!(sb, "E {}", r.get_local_name()).unwrap();
				} else if ev == END_DOCUMENT {
					sb.push_str("END\n");
				}
			}
			Ok(())
		});
		if let Err(t) = result {
			writeln!(sb, "! {}", esc(&t.to_string())).unwrap();
		}
		sb
	}

	/// Stream-level edge cases (prolog, DTD, namespaces, references, positions, end of input)
	/// against `testdata/stax_probe_dump.txt` (JDK 25 SJSXP).
	#[test]
	fn stream_reader_matches_sjsxp_dump() {
		let dir = testdata().join("stax_probe");
		let expected = std::fs::read_to_string(testdata().join("stax_probe_dump.txt")).unwrap();
		let mut out = String::new();
		let mut expected_kept = String::new();
		for (n, section) in dump_sections(&expected) {
			if !KNOWN_DTD_DIVERGENCES.contains(&n.as_str()) {
				expected_kept.push_str(&section);
			}
		}
		for n in sorted_fixtures(&dir) {
			let section = format!("== {}\n{}", n, stax_run(&read_fixture(&dir.join(&n))));
			if KNOWN_DTD_DIVERGENCES.contains(&n.as_str()) {
				// documented in the module header: must still parse without panicking
				assert!(!expected.contains(&section), "{} now matches SJSXP; drop it from the list", n);
				continue;
			}
			out.push_str(&section);
		}
		assert_lines_eq(&out, &expected_kept);
	}

	/// Fixtures where SJSXP's full DTD processing differs from the skipped internal subset (module
	/// header): an entity's `<` reported inside the entity (`[1,2]`), an entity with markup
	/// expanded in content, a parameter entity reference parsed as declarations.
	const KNOWN_DTD_DIVERGENCES: [&str; 3] = ["dtd_ent_lt.xml", "dtd_ent_markup.xml", "dtd_pe.xml"];

	/// `== name` sections of a dump: (name, section text including its header line).
	fn dump_sections(dump: &str) -> Vec<(String, String)> {
		let mut sections: Vec<(String, String)> = Vec::new();
		for line in dump.split_inclusive('\n') {
			if let Some(name) = line.strip_prefix("== ") {
				sections.push((name.trim_end().to_string(), String::new()));
			}
			if let Some(last) = sections.last_mut() {
				last.1.push_str(line);
			}
		}
		sections
	}

	/// A reader failing on `read`: a single pass wraps the `IOException` in the
	/// `XMLStreamException` of `createXMLStreamReader`; a multi-pass read throws it directly
	/// (jshell, mapping-io 0.8.0: `java.io.IOException: javax.xml.stream.XMLStreamException:
	/// java.io.IOException: boom` / `java.io.IOException: boom`).
	#[test]
	fn reader_io_exception() {
		struct Boom;
		impl jadx_java::java::io::InputStream for Boom {
			fn read(&mut self) -> JResult<i32> {
				Err(JavaThrowable::new(&IO_EXCEPTION, "boom"))
			}
		}
		for (mode, expected) in [
			("plain", "java.io.IOException: javax.xml.stream.XMLStreamException: java.io.IOException: boom"),
			("multi", "java.io.IOException: boom"),
		] {
			let mut flags = EnumSet::none_of();
			if mode == "multi" {
				flags.add(MappingFlag::NeedsMultiplePasses);
			}
			let mut r = Rec {
				sb: String::new(),
				flags,
				passes: 1,
				header_ret: true,
				content_ret: true,
				class_ret: true,
				elem_ret: true,
			};
			let mut reader = BufferedReader::new_input_stream_reader(Box::new(Boom), jadx_java::java::io::Charset::UTF_8);
			let e = read_reader_mapping_visitor(&mut reader, &mut r).unwrap_err();
			assert_eq!(e.to_string(), expected);
			assert_eq!(r.sb, "");
		}
	}

	#[test]
	fn message_format_quoting() {
		assert_eq!(
			xml_message("EqRequiredInAttribute", Some(&["a".into(), "b".into()])),
			"Attribute name \"b\" associated with an element type \"a\" must be followed by the ' = ' character."
		);
		assert_eq!(
			xml_message("IllegalQName", Some(&["a:".into()])),
			"Element or attribute \"a:\" do not match QName production: QName::=(NCName:)?NCName."
		);
		// no arguments: the raw pattern
		assert_eq!(
			xml_message("NameRequiredInReference", None),
			"The entity name must immediately follow the '&' in the entity reference."
		);
	}
}
