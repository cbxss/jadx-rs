//! Java number formatting that reaches decompiled output.

/// `Double.toString(d)` (JDK 19+ shortest-repr algorithm; Rust's `{:e}` is also shortest
/// round-trip, so digits match; layout follows Java: plain in [1e-3, 1e7), else `d.dddE±n`).
pub fn double_to_string(d: f64) -> String {
	java_float_layout(d.is_nan(), d.is_infinite(), d.is_sign_negative(), d == 0.0, format!("{:e}", d.abs()))
}

/// `Float.toString(f)`.
pub fn float_to_string(f: f32) -> String {
	java_float_layout(f.is_nan(), f.is_infinite(), f.is_sign_negative(), f == 0.0, format!("{:e}", f.abs()))
}

fn java_float_layout(nan: bool, inf: bool, neg: bool, zero: bool, sci: String) -> String {
	if nan {
		return "NaN".into();
	}
	let sign = if neg { "-" } else { "" };
	if inf {
		return format!("{sign}Infinity");
	}
	if zero {
		return format!("{sign}0.0");
	}
	// sci = "d.dddde<exp>" or "de<exp>"
	let (mant, exp) = sci.split_once('e').unwrap();
	let exp: i32 = exp.parse().unwrap();
	let digits: String = mant.chars().filter(|c| *c != '.').collect();
	if (-3..7).contains(&exp) {
		let out = if exp >= 0 {
			let int_len = exp as usize + 1;
			let padded = if digits.len() < int_len { format!("{digits:0<int_len$}") } else { digits.clone() };
			let (i, f) = padded.split_at(int_len);
			format!("{i}.{}", if f.is_empty() { "0" } else { f })
		} else {
			format!("0.{}{}", "0".repeat((-exp - 1) as usize), digits)
		};
		format!("{sign}{out}")
	} else {
		let (first, rest) = digits.split_at(1);
		format!("{sign}{first}.{}E{exp}", if rest.is_empty() { "0" } else { rest })
	}
}

/// `Integer.toHexString(i)` (two's complement, lowercase).
pub fn int_to_hex_string(i: i32) -> String {
	format!("{:x}", i as u32)
}

/// `Long.toHexString(l)`.
pub fn long_to_hex_string(l: i64) -> String {
	format!("{:x}", l as u64)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn java_double_to_string() {
		for (v, s) in [
			(1.0, "1.0"), (0.1, "0.1"), (100.0, "100.0"), (1234567.0, "1234567.0"), (1.0e7, "1.0E7"),
			(0.001, "0.001"), (1.0e-4, "1.0E-4"), (-2.5, "-2.5"), (123456789.123, "1.23456789123E8"),
			(f64::MAX, "1.7976931348623157E308"), (f64::MIN_POSITIVE, "2.2250738585072014E-308"),
			(-0.0, "-0.0"), (f64::NAN, "NaN"), (f64::NEG_INFINITY, "-Infinity"),
		] {
			assert_eq!(double_to_string(v), s, "{v}");
		}
		assert_eq!(float_to_string(0.1f32), "0.1");
		assert_eq!(float_to_string(3.4028235e38f32), "3.4028235E38");
		assert_eq!(int_to_hex_string(-1), "ffffffff");
	}
}
