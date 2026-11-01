// Ported from jadx-core/src/main/java/jadx/api/security/impl/JadxSecurity.java

// NOTE (guide gap): `java.io.File`, `java.io.InputStream`, `org.w3c.dom.Document` and
// `javax.xml.parsers.DocumentBuilderFactory` have no `crate::java` type. `File`/`InputStream` use
// the paths the sibling files already assume (`jadx_java::java::io::File`,
// `crate::java::io::InputStream`); `Document` stays unresolved like in `i_jadx_security.rs`, and
// every body that needs the XML parser is a `todo!`.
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
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(JadxSecurity.class);
// -> `tracing::warn!` with the same text.

/// Java `public class JadxSecurity implements IJadxSecurity`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `Clone`). Field types from OWNERSHIP.tsv;
/// `IJadxZipSecurity` is held as `Shared<dyn IJadxZipSecurity>` (identity interface with an empty
/// Rust column, PORTING.md resolved question 9).
pub struct JadxSecurity {
	flags: HashSet<JadxSecurityFlag>,
	zip_security: Shared<dyn IJadxZipSecurity>,
}

impl JadxSecurity {
	/// Java `public JadxSecurity(Set<JadxSecurityFlag> flags)`.
	pub fn new_set(flags: HashSet<JadxSecurityFlag>) -> JadxSecurity {
		let zip_security: Shared<dyn IJadxZipSecurity> = if flags.contains(&SECURE_ZIP_READER) {
			Shared::new(JadxZipSecurity::new()).upcast(|a| a as _)
		} else {
			Shared::new(DisabledZipSecurity::instance()).upcast(|a| a as _)
		};
		JadxSecurity { flags, zip_security }
	}

	/// Java `public JadxSecurity(Set<JadxSecurityFlag> flags, IJadxZipSecurity zipSecurity)`.
	pub fn new_set_i_jadx_zip_security(
		flags: HashSet<JadxSecurityFlag>,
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
			for &c in str.as_utf16() {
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
		if self.flags.contains(&JadxSecurityFlag::VERIFY_APP_PACKAGE)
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
		if !self.flags.contains(&JadxSecurityFlag::SANITIZE_STRINGS) {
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
		// DocumentBuilderFactory dbf;
		if self.flags.contains(&JadxSecurityFlag::SECURE_XML_PARSER) {
			// dbf = SecureDBFHolder.INSTANCE;
			let _ = &in_;
			todo!("JadxSecurity.java:110: needs crate::java::xml (DocumentBuilderFactory, Document): SecureDBFHolder.INSTANCE")
		} else {
			// dbf = SimpleDBFHolder.INSTANCE;
			todo!("JadxSecurity.java:112: needs crate::java::xml (DocumentBuilderFactory, Document): SimpleDBFHolder.INSTANCE")
		}
		// try { return dbf.newDocumentBuilder().parse(in); }
		// catch (Exception e) { throw new RuntimeException("Failed to parse xml", e); }
		// -> java_try + jthrow RUNTIME_EXCEPTION with cause, once the XML types exist.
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
#[allow(dead_code)]
struct SimpleDBFHolder;

impl SimpleDBFHolder {
	#[allow(dead_code)]
	fn instance() {
		todo!("JadxSecurity.java:121: needs crate::java::xml::DocumentBuilderFactory: DocumentBuilderFactory.newInstance()")
	}
}

/// Java `private static final class SecureDBFHolder`:
/// `private static final DocumentBuilderFactory INSTANCE = buildSecureDBF();`
#[allow(dead_code)]
struct SecureDBFHolder;

impl SecureDBFHolder {
	#[allow(dead_code)]
	fn instance() {
		Self::build_secure_dbf()
	}

	/// Java `private static DocumentBuilderFactory buildSecureDBF()`:
	/// newInstance; setFeature disallow-doctype-decl=true, load-external-dtd=false,
	/// external-general-entities=false, external-parameter-entities=false,
	/// create-entity-ref-nodes=false; setXIncludeAware(false); setExpandEntityReferences(false);
	/// any Exception -> `throw new RuntimeException("Fail to build secure XML DocumentBuilderFactory", e)`.
	#[allow(dead_code)]
	fn build_secure_dbf() {
		todo!("JadxSecurity.java:128: needs crate::java::xml::DocumentBuilderFactory: secure factory features")
	}
}
