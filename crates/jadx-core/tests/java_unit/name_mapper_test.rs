//! Port of jadx-core/src/test/java/jadx/core/deobf/NameMapperTest.java

use jadx_core::core::deobf::name_mapper::{is_valid_identifier, remove_invalid_chars, remove_invalid_chars_middle};
use jadx_core::java::JStr;

/// Java: jadx.core.deobf.NameMapperTest#validIdentifiers
#[test]
fn valid_identifiers() {
	assert!(is_valid_identifier(&JStr::from("ACls")));
}

/// Java: jadx.core.deobf.NameMapperTest#notValidIdentifiers
#[test]
fn not_valid_identifiers() {
	assert!(!is_valid_identifier(&JStr::from("1cls")));
	assert!(!is_valid_identifier(&JStr::from("-cls")));
	assert!(!is_valid_identifier(&JStr::from("A-cls")));
}

/// Java: jadx.core.deobf.NameMapperTest#testRemoveInvalidCharsMiddle
#[test]
fn test_remove_invalid_chars_middle() {
	assert_eq!(remove_invalid_chars_middle(&JStr::from("1cls")), JStr::from("1cls"));
	assert_eq!(remove_invalid_chars_middle(&JStr::from("-cls")), JStr::from("cls"));
	assert_eq!(remove_invalid_chars_middle(&JStr::from("A-cls")), JStr::from("Acls"));
}

/// Java: jadx.core.deobf.NameMapperTest#testRemoveInvalidChars
#[test]
fn test_remove_invalid_chars() {
	assert_eq!(remove_invalid_chars(&JStr::from("1cls"), &JStr::from("C")), JStr::from("C1cls"));
	assert_eq!(remove_invalid_chars(&JStr::from("-cls"), &JStr::from("C")), JStr::from("cls"));
	assert_eq!(remove_invalid_chars(&JStr::from("A-cls"), &JStr::from("C")), JStr::from("Acls"));
}
