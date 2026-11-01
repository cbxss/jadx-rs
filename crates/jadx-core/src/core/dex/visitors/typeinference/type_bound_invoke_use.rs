// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeBoundInvokeUse.java

use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::ITypeBound;
use crate::core::dex::visitors::typeinference::i_type_bound_dynamic::ITypeBoundDynamic;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId};
use crate::java::hash::identity_hash_stand_in;
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public final class TypeBoundInvokeUse implements ITypeBoundDynamic`: special dynamic
/// bound for invoke with generics. Arguments bound type calculated using instance generic type.
///
/// Value type (TYPES.tsv: `java` equality). `invokeNode` is a body-scope `BaseInvokeNode`, held as
/// its `InsnId`; `arg` is a body-scope `RegisterArg`, held as its `ArgId`. Java's `RootNode root`
/// field is `/*&RootNode param*/` in OWNERSHIP.tsv: it is not stored; every use reads `cx.root`,
/// which is the same object the Java constructor received.
#[derive(Clone)]
pub struct TypeBoundInvokeUse {
	invoke_node: InsnId,
	arg: ArgId,
	generic_arg_type: ArgType,
}

impl TypeBoundInvokeUse {
	/// Java `public TypeBoundInvokeUse(RootNode root, BaseInvokeNode invokeNode, RegisterArg arg,
	/// ArgType genericArgType)`: single constructor, so `new`.
	pub fn new(invoke_node: InsnId, arg: ArgId, generic_arg_type: ArgType) -> TypeBoundInvokeUse {
		TypeBoundInvokeUse { invoke_node, arg, generic_arg_type }
	}

	/// Java `public ArgType getType()`, with the `cx` the trait method does not receive:
	/// `getArgType(invokeNode.getInstanceArg().getType(), arg.getType())`. Callers holding a `Ctx`
	/// use this; the `ITypeBound::get_type` impl below cannot (see its `todo!`).
	pub fn get_type_cx(&self, cx: &Ctx<'_>) -> ArgType {
		let instance_arg: ArgId =
			BaseInvokeNode::get_instance_arg(cx, self.invoke_node).expect("NPE: invokeNode.getInstanceArg()");
		let instance_type: ArgType = InsnArg::get_type(cx, instance_arg).expect("NPE: InsnArg.getType()");
		let arg_type: ArgType = RegisterArg::get_type(cx, self.arg);
		self.get_arg_type(cx, instance_type, arg_type)
	}

	/// Java `private ArgType getArgType(ArgType instanceType, ArgType argType)`.
	fn get_arg_type(&self, cx: &Ctx<'_>, instance_type: ArgType, arg_type: ArgType) -> ArgType {
		let result_generic: Option<ArgType> = cx.root.get_type_utils().replace_class_generics_arg_type_arg_type(
			&*cx.root,
			&instance_type,
			&self.generic_arg_type,
		);
		if let Some(result_generic) = result_generic {
			return result_generic;
		}
		arg_type
	}

	/// Java `public String toString()`:
	/// `"InvokeAssign{" + invokeNode.getCallMth().getShortId() + ", argType=" + genericArgType
	///  + ", currentType=" + getType() + ", instanceArg=" + invokeNode.getInstanceArg() + '}'`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("InvokeAssign{");
		let call_mth = BaseInvokeNode::get_call_mth(cx, self.invoke_node);
		sb.append(&MethodInfo::get_short_id(&*cx.root, call_mth));
		sb.append_str(", argType=");
		sb.append(&self.generic_arg_type.to_jstring());
		sb.append_str(", currentType=");
		sb.append(&self.get_type_cx(cx).to_jstring());
		sb.append_str(", instanceArg=");
		// `invokeNode.getInstanceArg()` is nullable: string concatenation prints "null".
		match BaseInvokeNode::get_instance_arg(cx, self.invoke_node) {
			Some(instance_arg) => {
				sb.append(&InsnArg::to_jstring(cx, instance_arg));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl ITypeBound for TypeBoundInvokeUse {
	/// Java `public BoundEnum getBound()`.
	fn get_bound(&self) -> BoundEnum {
		BoundEnum::USE
	}

	/// Java `public ArgType getType()` (line 36). Reads the instance arg through `cx`, and the
	/// trait method has no `cx` parameter. Use `get_type_cx(cx)`; see guide_gaps in the report.
	fn get_type(&self) -> ArgType {
		todo!(
			"TypeBoundInvokeUse.java:36: ITypeBound.getType() needs cx to read invokeNode.getInstanceArg() \
			 and arg.getType(); trait method has no cx parameter (use get_type_cx)"
		)
	}

	/// Java `public RegisterArg getArg()` (line 49).
	fn get_arg(&self) -> Option<ArgId> {
		Some(self.arg)
	}
}

impl ITypeBoundDynamic for TypeBoundInvokeUse {
	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` (line 31).
	fn get_type_type_update_info(&self, cx: &Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		let instance_arg: ArgId =
			BaseInvokeNode::get_instance_arg(cx, self.invoke_node).expect("NPE: invokeNode.getInstanceArg()");
		let instance_type: ArgType = update_info.get_type(cx, instance_arg);
		let arg_type: ArgType = update_info.get_type(cx, self.arg);
		self.get_arg_type(cx, instance_type, arg_type)
	}
}

impl PartialEq for TypeBoundInvokeUse {
	/// Java `public boolean equals(Object o)`: `invokeNode.equals(that.invokeNode)`, and
	/// `InsnNode.equals` is identity, so this is `InsnId` equality. `getClass() != o.getClass()` is
	/// covered by the static type (the class is final).
	fn eq(&self, other: &Self) -> bool {
		self.invoke_node == other.invoke_node
	}
}

impl Eq for TypeBoundInvokeUse {}

impl JavaHash for TypeBoundInvokeUse {
	/// Java `public int hashCode()`: `invokeNode.hashCode()`, which is `InsnNode`'s final identity
	/// hash. Same stand-in as `InsnNode::hash_code` (the arena index, DIVERGENCES.md "identity hash").
	fn java_hash(&self) -> i32 {
		identity_hash_stand_in(self.invoke_node.index())
	}
}
