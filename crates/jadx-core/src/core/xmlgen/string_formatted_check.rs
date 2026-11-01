// Ported from jadx-core/src/main/java/jadx/core/xmlgen/StringFormattedCheck.java

use crate::java::{JList, JStr, JavaHash};

/*
 * This class contains source code form https://github.com/iBotPeaches/Apktool/
 * see:
 * https://github.com/iBotPeaches/Apktool/blob/master/brut.apktool/apktool-lib/src/main/java/brut/
 * androlib/res/xml/ResXmlEncoders.java
 */
// JAVA: class StringFormattedCheck has only static members — ported as free functions in this module

pub fn has_multiple_non_positional_substitutions(str: &JStr) -> bool {
	let tuple: Duo<JList<i32>, JList<i32>> = find_substitutions(str, 4);
	let m1 = tuple.m1.as_ref().expect("NPE: tuple.m1");
	let m2 = tuple.m2.as_ref().expect("NPE: tuple.m2");
	!m1.is_empty() && (m1.len() as i32).wrapping_add(m2.len() as i32) > 1
}

struct Duo<T1, T2> {
	pub m1: Option<T1>,
	pub m2: Option<T2>,
}

impl<T1, T2> Duo<T1, T2> {
	pub fn new(t1: Option<T1>, t2: Option<T2>) -> Duo<T1, T2> {
		Duo { m1: t1, m2: t2 }
	}
}

impl<T1: PartialEq, T2: PartialEq> PartialEq for Duo<T1, T2> {
	fn eq(&self, other: &Duo<T1, T2>) -> bool {
		// JAVA: obj == null unreachable — Rust reference is never null
		// JAVA: getClass() != obj.getClass() unreachable — statically the same type
		if self.m1 != other.m1 {
			return false;
		}
		self.m2 == other.m2
	}
}

impl<T1: Eq, T2: Eq> Eq for Duo<T1, T2> {}

impl<T1: JavaHash, T2: JavaHash> JavaHash for Duo<T1, T2> {
	fn java_hash(&self) -> i32 {
		let mut hash: i32 = 3;
		hash = 71i32
			.wrapping_mul(hash)
			.wrapping_add(match &self.m1 {
				Some(m1) => m1.java_hash(),
				None => 0,
			});
		hash = 71i32
			.wrapping_mul(hash)
			.wrapping_add(match &self.m2 {
				Some(m2) => m2.java_hash(),
				None => 0,
			});
		hash
	}
}

/**
 * It returns a tuple of:
 * - a list of offsets of non positional substitutions. non-pos is defined as any "%" which isn't
 * "%%" nor "%\d+\$"
 * - a list of offsets of positional substitutions
 */
fn find_substitutions(str: &JStr, mut non_pos_max: i32) -> Duo<JList<i32>, JList<i32>> {
	if non_pos_max == -1 {
		non_pos_max = i32::MAX;
	}
	let mut pos: i32;
	let mut pos2: i32 = 0;
	let mut non_positional: JList<i32> = JList::new();
	let mut positional: JList<i32> = JList::new();

	// JAVA: str == null unreachable — non-null param (PORTING Resolved question 3; sole caller
	// ResXmlGen.java:257 dereferences valueStr via valueStr.contains("%") first)

	let length: i32 = str.len_utf16() as i32;
	let percent = JStr::from_utf16(&['%' as u16]);

	loop {
		pos = str.index_of_from(&percent, pos2);
		if pos == -1 {
			break;
		}
		pos2 = pos.wrapping_add(1);
		if pos2 == length {
			non_positional.add(pos);
			break;
		}
		let mut c: u16 = str.char_at(pos2);
		pos2 = pos2.wrapping_add(1);
		if c == '%' as u16 {
			continue;
		}
		if c >= '0' as u16 && c <= '9' as u16 && pos2 < length {
			loop {
				c = str.char_at(pos2);
				pos2 = pos2.wrapping_add(1);
				if !(c >= '0' as u16 && c <= '9' as u16 && pos2 < length) {
					break;
				}
			}
			if c == '$' as u16 {
				positional.add(pos);
				continue;
			}
		}

		non_positional.add(pos);
		if non_positional.len() as i32 >= non_pos_max {
			break;
		}
	}

	Duo::new(Some(non_positional), Some(positional))
}
