// Ported from jadx-core/src/main/java/jadx/core/utils/BetterName.java

use crate::core::deobf::name_mapper;
use crate::core::utils::string_utils;
use crate::java::util::HashSet;
use crate::java::JStr;

const DEBUG: bool = false;

const TOLERANCE: f64 = 0.001;

/// Compares two class names and returns the "better" one.
/// If both names are equally good, `first_name` is returned.
pub fn get_better_class_name(first_name: &JStr, second_name: &JStr) -> JStr {
	get_better_name(first_name, second_name)
}

/// Compares two resource names and returns the "better" one.
/// If both names are equally good, `first_name` is returned.
pub fn get_better_resource_name(first_name: &JStr, second_name: &JStr) -> JStr {
	get_better_name(first_name, second_name)
}

fn get_better_name(first_name: &JStr, second_name: &JStr) -> JStr {
	if first_name == second_name {
		return first_name.clone();
	}

	if string_utils::is_empty(Some(first_name)) || string_utils::is_empty(Some(second_name)) {
		return if string_utils::not_empty(first_name) {
			first_name.clone()
		} else {
			second_name.clone()
		};
	}

	let first_result = analyze(first_name);
	let second_result = analyze(second_name);

	if first_result.digit_count != 0 || second_result.digit_count != 0 {
		let first_ratio: f32 = first_result.digit_count as f32 / first_result.length as f32;
		let second_ratio: f32 = second_result.digit_count as f32 / second_result.length as f32;

		// Java: Math.abs(float) then widened to double for the comparison with TOLERANCE
		if ((second_ratio - first_ratio).abs() as f64) >= TOLERANCE {
			return if first_ratio <= second_ratio {
				first_name.clone()
			} else {
				second_name.clone()
			};
		}
	}

	if first_result.length >= second_result.length {
		first_name.clone()
	} else {
		second_name.clone()
	}
}

fn analyze(name: &JStr) -> AnalyzeResult {
	let mut result = AnalyzeResult::new();

	string_utils::visit_code_points(name, |cp: i32| {
		if character_is_digit(cp) {
			result.digit_count = result.digit_count.wrapping_add(1);
		}

		result.length = result.length.wrapping_add(1);
	});

	result
}

struct AnalyzeResult {
	length: i32,
	digit_count: i32,
}

impl AnalyzeResult {
	fn new() -> AnalyzeResult {
		AnalyzeResult { length: 0, digit_count: 0 }
	}
}

/// Deprecated: use `get_better_class_name` or `get_better_resource_name` instead.
#[deprecated]
pub fn compare_and_get(first: &JStr, second: &JStr) -> JStr {
	if first == second {
		return first.clone();
	}
	#[allow(deprecated)]
	let first_rating = calc_rating(first);
	#[allow(deprecated)]
	let second_rating = calc_rating(second);
	let first_better = first_rating >= second_rating;
	if DEBUG {
		if first_better {
			tracing::debug!(
				"Better name: '{}' > '{}' ({} > {})",
				first,
				second,
				first_rating,
				second_rating
			);
		} else {
			tracing::debug!(
				"Better name: '{}' > '{}' ({} > {})",
				second,
				first,
				second_rating,
				first_rating
			);
		}
	}
	if first_better {
		first.clone()
	} else {
		second.clone()
	}
}

/// Deprecated: implementation detail of deprecated `compare_and_get`; should not be used
/// outside tests.
#[deprecated]
pub fn calc_rating(str: &JStr) -> i32 {
	let mut rating: i32 = (str.len_utf16() as i32).wrapping_mul(3);
	#[allow(deprecated)]
	let diff = different_chars_count(str);
	rating = rating.wrapping_add(diff.wrapping_mul(20));

	if name_mapper::is_all_chars_printable(str) {
		rating = rating.wrapping_add(100);
	}
	if name_mapper::is_valid_identifier(str) {
		rating = rating.wrapping_add(50);
	}
	if str.contains(&JStr::from("_")) {
		// rare in obfuscated names
		rating = rating.wrapping_add(100);
	}
	rating
}

#[deprecated]
fn different_chars_count(str: &JStr) -> i32 {
	let lower = jstr_to_lower_case_root(str);
	let mut chars: HashSet<i32> = HashSet::new();
	string_utils::visit_code_points(&lower, |cp: i32| {
		chars.add(cp);
	});
	chars.len() as i32
}

/// `Character.isDigit(int codePoint)` (Unicode general category Nd).
fn character_is_digit(_cp: i32) -> bool {
	todo!("BetterName.java:70: needs crate::java::<Character>::is_digit(i32): Character.isDigit(int) (Unicode category Nd)")
}

/// `String.toLowerCase(Locale.ROOT)`.
fn jstr_to_lower_case_root(_s: &JStr) -> JStr {
	todo!("BetterName.java:130: needs crate::java::JStr::to_lower_case_root: String.toLowerCase(Locale.ROOT)")
}
