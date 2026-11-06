// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/JumpInfo.java

use crate::core::utils::insn_utils;
use crate::java::hash::JavaHash;
use crate::java::{JStr, JStrBuilder};

/// Java `public class JumpInfo`.
///
/// Value type with two `private final int` fields (OWNERSHIP.tsv: `src`, `dest` are `i32`, final,
/// value). No superclass, no interfaces. Equality is by value (TYPES.tsv: `value`), so the
/// Java `equals`/`hashCode` pair maps to `PartialEq`/`Eq` (derived: compares `dest` and `src`,
/// which is exactly Java's `dest == other.dest && src == other.src`; Java's `getClass()` check
/// is always true for this single class) and `JavaHash`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JumpInfo {
	src: i32,
	dest: i32,
}

impl JumpInfo {
	/// Java `public JumpInfo(int src, int dest)`. Single constructor, so the name is `new`.
	pub fn new(src: i32, dest: i32) -> JumpInfo {
		JumpInfo { src, dest }
	}

	/// Java `public int getSrc()`.
	pub fn get_src(&self) -> i32 {
		self.src
	}

	/// Java `public int getDest()`.
	pub fn get_dest(&self) -> i32 {
		self.dest
	}

	/// Java `public String toString()`: `"JUMP: " + formatOffset(src) + " -> " + formatOffset(dest)`.
	/// `InsnUtils.formatOffset` renders `?` for negative offsets and `0x%04x` otherwise.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("JUMP: ");
		sb.append(&insn_utils::format_offset(self.src));
		sb.append_str(" -> ");
		sb.append(&insn_utils::format_offset(self.dest));
		sb.build()
	}
}

impl JavaHash for JumpInfo {
	/// Java `public int hashCode()`: `31 * dest + src` (32-bit wrapping, as Java `int`).
	fn java_hash(&self) -> i32 {
		self.dest.wrapping_mul(31).wrapping_add(self.src)
	}
}

crate::java_to_string_no_cx!(JumpInfo);

// PORTING.md 25 L1: holds no body ID (`AttrList` element).
crate::trace_none!(JumpInfo);
