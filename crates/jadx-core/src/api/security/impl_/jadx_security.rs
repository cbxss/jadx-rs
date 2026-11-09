// Ported from jadx-core/src/main/java/jadx/api/security/impl/JadxSecurity.java

// `java.io.File` / `java.io.InputStream` use the paths the sibling files already assume
// (`jadx_java::java::io::File`, `crate::java::io::InputStream`). `org.w3c.dom.Document` and
// `javax.xml.parsers.DocumentBuilderFactory` map to the shared-core XML shim `crate::java::xml::dom`.
// NOTE (guide gap): `java.util.regex.Pattern` has no `crate::java` type. The only pattern here is a
// single character class of ASCII characters, ported as an explicit UTF-16 unit set (see
// `SANITIZE_GRADLE_PATTERN`).
use jadx_java::java::io::File;
use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::security::disabled_zip_security::DisabledZipSecurity;
use jadx_zip::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use jadx_zip::zip::security::jadx_zip_security::JadxZipSecurity;

use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::api::security::jadx_security_flag::JadxSecurityFlag;
use crate::api::security::jadx_security_flag::JadxSecurityFlag::SECURE_ZIP_READER;
use crate::api::security::sanitize_type::SanitizeType;
use crate::core::deobf::name_mapper;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::Shared;
use crate::java::io::InputStream;
use crate::java::util::EnumSet;
use crate::java::xml::dom::{Document, DocumentBuilderFactory};
use crate::java::exceptions::{java_try, throw, RUNTIME_EXCEPTION};
use crate::java::{JStr, JStrBuilder, JavaThrowable};
use std::sync::LazyLock;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(JadxSecurity.class);
// -> `tracing::warn!` with the same text.

/// Java `public class JadxSecurity implements IJadxSecurity`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `Clone`). Field types from OWNERSHIP.tsv;
/// `IJadxZipSecurity` is held as `Shared<dyn IJadxZipSecurity>` (identity interface with an empty
/// Rust column, PORTING.md resolved question 9).
///
/// `flags`: OWNERSHIP.tsv says `java_util::HashSet<JadxSecurityFlag>`, but `JadxSecurityFlag` has
/// identity hash (no `JavaHash`), and every Java caller passes `JadxSecurityFlag.all()` (an
/// `EnumSet` at runtime), so the field is `EnumSet<JadxSecurityFlag>`; `contains` is identical.
pub struct JadxSecurity {
	flags: EnumSet<JadxSecurityFlag>,
	zip_security: Shared<dyn IJadxZipSecurity>,
}

impl JadxSecurity {
	/// Java `public JadxSecurity(Set<JadxSecurityFlag> flags)`.
	pub fn new_set(flags: EnumSet<JadxSecurityFlag>) -> JadxSecurity {
		let zip_security: Shared<dyn IJadxZipSecurity> = if flags.contains(SECURE_ZIP_READER) {
			Shared::new(JadxZipSecurity::new()).upcast(|a| a as _)
		} else {
			Shared::new(DisabledZipSecurity::instance()).upcast(|a| a as _)
		};
		JadxSecurity { flags, zip_security }
	}

	/// Java `public JadxSecurity(Set<JadxSecurityFlag> flags, IJadxZipSecurity zipSecurity)`.
	pub fn new_set_i_jadx_zip_security(
		flags: EnumSet<JadxSecurityFlag>,
		zip_security: Shared<dyn IJadxZipSecurity>,
	) -> JadxSecurity {
		JadxSecurity { flags, zip_security }
	}

	/// Java `private String sanitizeGradle(String str)`.
	fn sanitize_gradle(&self, str: &JStr) -> JStr {
		// Matcher matcher = SANITIZE_GRADLE_PATTERN.matcher(str);
		if str.as_utf16().iter().any(|c| SANITIZE_GRADLE_PATTERN.contains(c)) {
			// matcher.replaceAll("")
			let mut sb = JStrBuilder::new();
			for c in str.units().iter() {
				if !SANITIZE_GRADLE_PATTERN.contains(&c) {
					sb.append_char(c);
				}
			}
			return sb.build();
		}
		str.clone()
	}
}

impl IJadxZipSecurity for JadxSecurity {
	/// Java `public boolean isValidEntry(IZipEntry entry)`.
	fn is_valid_entry(&self, entry: &dyn IZipEntry) -> bool {
		self.zip_security.get().is_valid_entry(entry)
	}

	/// Java `public boolean isValidEntryName(String entryName)`.
	fn is_valid_entry_name(&self, entry_name: &JStr) -> bool {
		self.zip_security.get().is_valid_entry_name(entry_name)
	}

	/// Java `public boolean isInSubDirectory(File baseDir, File file)`.
	fn is_in_sub_directory(&self, base_dir: &File, file: &File) -> bool {
		self.zip_security.get().is_in_sub_directory(base_dir, file)
	}

	/// Java `public boolean useLimitedDataStream()`.
	fn use_limited_data_stream(&self) -> bool {
		self.zip_security.get().use_limited_data_stream()
	}

	/// Java `public int getMaxEntriesCount()`.
	fn get_max_entries_count(&self) -> i32 {
		self.zip_security.get().get_max_entries_count()
	}
}

impl IJadxSecurity for JadxSecurity {
	/// Java `public String verifyAppPackage(String appPackage)`.
	fn verify_app_package(&self, app_package: &JStr) -> JStr {
		if self.flags.contains(JadxSecurityFlag::VERIFY_APP_PACKAGE)
			&& !name_mapper::is_valid_full_identifier(app_package)
		{
			tracing::warn!("App package '{}' has invalid format and will be ignored", app_package);
			return JStr::from("INVALID_PACKAGE");
		}
		app_package.clone()
	}

	/// Java `public String sanitizeString(String str, SanitizeType type)`.
	#[allow(unreachable_code)]
	fn sanitize_string(&self, str: &JStr, type_: SanitizeType) -> JStr {
		if !self.flags.contains(JadxSecurityFlag::SANITIZE_STRINGS) {
			return str.clone();
		}
		match type_ {
			SanitizeType::GRADLE_GROOVY | SanitizeType::GRADLE_KOTLIN => {
				// same patterns for now
				return self.sanitize_gradle(str);
			}
		}
		crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Unsupported sanitize type: {}", type_.to_jstring())
	}

	/// Java `public Document parseXml(InputStream in)`.
	fn parse_xml(&self, in_: &mut dyn InputStream) -> Document {
		let dbf: &DocumentBuilderFactory = if self.flags.contains(JadxSecurityFlag::SECURE_XML_PARSER) {
			SecureDBFHolder::instance()
		} else {
			SimpleDBFHolder::instance()
		};
		// try { return dbf.newDocumentBuilder().parse(in); }
		match java_try(|| dbf.new_document_builder()?.parse(in_)) {
			Ok(doc) => doc,
			// catch (Exception e) { throw new RuntimeException("Failed to parse xml", e); }
			Err(e) => throw(JavaThrowable::new(&RUNTIME_EXCEPTION, "Failed to parse xml").with_cause(e)),
		}
	}
}

/// Java `private static final Pattern SANITIZE_GRADLE_PATTERN =
/// Pattern.compile("[;'\"${}/:>?*|\\[\\]\\\\]");`
///
/// A single character class of ASCII characters: `find()` / `replaceAll("")` on it are exactly
/// "contains any of these UTF-16 units" / "remove every such unit" (surrogates never match).
const SANITIZE_GRADLE_PATTERN: &[u16] = &[
	b';' as u16,
	b'\'' as u16,
	b'"' as u16,
	b'$' as u16,
	b'{' as u16,
	b'}' as u16,
	b'/' as u16,
	b':' as u16,
	b'>' as u16,
	b'?' as u16,
	b'*' as u16,
	b'|' as u16,
	b'[' as u16,
	b']' as u16,
	b'\\' as u16,
];

/// Java `private static final class SimpleDBFHolder`:
/// `private static final DocumentBuilderFactory INSTANCE = DocumentBuilderFactory.newInstance();`
struct SimpleDBFHolder;

static SIMPLE_DBF_INSTANCE: LazyLock<DocumentBuilderFactory> = LazyLock::new(DocumentBuilderFactory::new_instance);

impl SimpleDBFHolder {
	/// Java `SimpleDBFHolder.INSTANCE` (lazy holder-class initialization).
	fn instance() -> &'static DocumentBuilderFactory {
		&SIMPLE_DBF_INSTANCE
	}
}

/// Java `private static final class SecureDBFHolder`:
/// `private static final DocumentBuilderFactory INSTANCE = buildSecureDBF();`
struct SecureDBFHolder;

static SECURE_DBF_INSTANCE: LazyLock<DocumentBuilderFactory> = LazyLock::new(SecureDBFHolder::build_secure_dbf);

impl SecureDBFHolder {
	/// Java `SecureDBFHolder.INSTANCE` (lazy holder-class initialization).
	fn instance() -> &'static DocumentBuilderFactory {
		&SECURE_DBF_INSTANCE
	}

	/// Java `private static DocumentBuilderFactory buildSecureDBF()`.
	fn build_secure_dbf() -> DocumentBuilderFactory {
		let result = java_try(|| {
			let mut dbf = DocumentBuilderFactory::new_instance();
			dbf.set_feature("http://apache.org/xml/features/disallow-doctype-decl", true)?;
			dbf.set_feature("http://apache.org/xml/features/nonvalidating/load-external-dtd", false)?;
			dbf.set_feature("http://xml.org/sax/features/external-general-entities", false)?;
			dbf.set_feature("http://xml.org/sax/features/external-parameter-entities", false)?;
			dbf.set_feature("http://apache.org/xml/features/dom/create-entity-ref-nodes", false)?;
			dbf.set_x_include_aware(false);
			dbf.set_expand_entity_references(false);
			Ok(dbf)
		});
		match result {
			Ok(dbf) => dbf,
			// catch (Exception e) { throw new RuntimeException("Fail to build secure XML DocumentBuilderFactory", e); }
			Err(e) => throw(
				JavaThrowable::new(&RUNTIME_EXCEPTION, "Fail to build secure XML DocumentBuilderFactory").with_cause(e),
			),
		}
	}
}
