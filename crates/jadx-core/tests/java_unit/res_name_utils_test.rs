//! Port of jadx-core/src/test/java/jadx/core/xmlgen/ResNameUtilsTest.java

use jadx_core::core::xmlgen::res_name_utils::{convert_to_r_field_name, sanitize_as_resource_name};
use jadx_core::java::JStr;

/// (name, postfix, allowNonPrintable, expectedResult)
const SANITIZE_AS_RESOURCE_NAME_ARGS: &[(&str, &str, bool, &str)] = &[
	("name", "_postfix", false, "name"),
	("/name", "_postfix", true, "_name_postfix"),
	("na/me", "_postfix", true, "na_me_postfix"),
	("name/", "_postfix", true, "name__postfix"),
	("$name", "_postfix", true, "_name_postfix"),
	("na$me", "_postfix", true, "na_me_postfix"),
	("name$", "_postfix", true, "name__postfix"),
	(".name", "_postfix", true, "_.name_postfix"),
	("na.me", "_postfix", true, "na.me"),
	("name.", "_postfix", true, "name."),
	("0name", "_postfix", true, "_0name_postfix"),
	("na0me", "_postfix", true, "na0me"),
	("name0", "_postfix", true, "name0"),
	("-name", "_postfix", true, "_name_postfix"),
	("na-me", "_postfix", true, "na_me_postfix"),
	("name-", "_postfix", true, "name__postfix"),
	("Ĉname", "_postfix", false, "_name_postfix"),
	("naĈme", "_postfix", false, "na_me_postfix"),
	("nameĈ", "_postfix", false, "name__postfix"),
	("Ĉname", "_postfix", true, "Ĉname"),
	("naĈme", "_postfix", true, "naĈme"),
	("nameĈ", "_postfix", true, "nameĈ"),
	// Uncomment this when XID_Start and XID_Continue characters are correctly determined.
	// ("Жname", "_postfix", true, "Жname"),
	// ("naЖme", "_postfix", true, "naЖme"),
	// ("nameЖ", "_postfix", true, "nameЖ"),
	//
	// ("€name", "_postfix", true, "_name_postfix"),
	// ("na€me", "_postfix", true, "na_me_postfix"),
	// ("name€", "_postfix", true, "name__postfix"),
	("", "_postfix", true, "_postfix"),
	("if", "_postfix", true, "if_postfix"),
	("default", "_postfix", true, "default_postfix"),
	("true", "_postfix", true, "true_postfix"),
	("_", "_postfix", true, "__postfix"),
];

/// (resourceName, expectedResult)
const CONVERT_TO_R_FIELD_NAME_ARGS: &[(&str, &str)] = &[
	("ThemeDesign", "ThemeDesign"),
	("Theme.Design", "Theme_Design"),
	("Ĉ_ThemeDesign_Ĉ", "Ĉ_ThemeDesign_Ĉ"),
	("Ĉ_Theme.Design_Ĉ", "Ĉ_Theme_Design_Ĉ"),
	// The function must return a plausible result even though the resource name is invalid.
	("/_ThemeDesign_/", "/_ThemeDesign_/"),
	("/_Theme.Design_/", "/_Theme_Design_/"),
];

/// Java: jadx.core.xmlgen.ResNameUtilsTest#testSanitizeAsResourceName
#[test]
fn test_sanitize_as_resource_name() {
	let mut failures = Vec::new();
	for &(name, postfix, allow_non_printable, expected) in SANITIZE_AS_RESOURCE_NAME_ARGS {
		let actual = sanitize_as_resource_name(&JStr::from(name), &JStr::from(postfix), allow_non_printable);
		if actual != JStr::from(expected) {
			failures.push(format!("({name}, {postfix}, {allow_non_printable}) -> expected {expected:?}, got {:?}", actual.to_string()));
		}
	}
	assert!(failures.is_empty(), "failing cases:\n{}", failures.join("\n"));
}

/// Java: jadx.core.xmlgen.ResNameUtilsTest#testConvertToRFieldName
#[test]
fn test_convert_to_r_field_name() {
	let mut failures = Vec::new();
	for &(resource_name, expected) in CONVERT_TO_R_FIELD_NAME_ARGS {
		let actual = convert_to_r_field_name(&JStr::from(resource_name));
		if actual != JStr::from(expected) {
			failures.push(format!("{resource_name} -> expected {expected:?}, got {:?}", actual.to_string()));
		}
	}
	assert!(failures.is_empty(), "failing cases:\n{}", failures.join("\n"));
}
