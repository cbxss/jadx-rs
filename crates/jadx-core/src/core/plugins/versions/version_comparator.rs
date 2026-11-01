// Ported from jadx-core/src/main/java/jadx/core/plugins/versions/VersionComparator.java

use crate::java::jstr::JStr;
use crate::java::lang::Integer;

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
	let mut result: JStr = str.trim().to_lower_case();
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
	// JAVA: result.replace('-', '.') — char replace; equivalent to the single-char string replace
	result = result.replace(&JStr::from("-"), &JStr::from("."));
	result
}

/// Java `private static int compare(String str1, String str2)`.
fn compare(str1: &JStr, str2: &JStr) -> i32 {
	let s1: Vec<JStr> = str1.split(&JStr::from("\\."));
	let l1 = s1.len() as i32;
	let s2: Vec<JStr> = str2.split(&JStr::from("\\."));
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
		let a: i32 = Integer::value_of(&s1[i as usize]);
		let b: i32 = Integer::value_of(&s2[i as usize]);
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
		let v: i32 = Integer::parse_int(&arr[i as usize]);
		if v != 0 {
			return false;
		}
		i += 1;
	}
	true
}
