// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeBoundCheckCastAssign.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::index_insn_node::IndexInsnNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::ITypeBound;
use crate::core::dex::visitors::typeinference::i_type_bound_dynamic::ITypeBoundDynamic;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, InsnId};
use crate::java::{JStr, JStrBuilder};

/// Java `public final class TypeBoundCheckCastAssign implements ITypeBoundDynamic`: allow ignoring
/// down casts (return arg type instead cast type). Such casts will be removed later.
///
/// Value type with identity equality (TYPES.tsv). `insn` is a body-scope `IndexInsnNode`, held as
/// its `InsnId`. Java's `RootNode root` field is `/*&RootNode param*/` in OWNERSHIP.tsv: it is not
/// stored; every use reads `cx.root`, which is the same object the Java constructor received.
#[derive(Clone)]
pub struct TypeBoundCheckCastAssign {
	insn: InsnId,
}

impl TypeBoundCheckCastAssign {
	/// Java `public TypeBoundCheckCastAssign(RootNode root, IndexInsnNode insn)`.
	pub fn new(insn: InsnId) -> TypeBoundCheckCastAssign {
		TypeBoundCheckCastAssign { insn }
	}

	/// Java `private ArgType getReturnType(ArgType argType)`.
	fn get_return_type(&self, cx: &Ctx<'_>, arg_type: ArgType) -> ArgType {
		let cast_type: ArgType = IndexInsnNode::get_index_as_type(cx, self.insn);
		// JAVA: root.getTypeCompare() → root.getTypeUpdate().getTypeCompare()
		let type_compare = cx.root.get_type_update().get_type_compare();
		let result = type_compare.get().compare_types_arg_type_arg_type(&*cx.root, &arg_type, &cast_type);
		if result.is_narrow() {
			arg_type
		} else {
			cast_type
		}
	}

	/// Java `public ArgType getType()`, with the `cx` the trait method does not receive:
	/// `getReturnType(insn.getArg(0).getType())`. Callers holding a `Ctx` use this; the
	/// `ITypeBound::get_type` impl below cannot (see its `todo!`).
	pub fn get_type_cx(&self, cx: &Ctx<'_>) -> ArgType {
		let arg: ArgId = InsnNode::get_arg(cx, self.insn, 0);
		let arg_type: ArgType = InsnArg::get_type(cx, arg).expect("NPE: InsnArg.getType()");
		self.get_return_type(cx, arg_type)
	}

	/// Java `public @Nullable RegisterArg getArg()`: `insn.getResult()`, with the `cx` the trait
	/// method does not receive (see `ITypeBound::get_arg` below).
	pub fn get_arg_cx(&self, cx: &Ctx<'_>) -> Option<ArgId> {
		InsnNode::get_result(cx, self.insn)
	}

	/// Java `public IndexInsnNode getInsn()`.
	pub fn get_insn(&self) -> InsnId {
		self.insn
	}

	/// Java `public String toString()`:
	/// `"CHECK_CAST_ASSIGN{(" + insn.getIndex() + ") " + insn.getArg(0).getType() + "}"`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CHECK_CAST_ASSIGN{(");
		// `insn.getIndex()` is an `Object` (the cast `ArgType`): `String.valueOf` → `toString`.
		sb.append(&IndexInsnNode::get_index(cx, self.insn).to_jstring(cx));
		sb.append_str(") ");
		// `insn.getArg(0).getType()` in string concatenation: a null type prints "null".
		let arg: ArgId = InsnNode::get_arg(cx, self.insn, 0);
		match InsnArg::get_type(cx, arg) {
			Some(t) => {
				sb.append(&t.to_jstring());
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str("}");
		sb.build()
	}
}

impl ITypeBound for TypeBoundCheckCastAssign {
	/// Java `public BoundEnum getBound()`.
	fn get_bound(&self) -> BoundEnum {
		BoundEnum::ASSIGN
	}

	/// Java `public ArgType getType()` (line 34). Reads `insn.getArg(0)` through `cx`, and the
	/// trait method has no `cx` parameter. Use `get_type_cx(cx)`; see guide_gaps in the report.
	fn get_type(&self) -> ArgType {
		todo!(
			"TypeBoundCheckCastAssign.java:34: ITypeBound.getType() needs cx to read insn.getArg(0); \
			 trait method has no cx parameter (use get_type_cx)"
		)
	}

	/// Java `public @Nullable RegisterArg getArg()` (line 45). Reads `insn.getResult()` through
	/// `cx`, and the trait method has no `cx` parameter. Use `get_arg_cx(cx)`; see guide_gaps.
	fn get_arg(&self) -> Option<ArgId> {
		todo!(
			"TypeBoundCheckCastAssign.java:45: ITypeBound.getArg() needs cx to read insn.getResult(); \
			 trait method has no cx parameter (use get_arg_cx)"
		)
	}

	/// Java `public ArgType getType()` with `cx` (see `get_type_cx` above).
	fn get_type_cx(&self, cx: &mut Ctx<'_>) -> Option<ArgType> {
		Some(TypeBoundCheckCastAssign::get_type_cx(self, cx))
	}

	/// Java `public @Nullable RegisterArg getArg()` with `cx` (see `get_arg_cx` above).
	fn get_arg_cx(&self, cx: &Ctx<'_>) -> Option<ArgId> {
		TypeBoundCheckCastAssign::get_arg_cx(self, cx)
	}

	/// Java `bound instanceof ITypeBoundDynamic`: true.
	fn as_dynamic(&self) -> Option<&dyn ITypeBoundDynamic> {
		Some(self)
	}
}

impl JavaToString for TypeBoundCheckCastAssign {
	/// Java `public String toString()`.
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

impl ITypeBoundDynamic for TypeBoundCheckCastAssign {
	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` (line 29).
	fn get_type_type_update_info(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		let arg: ArgId = InsnNode::get_arg(cx, self.insn, 0);
		// `updateInfo.getType(arg)` is nullable (falls back to `arg.getType()`); Java passes it on
		// to `compareTypes`, which dereferences it (NPE on null).
		let arg_type: ArgType = update_info.get_type(cx, arg).expect("NPE: TypeUpdateInfo.getType()");
		self.get_return_type(cx, arg_type)
	}
}
