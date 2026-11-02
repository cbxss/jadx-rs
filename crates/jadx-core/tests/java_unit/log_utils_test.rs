//! Port of jadx-core/src/test/java/jadx/core/utils/log/LogUtilsTest.java

use jadx_core::core::utils::log::log_utils;
use jadx_core::java::JStr;

/// Java: jadx.core.utils.log.LogUtilsTest#escape
#[test]
fn escape() {
	let src = "a.b,c:d;e disallowed\"a'b#c*d\te\rf\ng";
	let out = "a.b,c:d;e disallowed.a.b.c.d.e.f.g";
	assert_eq!(log_utils::escape_string(&JStr::from(src)), JStr::from(out));
}
