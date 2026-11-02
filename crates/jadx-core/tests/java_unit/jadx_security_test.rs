//! Port of jadx-core/src/test/java/jadx/api/security/impl/JadxSecurityTest.java

use jadx_core::api::security::i_jadx_security::IJadxSecurity;
use jadx_core::api::security::impl_::jadx_security::JadxSecurity;
use jadx_core::api::security::jadx_security_flag;
use jadx_core::api::security::sanitize_type::SanitizeType;
use jadx_core::java::JStr;

fn verify_sanitize(security: &JadxSecurity, input_str: &str, expected_str: &str) {
	let result = security.sanitize_string(&JStr::from(input_str), SanitizeType::GRADLE_GROOVY);
	assert_eq!(
		result,
		JStr::from(expected_str),
		"Sanitized string of {} expected to be {}, but got: {}",
		input_str,
		expected_str,
		result
	);
}

/// Java: jadx.api.security.impl.JadxSecurityTest#sanitizeString
#[test]
fn sanitize_string() {
	let security = JadxSecurity::new_set(jadx_security_flag::all());
	verify_sanitize(&security, "ab';c", "abc");
	verify_sanitize(&security, "a/b\\c", "abc");
	verify_sanitize(&security, "\"'{}[]:>?*|", "");
}
