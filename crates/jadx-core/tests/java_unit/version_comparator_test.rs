//! Port of jadx-core/src/test/java/jadx/core/plugins/versions/VersionComparatorTest.java

use jadx_core::core::plugins::versions::version_comparator;
use jadx_core::java::JStr;

fn check_compare(a: &str, b: &str, result: i32) {
	assert_eq!(
		version_comparator::check_and_compare(&JStr::from(a), &JStr::from(b)),
		result,
		"Compare {} and {} expect {}",
		a,
		b,
		result
	);
	assert_eq!(
		version_comparator::check_and_compare(&JStr::from(b), &JStr::from(a)),
		-result,
		"Compare {} and {} expect {}",
		b,
		a,
		-result
	);
}

/// Java: jadx.core.plugins.versions.VersionComparatorTest#testCompare
#[test]
fn test_compare() {
	check_compare("", "", 0);
	check_compare("1", "1", 0);
	check_compare("1", "2", -1);
	check_compare("1.1", "1.1", 0);
	check_compare("0.5", "0.5", 0);
	check_compare("0.5", "0.5.0", 0);
	check_compare("0.5", "0.5.00", 0);
	check_compare("0.5", "0.5.0.0", 0);
	check_compare("0.5", "0.5.0.1", -1);
	check_compare("0.5.0", "0.5.0", 0);
	check_compare("0.5.0", "0.5.1", -1);
	check_compare("0.5", "0.5.1", -1);
	check_compare("0.4.8", "0.5", -1);
	check_compare("0.4.8", "0.5.0", -1);
	check_compare("0.4.8", "0.6", -1);
	check_compare("1.3.3.1", "1.3.3", 1);
	check_compare("1.3.3-1", "1.3.3", 1);
	check_compare("1.3.3.1-1", "1.3.3", 1);
}

/// Java: jadx.core.plugins.versions.VersionComparatorTest#testCompareUnstable
#[test]
fn test_compare_unstable() {
	check_compare("r2190.ce527ed", "jadx-r2299.742d30d", -1);
}
