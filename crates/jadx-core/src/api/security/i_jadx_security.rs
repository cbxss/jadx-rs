// Ported from jadx-core/src/main/java/jadx/api/security/IJadxSecurity.java

// NOTE (guide gap): `org.w3c.dom.Document` (IJadxSecurity.java:5) has no TYPES.tsv row and no
// `crate::java` type. No path is assumed for it; the return type of `parse_xml` stays unresolved
// until the type is provided.
// Java `InputStream` (IJadxSecurity.java:3) maps to `crate::java::io::InputStream` as in the
// sibling files (`ext_data_input.rs`, `parser_stream.rs`); `&mut dyn`.
// NOTE (guide gap): `IJadxZipSecurity` lives in the `jadx-zip` crate, which `jadx-core/Cargo.toml`
// does not depend on yet. The supertrait path assumes `jadx_zip::zip::security::i_jadx_zip_security`.
use jadx_zip::zip::security::i_jadx_zip_security::IJadxZipSecurity;

use crate::api::security::sanitize_type::SanitizeType;
use crate::java::io::InputStream;
use crate::java::JStr;

/// Java `public interface IJadxSecurity extends IJadxZipSecurity`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementor `JadxSecurity`
/// (`jadx.api.security.impl`). Holders of the interface: `JadxArgs.security`,
/// `AndroidManifestParser.security`, `ManifestAttributes.security`, `ResourceStorage.security`,
/// `ResourcesSaver.security`.
///
/// No fields and no constants. None of the members throws a checked exception. None of the members
/// is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name. No `cx`/`root` is
/// needed: security objects are not arena nodes; all members are `&self`. The `IJadxZipSecurity`
/// members are inherited through the supertrait, not redeclared here.
pub trait IJadxSecurity: IJadxZipSecurity {
	/// Java `String verifyAppPackage(String appPackage)`: check if application package is safe.
	/// Returns the normalized/sanitized string, or the same string if safe.
	fn verify_app_package(&self, app_package: &JStr) -> JStr;

	/// Java `Document parseXml(InputStream in)`: XML document parser.
	// todo!("needs crate::java::xml::dom::Document: IJadxSecurity.java:5 org.w3c.dom.Document, not in TYPES.tsv")
	fn parse_xml(&self, in_: &mut dyn InputStream) -> Document;

	/// Java `String sanitizeString(String str, SanitizeType type)`: sanitize/escape string to make
	/// it safe for use in place described by `SanitizeType`.
	fn sanitize_string(&self, str: &JStr, type_: SanitizeType) -> JStr;
}
