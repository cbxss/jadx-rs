//! Port of jadx-core/src/test/java/jadx/core/utils/TestBetterName.java
#![allow(deprecated)]

use jadx_core::core::utils::better_name::{calc_rating, compare_and_get};
use jadx_core::java::JStr;

#[track_caller]
fn expect_first(first: &str, second: &str) {
	let first = JStr::from(first);
	let second = JStr::from(second);
	let best = compare_and_get(&first, &second);
	assert_eq!(
		best,
		first,
		"'{}'={}, '{}'={}",
		first,
		calc_rating(&first),
		second,
		calc_rating(&second)
	);
}

/// Java: jadx.core.utils.TestBetterName#test
#[test]
fn test() {
	expect_first("color_main", "t0");
	expect_first("done", "oOo0oO0o");
}
