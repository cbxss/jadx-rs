//! Port of jadx-core/src/test/java/jadx/core/utils/TestGetBetterClassName.java

use jadx_core::core::utils::better_name::get_better_class_name;
use jadx_core::java::JStr;

#[track_caller]
fn assert_that_better_class_name(first_name: &str, second_name: &str, expected: &str) {
	let actual = get_better_class_name(&JStr::from(first_name), &JStr::from(second_name));
	assert_eq!(
		actual,
		JStr::from(expected),
		"getBetterClassName({first_name:?}, {second_name:?})"
	);
}

/// Java: jadx.core.utils.TestGetBetterClassName#testGoodNamesVsGeneratedAliases
#[test]
fn test_good_names_vs_generated_aliases() {
	assert_that_better_class_name("AppCompatButton", "C2404e2", "AppCompatButton");
	assert_that_better_class_name("ContextThemeWrapper", "C2106b1", "ContextThemeWrapper");
	assert_that_better_class_name("ListPopupWindow", "C2344a3", "ListPopupWindow");
}

/// Java: jadx.core.utils.TestGetBetterClassName#testShortGoodNamesVsGeneratedAliases
#[test]
fn test_short_good_names_vs_generated_aliases() {
	assert_that_better_class_name("Room", "C2937kh", "Room");
	assert_that_better_class_name("Fade", "C1428qi", "Fade");
	assert_that_better_class_name("Scene", "C4063yi", "Scene");
}

/// Java: jadx.core.utils.TestGetBetterClassName#testGoodNamesVsGeneratedAliasesWithPrefix
#[test]
fn test_good_names_vs_generated_aliases_with_prefix() {
	assert_that_better_class_name("AppCompatActivity", "ActivityC2646h0", "AppCompatActivity");
	assert_that_better_class_name("PagerAdapter", "AbstractC3038lk", "PagerAdapter");
	assert_that_better_class_name("Lazy", "InterfaceC6434a", "Lazy");
	assert_that_better_class_name("MembersInjector", "InterfaceC6435b", "MembersInjector");
	assert_that_better_class_name("Subscriber", "InterfaceC6439c", "Subscriber");
}

/// Java: jadx.core.utils.TestGetBetterClassName#testGoodNamesWithDigitsVsGeneratedAliases
#[test]
fn test_good_names_with_digits_vs_generated_aliases() {
	assert_that_better_class_name("ISO8061Formatter", "C1121uq4", "ISO8061Formatter");
	assert_that_better_class_name("Jdk9Platform", "C1189rn6", "Jdk9Platform");
	assert_that_better_class_name("WrappedDrawableApi14", "C2847i9", "WrappedDrawableApi14");
	assert_that_better_class_name("WrappedDrawableApi21", "C2888j9", "WrappedDrawableApi21");
}

/// Java: jadx.core.utils.TestGetBetterClassName#testShortNamesVsLongNames
#[test]
fn test_short_names_vs_long_names() {
	assert_that_better_class_name("az", "Observer", "Observer");
	assert_that_better_class_name("bb", "RenderEvent", "RenderEvent");
	assert_that_better_class_name("aaaa", "FontUtils", "FontUtils");
}

/// Tests `getBetterClassName` on equally good names: per its documentation the
/// first argument is returned.
///
/// Java: jadx.core.utils.TestGetBetterClassName#testEquallyGoodNames
#[test]
fn test_equally_good_names() {
	assert_that_better_class_name("AAAA", "BBBB", "AAAA");
	assert_that_better_class_name("BBBB", "AAAA", "BBBB");

	assert_that_better_class_name("XYXYXY", "YZYZYZ", "XYXYXY");
	assert_that_better_class_name("YZYZYZ", "XYXYXY", "YZYZYZ");
}
