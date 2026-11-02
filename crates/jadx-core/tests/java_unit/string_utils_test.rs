//! Port of jadx-core/src/test/java/jadx/tests/functional/StringUtilsTest.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::utils::string_utils::{self, StringUtils};
use jadx_core::java::JStr;

fn check_string_unescape(string_utils: &StringUtils, input: &str, result: &str) {
	let expected = format!("\"{}\"", result);
	let actual = string_utils.unescape_string(&JStr::from(input));
	assert_eq!(actual, JStr::from(expected.as_str()), "unescapeString({:?})", input);
}

/// Java: jadx.tests.functional.StringUtilsTest#testStringUnescape
#[test]
fn test_string_unescape() {
	let mut args = JadxArgs::new();
	args.set_escape_unicode(true);
	let string_utils = StringUtils::new(&args);

	check_string_unescape(&string_utils, "", "");
	check_string_unescape(&string_utils, "'", "'");
	check_string_unescape(&string_utils, "a", "a");
	check_string_unescape(&string_utils, "\n", "\\n");
	check_string_unescape(&string_utils, "\t", "\\t");
	check_string_unescape(&string_utils, "\r", "\\r");
	check_string_unescape(&string_utils, "\u{8}", "\\b");
	check_string_unescape(&string_utils, "\u{c}", "\\f");
	check_string_unescape(&string_utils, "\\", "\\\\");
	check_string_unescape(&string_utils, "\"", "\\\"");
	check_string_unescape(&string_utils, "\u{1234}", "\\u1234");
}

fn check_char_unescape(string_utils: &StringUtils, input: char, result: &str) {
	let expected = format!("'{}'", result);
	let actual = string_utils.unescape_char_char(input as u16);
	assert_eq!(actual, JStr::from(expected.as_str()), "unescapeChar({:?})", input);
}

/// Java: jadx.tests.functional.StringUtilsTest#testCharUnescape
#[test]
fn test_char_unescape() {
	let string_utils = StringUtils::new(&JadxArgs::new());

	check_char_unescape(&string_utils, 'a', "a");
	check_char_unescape(&string_utils, ' ', " ");
	check_char_unescape(&string_utils, '\n', "\\n");
	check_char_unescape(&string_utils, '\'', "\\'");

	assert_eq!(string_utils.unescape_char_char(0), JStr::from("0"));
}

fn check_res_str_value_escape(input: &str, result: &str) {
	let actual = string_utils::escape_res_str_value(&JStr::from(input));
	assert_eq!(actual, JStr::from(result), "escapeResStrValue({:?})", input);
}

/// Java: jadx.tests.functional.StringUtilsTest#testResStrValueEscape
#[test]
fn test_res_str_value_escape() {
	check_res_str_value_escape("line\nnew line", "line\\nnew line");
	check_res_str_value_escape("can't", "can\\'t");
	check_res_str_value_escape("quote\"end", "quote\\\"end");
}
