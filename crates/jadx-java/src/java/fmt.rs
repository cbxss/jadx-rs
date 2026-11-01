//! Java number formatting that reaches decompiled output, and the JDK collection `toString`
//! layouts (`AbstractCollection` / `AbstractMap`).

use super::jstr::{JStr, JStrBuilder};

/// `Double.toString(d)` (JDK 19+ shortest-repr algorithm: Rust's `{:e}` digits, adjusted for the
/// JDK "length 1 or 2" rule; layout follows Java: plain in [1e-3, 1e7), else `d.dddE±n`).
pub fn double_to_string(d: f64) -> String {
	let sci = if d.is_finite() && d != 0.0 { shortest_sci_f64(d.abs()) } else { format!("{:e}", d.abs()) };
	java_float_layout(d.is_nan(), d.is_infinite(), d.is_sign_negative(), d == 0.0, sci)
}

/// `Float.toString(f)`.
pub fn float_to_string(f: f32) -> String {
	let sci = if f.is_finite() && f != 0.0 { shortest_sci_f32(f.abs()) } else { format!("{:e}", f.abs()) };
	java_float_layout(f.is_nan(), f.is_infinite(), f.is_sign_negative(), f == 0.0, sci)
}

// JAVA: Double/Float.toString (JDK 19+): "if the shortest round-tripping decimal has length 1,
// choose the one closest to the exact value among those of length 1 or 2". Rust's `{:e}` always
// takes the closest 1-digit decimal, which differs for tiny subnormals (Double.MIN_VALUE ->
// "4.9E-324", not "5.0E-324"). `{:.1e}` rounds the exact binary value to 2 significant digits;
// if that round-trips it is Java's choice, otherwise keep the 1-digit form.
fn shortest_sci_f64(a: f64) -> String {
	let s = format!("{:e}", a);
	let mant = s.split_once('e').unwrap().0;
	if mant.len() != 1 {
		return s;
	}
	let two = format!("{:.1e}", a);
	if two.parse::<f64>().map_or(false, |p| p.to_bits() == a.to_bits()) {
		// normalize "d.0eN" back to "deN" so the plain layout doesn't print e.g. "0.10"
		let (m, e) = two.split_once('e').unwrap();
		let m = m.strip_suffix(".0").unwrap_or(m);
		format!("{m}e{e}")
	} else {
		s
	}
}

fn shortest_sci_f32(a: f32) -> String {
	let s = format!("{:e}", a);
	let mant = s.split_once('e').unwrap().0;
	if mant.len() != 1 {
		return s;
	}
	let two = format!("{:.1e}", a);
	if two.parse::<f32>().map_or(false, |p| p.to_bits() == a.to_bits()) {
		let (m, e) = two.split_once('e').unwrap();
		let m = m.strip_suffix(".0").unwrap_or(m);
		format!("{m}e{e}")
	} else {
		s
	}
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

/// `AbstractCollection.toString()` (also `List`/`Set`/`ArrayList`/`HashSet`... `toString`, and
/// `Arrays.toString` for non-null arrays): `"[" + ", "-joined elements + "]"`, `"[]"` when empty.
/// `f` is the element's `String.valueOf(e)` at whatever tier the caller has
/// (`|e| e.java_to_string_no_cx()`, `|e| e.java_to_string_root(root)`, `|e| e.java_to_string(cx)`).
/// Java's `"(this Collection)"` self-reference case cannot occur (Rust ownership forbids a
/// collection containing itself).
pub fn collection_to_string<'a, T: 'a + ?Sized>(
	iter: impl IntoIterator<Item = &'a T>,
	mut f: impl FnMut(&T) -> JStr,
) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char(u16::from(b'['));
	let mut first = true;
	for e in iter {
		if !first {
			sb.append_str(", ");
		}
		first = false;
		sb.append(&f(e));
	}
	sb.append_char(u16::from(b']'));
	sb.build()
}

/// `AbstractMap.toString()` (`HashMap`/`LinkedHashMap`/`TreeMap`... `toString`):
/// `"{" + ", "-joined "k=v" + "}"`, `"{}"` when empty. Pass entries in the Java map's own iteration
/// order (`java::util::HashMap` iterates in Java's order). Java's `"(this Map)"` case cannot occur.
pub fn map_to_string<'a, K: 'a + ?Sized, V: 'a + ?Sized>(
	iter: impl IntoIterator<Item = (&'a K, &'a V)>,
	mut fk: impl FnMut(&K) -> JStr,
	mut fv: impl FnMut(&V) -> JStr,
) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char(u16::from(b'{'));
	let mut first = true;
	for (k, v) in iter {
		if !first {
			sb.append_str(", ");
		}
		first = false;
		sb.append(&fk(k));
		sb.append_char(u16::from(b'='));
		sb.append(&fv(v));
	}
	sb.append_char(u16::from(b'}'));
	sb.build()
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

	/// JDK 19+ "length 1 or 2" rule for subnormals (expected strings from JDK 21).
	#[test]
	fn java_subnormal_to_string() {
		for (bits, s) in [(1u64, "4.9E-324"), (2, "9.9E-324"), (4, "2.0E-323"), (10, "4.9E-323")] {
			assert_eq!(double_to_string(f64::from_bits(bits)), s, "{bits}");
		}
		for (bits, s) in [(1u32, "1.4E-45"), (2, "2.8E-45"), (3, "4.2E-45"), (4, "5.6E-45")] {
			assert_eq!(float_to_string(f32::from_bits(bits)), s, "{bits}");
		}
		assert_eq!(double_to_string(0.1), "0.1");
		assert_eq!(double_to_string(100.0), "100.0");
		assert_eq!(double_to_string(1.0e-4), "1.0E-4");
	}

	/// Expected strings from JDK 25: `List.of(1, 2, 3).toString()`, `new ArrayList<>().toString()`,
	/// `Arrays.asList("a", null).toString()`, `LinkedHashMap{a=1, b=null}`, `new HashMap<>()`.
	#[test]
	fn java_collection_to_string() {
		let s = |x: &str| JStr::from(x);
		let ints = [1, 2, 3];
		assert_eq!(collection_to_string(ints.iter(), |i| s(&i.to_string())), s("[1, 2, 3]"));
		let empty: [i32; 0] = [];
		assert_eq!(collection_to_string(empty.iter(), |i| s(&i.to_string())), s("[]"));
		let strs = [Some(s("a")), None];
		assert_eq!(
			collection_to_string(strs.iter(), |e| e.clone().unwrap_or_else(|| s("null"))),
			s("[a, null]")
		);
		let entries = [(s("a"), Some(1)), (s("b"), None)];
		assert_eq!(
			map_to_string(entries.iter().map(|(k, v)| (k, v)), |k| k.clone(), |v| match v {
				Some(i) => s(&i.to_string()),
				None => s("null"),
			}),
			s("{a=1, b=null}")
		);
		let none: [(JStr, JStr); 0] = [];
		assert_eq!(map_to_string(none.iter().map(|(k, v)| (k, v)), |k| k.clone(), |v| v.clone()), s("{}"));
		// unsized elements (`dyn` values)
		let d: [Box<str>; 2] = ["x".into(), "y".into()];
		assert_eq!(collection_to_string(d.iter().map(|b| &**b), |e: &str| s(e)), s("[x, y]"));
	}
}
