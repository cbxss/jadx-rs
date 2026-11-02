//! Port of jadx-core/src/test/java/jadx/core/utils/TestGetBetterResourceName.java

use jadx_core::core::utils::better_name::get_better_resource_name;
use jadx_core::java::JStr;

#[track_caller]
fn assert_that_better_resource_name(first_name: &str, second_name: &str, expected: &str) {
	let actual = get_better_resource_name(&JStr::from(first_name), &JStr::from(second_name));
	assert_eq!(
		actual,
		JStr::from(expected),
		"getBetterResourceName({first_name:?}, {second_name:?})"
	);
}

/// Java: jadx.core.utils.TestGetBetterResourceName#testGoodNamesVsSyntheticNames
#[test]
fn test_good_names_vs_synthetic_names() {
	assert_that_better_resource_name("color_main", "t0", "color_main");
	assert_that_better_resource_name("done", "oOo0oO0o", "done");
}

/// Java: jadx.core.utils.TestGetBetterResourceName#testEquallyGoodNames
///
/// Tests `getBetterResourceName` on equally good names.
/// In this case, according to the documentation, the method should return the first argument.
#[test]
fn test_equally_good_names() {
	assert_that_better_resource_name("AAAA", "BBBB", "AAAA");
	assert_that_better_resource_name("BBBB", "AAAA", "BBBB");

	assert_that_better_resource_name("Theme.AppCompat.Light", "Theme_AppCompat_Light", "Theme.AppCompat.Light");
	assert_that_better_resource_name("Theme_AppCompat_Light", "Theme.AppCompat.Light", "Theme_AppCompat_Light");
}
