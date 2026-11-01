// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeUpdateEntry.java

use std::cmp::Ordering;

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::ArgId;
use crate::java::{JStr, JStrBuilder};

/// Java `public final class TypeUpdateEntry implements Comparable<TypeUpdateEntry>`: one pending
/// type update for an `InsnArg`, stored in `TypeUpdateInfo.updateMap`.
///
/// Identity equality (TYPES.tsv: no `equals`/`hashCode` override), so no `PartialEq`/`JavaHash`.
/// `compareTo` is `compare_to` (inherent): sorting by `seq` is done by the caller with
/// `sort_by(TypeUpdateEntry::compare_to)`, since a total `Ord` would have to agree with the
/// identity `equals`, which it does not.
pub struct TypeUpdateEntry {
	/// Java `private final int seq;`
	seq: i32,
	/// Java `private final InsnArg arg;`: an `ArgId` in the current body (OWNERSHIP.tsv `body-value`).
	arg: ArgId,
	/// Java `private final ArgType type;` (`type` is a Rust keyword, so `type_`).
	type_: ArgType,
}

impl TypeUpdateEntry {
	/// Java `public TypeUpdateEntry(int seq, InsnArg arg, ArgType type)`.
	pub fn new(seq: i32, arg: ArgId, type_: ArgType) -> TypeUpdateEntry {
		TypeUpdateEntry { seq, arg, type_ }
	}

	/// Java `public int getSeq()`.
	pub fn get_seq(&self) -> i32 {
		self.seq
	}

	/// Java `public InsnArg getArg()`. `ArgId` is a Copy handle, so it is returned by value.
	pub fn get_arg(&self) -> ArgId {
		self.arg
	}

	/// Java `public ArgType getType()`.
	pub fn get_type(&self) -> &ArgType {
		&self.type_
	}

	/// Java `public int compareTo(TypeUpdateEntry other)`: `Integer.compare(this.seq, other.seq)`.
	pub fn compare_to(&self, other: &TypeUpdateEntry) -> Ordering {
		self.seq.cmp(&other.seq)
	}

	/// Java `@Override public String toString()`:
	/// `type + " -> " + arg.toShortString() + " in " + arg.getParentInsn()`.
	/// `toShortString()` and the parent `InsnNode.toString()` render IR, so this takes `cx`.
	/// A null parent (`InsnArg.parentInsn` is `@Nullable`) concatenates as `"null"`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.type_.to_jstring());
		sb.append_str(" -> ");
		sb.append(&InsnArg::to_short_string(cx, self.arg));
		sb.append_str(" in ");
		match InsnArg::get_parent_insn(cx, self.arg) {
			Some(insn) => {
				sb.append(&InsnNode::to_jstring(cx, insn));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

impl JavaToString for TypeUpdateEntry {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
