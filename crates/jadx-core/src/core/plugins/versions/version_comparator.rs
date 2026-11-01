// Ported from jadx-core/src/main/java/jadx/core/plugins/versions/VersionComparator.java

use crate::java::jstr::JStr;

// JAVA: private VersionComparator() {} — static-only utility class, no instances, so no type is emitted.

/// Java `public static int checkAndCompare(String str1, String str2)`.
pub fn check_and_compare(str1: &JStr, str2: &JStr) -> i32 {
	compare(&clean(str1), &clean(str2))
}

/// Java `private static String clean(String str)`.
fn clean(str: &JStr) -> JStr {
	// JAVA: `str == null` unreachable — PORTING rule 3: `str` is a non-null-typed JStr parameter with no @Nullable, so a null is unrepresentable
	if str.is_empty() {
		return JStr::new();
	}
	let mut result: JStr = todo!(
		"VersionComparator.java:16: needs crate::java::jstr::JStr::trim() (String.trim(): strips chars <= U+0020 at both ends) and JStr::to_lower_case() (String.toLowerCase())"
	);
	if result.starts_with(&JStr::from("jadx-gui-")) {
		result = result.substring_from(9);
	}
	if result.starts_with(&JStr::from("jadx-")) {
		result = result.substring_from(5);
	}
	if result.char_at(0) == 'v' as u16 {
		result = result.substring_from(1);
	}
	if result.char_at(0) == 'r' as u16 {
		result = result.substring_from(1);
		let dot = result.index_of_char('.' as u16);
		if dot != -1 {
			result = result.substring(0, dot);
		}
	}
	// treat a package version as part of version
	result = result.replace(&JStr::from("-"), &JStr::from("."));
	result
}

/// Java `private static int compare(String str1, String str2)`.
fn compare(str1: &JStr, str2: &JStr) -> i32 {
	let s1: Vec<JStr> = todo!(
		"VersionComparator.java:39: needs crate::java::jstr::JStr::split(regex \"\\\\.\") returning Vec<JStr> with exact Java String.split semantics: delimiter is a literal '.'; no match returns [input] so \"\" gives [\"\"] (length 1, not empty); leading empty fields kept (\".5\" gives [\"\", \"5\"]); interior empty fields kept (\"a..b\" gives [\"a\", \"\", \"b\"]); trailing empty fields removed (\"1.0..\" gives [\"1\", \"0\"]) (String[] s1)"
	);
	let l1 = s1.len() as i32;
	let s2: Vec<JStr> = todo!(
		"VersionComparator.java:41: needs crate::java::jstr::JStr::split(regex \"\\\\.\") returning Vec<JStr> with exact Java String.split semantics: delimiter is a literal '.'; no match returns [input] so \"\" gives [\"\"] (length 1, not empty); leading empty fields kept (\".5\" gives [\"\", \"5\"]); interior empty fields kept (\"a..b\" gives [\"a\", \"\", \"b\"]); trailing empty fields removed (\"1.0..\" gives [\"1\", \"0\"]) (String[] s2)"
	);
	let l2 = s2.len() as i32;

	let mut i: i32 = 0;
	// skip equals parts
	while i < l1 && i < l2 {
		if s1[i as usize] != s2[i as usize] {
			break;
		}
		i += 1;
	}
	// compare first non-equal ordinal number
	if i < l1 && i < l2 {
		let a: i32 = todo!(
			"VersionComparator.java:54: needs a new Integer helper in crate::java (none exists yet; see guide_gaps): Integer.valueOf(String) = Integer.parseInt(s, 10). Optional leading '+' or '-', then one or more Character.digit(c, 10) digits (Unicode decimal digits accepted); NumberFormatException with message `For input string: \"<s>\"` on empty, non-digit, or i32 overflow (e.g. \"99999999999\") (s1[i])"
		);
		let b: i32 = todo!(
			"VersionComparator.java:54: needs a new Integer helper in crate::java (none exists yet; see guide_gaps): Integer.valueOf(String) = Integer.parseInt(s, 10). Optional leading '+' or '-', then one or more Character.digit(c, 10) digits (Unicode decimal digits accepted); NumberFormatException with message `For input string: \"<s>\"` on empty, non-digit, or i32 overflow (e.g. \"99999999999\") (s2[i])"
		);
		// Integer.compareTo -> Integer.compare: -1 / 0 / 1
		return if a < b {
			-1
		} else if a == b {
			0
		} else {
			1
		};
	}
	let check_first = l1 > l2;
	let zero_tail = is_zero_tail(if check_first { &s1 } else { &s2 }, i);
	if zero_tail {
		return 0;
	}
	if check_first {
		1
	} else {
		-1
	}
}

/// Java `private static boolean isZeroTail(String[] arr, int pos)`.
fn is_zero_tail(arr: &[JStr], pos: i32) -> bool {
	let mut i = pos;
	while i < arr.len() as i32 {
		let v: i32 = todo!(
			"VersionComparator.java:66: needs a new Integer helper in crate::java (none exists yet; see guide_gaps): Integer.parseInt(String) radix 10. Optional leading '+' or '-', then one or more Character.digit(c, 10) digits (Unicode decimal digits accepted); NumberFormatException with message `For input string: \"<s>\"` on empty, non-digit, or i32 overflow (e.g. \"99999999999\") (arr[i])"
		);
		if v != 0 {
			return false;
		}
		i += 1;
	}
	true
}
