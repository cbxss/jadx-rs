// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeBoundInvokeUse.java

use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::ITypeBound;
use crate::core::dex::visitors::typeinference::i_type_bound_dynamic::ITypeBoundDynamic;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::ir::arena::ArenaId;
use crate::ir::context::{Ctx, JavaToString};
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
	/// `cx` is `&mut` because `TypeUtils.replaceClassGenerics` may resolve classes and build
	/// `ClassTypeVarsAttr` (it takes `&mut RootNode`).
	pub fn get_type_cx(&self, cx: &mut Ctx<'_>) -> ArgType {
		let instance_arg: ArgId =
			BaseInvokeNode::get_instance_arg(cx, self.invoke_node).expect("NPE: invokeNode.getInstanceArg()");
		// `Typed.getType()` is nullable: a null instance type makes `replaceClassGenerics` return null.
		let instance_type: Option<ArgType> = InsnArg::get_type(cx, instance_arg);
		let arg_type: Option<ArgType> = Some(RegisterArg::get_type(cx, self.arg));
		self.get_arg_type(cx, instance_type, arg_type)
	}

	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` with `&mut Ctx`: the full body of
	/// the `ITypeBoundDynamic` method. The trait method only gets `&Ctx` and `TypeUtils` needs
	/// `&mut RootNode`, so the trait impl below `todo!`s and points here (same as
	/// `TypeBoundFieldGetAssign::get_type_type_update_info_mut`).
	pub fn get_type_type_update_info_mut(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		let instance_arg: ArgId =
			BaseInvokeNode::get_instance_arg(cx, self.invoke_node).expect("NPE: invokeNode.getInstanceArg()");
		// `updateInfo.getType(..)` is nullable (no pending update for that arg).
		let instance_type: Option<ArgType> = update_info.get_type(cx, instance_arg);
		let arg_type: Option<ArgType> = update_info.get_type(cx, self.arg);
		self.get_arg_type(cx, instance_type, arg_type)
	}

	/// Java `private ArgType getArgType(ArgType instanceType, ArgType argType)`. Both parameters are
	/// nullable in Java: `replaceClassGenerics(instanceType, ..)` returns null for a null
	/// `instanceType` (`genericSourceType == null` check), and then `argType` is returned as is.
	/// The Rust return type is non-null, so a null `argType` result panics as an NPE stand-in.
	fn get_arg_type(&self, cx: &mut Ctx<'_>, instance_type: Option<ArgType>, arg_type: Option<ArgType>) -> ArgType {
		let result_generic: Option<ArgType> = match instance_type {
			Some(instance_type) => {
				// TypeUtils is Copy: copy it out to free the root borrow
				let type_utils: TypeUtils = *cx.root.get_type_utils();
				type_utils.replace_class_generics_arg_type_arg_type(&mut *cx.root, &instance_type, &self.generic_arg_type)
			}
			None => None,
		};
		if let Some(result_generic) = result_generic {
			return result_generic;
		}
		arg_type.expect("NPE: getArgType returned null argType")
	}

	/// Java `public String toString()`:
	/// `"InvokeAssign{" + invokeNode.getCallMth().getShortId() + ", argType=" + genericArgType
	///  + ", currentType=" + getType() + ", instanceArg=" + invokeNode.getInstanceArg() + '}'`.
	pub fn to_jstring(&self, cx: &mut Ctx<'_>) -> JStr {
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

	/// Java `public ArgType getType()` with cx. The body (`get_type_cx(&mut Ctx)`, inherent) calls
	/// `TypeUtils.replaceClassGenerics`, which takes `&mut RootNode`; this trait method gets `&Ctx`.
	fn get_type_cx(&self, _cx: &Ctx<'_>) -> Option<ArgType> {
		todo!(
			"needs &mut Ctx in ITypeBound::get_type_cx: TypeUtils.replaceClassGenerics takes &mut RootNode \
			 (use inherent TypeBoundInvokeUse::get_type_cx(&mut Ctx))"
		)
	}

	/// Java `public RegisterArg getArg()` (line 49).
	fn get_arg(&self) -> Option<ArgId> {
		Some(self.arg)
	}

	/// Java `bound instanceof ITypeBoundDynamic`: this class implements it.
	fn as_dynamic(&self) -> Option<&dyn ITypeBoundDynamic> {
		Some(self)
	}
}

impl ITypeBoundDynamic for TypeBoundInvokeUse {
	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` (line 31).
	fn get_type_type_update_info(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		self.get_type_type_update_info_mut(cx, update_info)
	}
}

impl JavaToString for TypeBoundInvokeUse {
	/// Java `public String toString()`. The body calls `getType()`, which runs
	/// `TypeUtils.replaceClassGenerics` (`&mut RootNode`), and this tier only gets `&Ctx`.
	/// The full body is `to_jstring(&mut Ctx)` above.
	fn java_to_string(&self, _cx: &Ctx<'_>) -> JStr {
		todo!(
			"needs &mut Ctx in JavaToString::java_to_string: TypeBoundInvokeUse.toString() calls getType() -> \
			 TypeUtils.replaceClassGenerics, which takes &mut RootNode (use to_jstring)"
		)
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
