// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/MappedElementKind.java
//! `public enum MappedElementKind { CLASS(0), FIELD(1), METHOD(1), METHOD_ARG(2), METHOD_VAR(2);
//! public final int level; }` — no `toString` override, so `name()` is the Java constant name.

use jadx_java::java::util::JavaEnum;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MappedElementKind {
	Class,
	Field,
	Method,
	MethodArg,
	MethodVar,
}

impl MappedElementKind {
	/// Java `public final int level`.
	pub fn level(self) -> i32 {
		match self {
			MappedElementKind::Class => 0,
			MappedElementKind::Field | MappedElementKind::Method => 1,
			MappedElementKind::MethodArg | MappedElementKind::MethodVar => 2,
		}
	}

	/// Java `Enum.name()` (also `toString()`).
	pub fn name(self) -> &'static str {
		match self {
			MappedElementKind::Class => "CLASS",
			MappedElementKind::Field => "FIELD",
			MappedElementKind::Method => "METHOD",
			MappedElementKind::MethodArg => "METHOD_ARG",
			MappedElementKind::MethodVar => "METHOD_VAR",
		}
	}
}

impl JavaEnum for MappedElementKind {
	/// Java `MappedElementKind.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		MappedElementKind::Class,
		MappedElementKind::Field,
		MappedElementKind::Method,
		MappedElementKind::MethodArg,
		MappedElementKind::MethodVar,
	];

	fn ordinal(self) -> usize {
		self as usize
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Printed by jshell against mapping-io-0.8.0.jar:
	/// `for (var k : MappedElementKind.values()) System.out.println(k.ordinal()+" "+k.name()+" "+k.level+" "+k);`
	const EXPECTED: &str = "0 CLASS 0 CLASS\n1 FIELD 1 FIELD\n2 METHOD 1 METHOD\n3 METHOD_ARG 2 METHOD_ARG\n4 METHOD_VAR 2 METHOD_VAR\n";

	#[test]
	fn values_match_real_library() {
		let mut out = String::new();
		for &k in MappedElementKind::VALUES {
			out.push_str(&format!("{} {} {} {}\n", k.ordinal(), k.name(), k.level(), k.name()));
		}
		assert_eq!(out, EXPECTED);
	}
}
