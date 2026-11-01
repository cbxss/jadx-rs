// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/shrink/WrapInfo.java

use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, InsnId};
use crate::java::{JStr, JStrBuilder};

/// Java `final class WrapInfo`: value pair of the assign insn and the register arg it replaces.
pub(crate) struct WrapInfo {
	insn: InsnId,
	arg: ArgId,
}

impl WrapInfo {
	/// Java `WrapInfo(InsnNode assignInsn, RegisterArg arg)`.
	pub(crate) fn new(assign_insn: InsnId, arg: ArgId) -> WrapInfo {
		WrapInfo {
			insn: assign_insn,
			arg,
		}
	}

	/// Java `InsnNode getInsn()`.
	pub(crate) fn get_insn(&self) -> InsnId {
		self.insn
	}

	/// Java `RegisterArg getArg()`.
	pub(crate) fn get_arg(&self) -> ArgId {
		self.arg
	}

	/// Java `@Override public String toString()`: `"WrapInfo: " + arg + " -> " + insn`.
	pub(crate) fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("WrapInfo: ");
		sb.append(&RegisterArg::to_jstring(cx, self.arg));
		sb.append_str(" -> ");
		sb.append(&InsnNode::to_jstring(cx, self.insn));
		sb.build()
	}
}

/// `toString()` of a `WrapInfo` held generically (`Utils.listToString`, `"" + obj`).
impl JavaToString for WrapInfo {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
