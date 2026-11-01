// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeUpdateRequest.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::visitors::typeinference::i_type_update_callback::ITypeUpdateCallback;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, Shared};
use crate::java::{JStr, JStrBuilder};

/// Java `public class TypeUpdateRequest`. Value class with identity equality (TYPES.tsv).
/// `arg` is an arena object (`InsnArg` -> `ArgId`, OWNERSHIP.tsv body scope); `callback` is an
/// interface handle, so `Shared<dyn ITypeUpdateCallback>` (PORTING.md rule 9).
pub struct TypeUpdateRequest {
	/// Java `private final InsnArg arg;`
	arg: ArgId,
	/// Java `private final ArgType candidateType;`
	candidate_type: ArgType,
	/// Java `private final boolean direct;`
	direct: bool,
	/// Java `private final @Nullable ITypeUpdateCallback callback;`
	callback: Option<Shared<dyn ITypeUpdateCallback>>,
}

impl TypeUpdateRequest {
	/// Java `public TypeUpdateRequest(InsnArg arg, ArgType candidateType, boolean direct,
	/// @Nullable ITypeUpdateCallback callback)`.
	pub fn new(
		arg: ArgId,
		candidate_type: ArgType,
		direct: bool,
		callback: Option<Shared<dyn ITypeUpdateCallback>>,
	) -> TypeUpdateRequest {
		TypeUpdateRequest {
			arg,
			candidate_type,
			direct,
			callback,
		}
	}

	/// Java `public InsnArg getArg()`.
	pub fn get_arg(&self) -> ArgId {
		self.arg
	}

	/// Java `public ArgType getCandidateType()`.
	pub fn get_candidate_type(&self) -> ArgType {
		self.candidate_type.clone()
	}

	/// Java `public boolean isDirect()`.
	pub fn is_direct(&self) -> bool {
		self.direct
	}

	/// Java `public @Nullable ITypeUpdateCallback getCallback()`. Returns a clone of the handle,
	/// so callers keep the same callback object (identity).
	pub fn get_callback(&self) -> Option<Shared<dyn ITypeUpdateCallback>> {
		self.callback.clone()
	}

	/// Java `@Override public String toString()`:
	/// `"TypeUpdateRequest{arg=" + arg + ", candidateType=" + candidateType + '}'`.
	/// `arg.toString()` renders IR, so this takes `cx`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("TypeUpdateRequest{arg=");
		sb.append(&InsnArg::to_jstring(cx, self.arg));
		sb.append_str(", candidateType=");
		sb.append(&self.candidate_type.to_jstring());
		sb.append_char(u16::from(b'}'));
		sb.build()
	}
}

/// Java `Object.toString()` on a `TypeUpdateRequest` held generically (`"" + request`,
/// `Utils.listToString(queue)`).
impl JavaToString for TypeUpdateRequest {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
