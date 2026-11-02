//! Port of jadx-core/src/test/java/jadx/tests/functional/NameMapperTest.java
//! (module name prefixed with `functional_` to avoid clashing with
//! jadx.core.deobf.NameMapperTest in name_mapper_test.rs).

use jadx_core::core::deobf::name_mapper::is_valid_full_identifier;
use jadx_core::java::JStr;

/// Java: jadx.tests.functional.NameMapperTest#testValidFullIdentifiers
#[test]
fn test_valid_full_identifiers() {
	let valid_names = ["C", "Cc", "b.C", "b.Cc", "aAa.b.Cc", "a.b.Cc", "a.b.C_c", "a.b.C$c", "a.b.C9"];
	for valid_name in valid_names {
		assert!(is_valid_full_identifier(&JStr::from(valid_name)), "expected valid: {valid_name:?}");
	}
}

/// Java: jadx.tests.functional.NameMapperTest#testInvalidFullIdentifiers
#[test]
fn test_invalid_full_identifiers() {
	let invalid_names = ["", "5", "7A", ".C", "b.9C", "b..C"];
	for invalid_name in invalid_names {
		assert!(!is_valid_full_identifier(&JStr::from(invalid_name)), "expected invalid: {invalid_name:?}");
	}
}
