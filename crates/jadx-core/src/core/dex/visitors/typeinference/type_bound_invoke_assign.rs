// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeBoundInvokeAssign.java

use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::ITypeBound;
use crate::core::dex::visitors::typeinference::i_type_bound_dynamic::ITypeBoundDynamic;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::ir::arena::ArenaId;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, InsnId};
use crate::java::hash::identity_hash_stand_in;
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public final class TypeBoundInvokeAssign implements ITypeBoundDynamic`: special dynamic
/// bound for invoke with generics. Bound type calculated using instance generic type.
/// TODO: also can depends on argument types
///
/// Value type (TYPES.tsv: `java` equality). `invokeNode` is a body-scope `InvokeNode`, held as its
/// `InsnId`. Java's `RootNode root` field is `/*&RootNode param*/` in OWNERSHIP.tsv: it is not
/// stored; every use reads `cx.root`, which is the same object the Java constructor received.
#[derive(Clone)]
pub struct TypeBoundInvokeAssign {
	invoke_node: InsnId,
	generic_return_type: ArgType,
}

impl TypeBoundInvokeAssign {
	/// Java `public TypeBoundInvokeAssign(RootNode root, InvokeNode invokeNode, ArgType
	/// genericReturnType)`: single constructor, so `new`.
	pub fn new(invoke_node: InsnId, generic_return_type: ArgType) -> TypeBoundInvokeAssign {
		TypeBoundInvokeAssign { invoke_node, generic_return_type }
	}

	/// Java `public ArgType getType()`, with the `cx` the trait method does not receive:
	/// `getReturnType(getInstanceArg().getType())`. Callers holding a `Ctx` use this; the
	/// `ITypeBound::get_type` impl below cannot (see its `todo!`).
	pub fn get_type_cx(&self, cx: &mut Ctx<'_>) -> ArgType {
		let instance_arg: ArgId = self.get_instance_arg(cx);
		let instance_type: ArgType = InsnArg::get_type(cx, instance_arg).expect("NPE: InsnArg.getType()");
		self.get_return_type(cx, instance_type)
	}

	/// Java `private ArgType getReturnType(ArgType instanceType)`.
	/// `cx` is `&mut`: `TypeUtils.replaceClassGenerics` caches class type vars on the root.
	fn get_return_type(&self, cx: &mut Ctx<'_>, instance_type: ArgType) -> ArgType {
		let mth_decl_type: ArgType;
		// Java `root.getMethodUtils().getMethodDetails(invokeNode)`: the (stateless) handle is cloned
		// out first so `cx` can be passed `&mut`.
		let method_utils = cx.root.get_method_utils().clone();
		let method_details: Option<MethodDetails> =
			method_utils.get_method_details_base_invoke_node(cx, self.invoke_node);
		if let Some(method_details) = method_details {
			// use methods detail to resolve declaration class for virtual invokes
			let mth_info = i_method_details::get_method_info(&*cx.root, &method_details);
			let decl_class = MethodInfo::get_decl_class(&*cx.root, mth_info);
			mth_decl_type = ClassInfo::get_type(&*cx.root, decl_class);
		} else {
			mth_decl_type = instance_type.clone();
		}
		// Java `root.getTypeUtils().replaceClassGenerics(..)`: the (Copy) handle is copied out first.
		let type_utils: TypeUtils = *cx.root.get_type_utils();
		let result_generic: Option<ArgType> = type_utils.replace_class_generics_arg_type_arg_type_arg_type(
			&mut *cx.root,
			&instance_type,
			&mth_decl_type,
			&self.generic_return_type,
		);
		let result: Option<ArgType> = self.process_result_type(result_generic);
		if let Some(result) = result {
			return result;
		}
		let call_mth = InvokeNode::get_call_mth(cx, self.invoke_node);
		MethodInfo::get_return_type(&*cx.root, call_mth)
	}

	/// Java `@Nullable private ArgType processResultType(@Nullable ArgType resultGeneric)`.
	fn process_result_type(&self, result_generic: Option<ArgType>) -> Option<ArgType> {
		let result_generic = match result_generic {
			None => return None,
			Some(t) => t,
		};
		if !result_generic.is_wildcard() {
			return Some(result_generic);
		}
		result_generic.get_wildcard_type()
	}

	/// Java `private InsnArg getInstanceArg()`: `invokeNode.getArg(0)`.
	fn get_instance_arg(&self, cx: &Ctx<'_>) -> ArgId {
		InsnNode::get_arg(cx, self.invoke_node, 0)
	}

	/// Java `public RegisterArg getArg()`: `invokeNode.getResult()`, with the `cx` the trait method
	/// does not receive (see `ITypeBound::get_arg` below).
	pub fn get_arg_cx(&self, cx: &Ctx<'_>) -> Option<ArgId> {
		InsnNode::get_result(cx, self.invoke_node)
	}

	/// Java `public String toString()`:
	/// `"InvokeAssign{" + invokeNode.getCallMth().getShortId() + ", returnType=" + genericReturnType
	///  + ", currentType=" + getType() + ", instanceArg=" + getInstanceArg() + '}'`.
	pub fn to_jstring(&self, cx: &mut Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("InvokeAssign{");
		let call_mth = InvokeNode::get_call_mth(cx, self.invoke_node);
		sb.append(&MethodInfo::get_short_id(&*cx.root, call_mth));
		sb.append_str(", returnType=");
		sb.append(&self.generic_return_type.to_jstring());
		sb.append_str(", currentType=");
		sb.append(&self.get_type_cx(cx).to_jstring());
		sb.append_str(", instanceArg=");
		let instance_arg: ArgId = self.get_instance_arg(cx);
		sb.append(&InsnArg::to_jstring(cx, instance_arg));
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl ITypeBound for TypeBoundInvokeAssign {
	/// Java `public BoundEnum getBound()`.
	fn get_bound(&self) -> BoundEnum {
		BoundEnum::ASSIGN
	}

	/// Java `public ArgType getType()` (line 39). Reads the instance arg through `cx`, and the
	/// trait method has no `cx` parameter. Use `get_type_cx(cx)`; see guide_gaps in the report.
	fn get_type(&self) -> ArgType {
		todo!(
			"TypeBoundInvokeAssign.java:39: ITypeBound.getType() needs cx to read invokeNode.getArg(0); \
			 trait method has no cx parameter (use get_type_cx)"
		)
	}

	/// Java `public RegisterArg getArg()` (line 76). Reads `invokeNode.getResult()` through `cx`,
	/// and the trait method has no `cx` parameter. Use `get_arg_cx(cx)`; see guide_gaps.
	fn get_arg(&self) -> Option<ArgId> {
		todo!(
			"TypeBoundInvokeAssign.java:76: ITypeBound.getArg() needs cx to read invokeNode.getResult(); \
			 trait method has no cx parameter (use get_arg_cx)"
		)
	}

	/// Java `public ArgType getType()` (line 39) with context. The body (`get_type_cx` inherent
	/// method above) needs `&mut Ctx`: `MethodUtils.getMethodDetails` and
	/// `TypeUtils.replaceClassGenerics` write root caches, and this trait method only gets `&Ctx`.
	fn get_type_cx(&self, _cx: &Ctx<'_>) -> Option<ArgType> {
		todo!(
			"needs &mut Ctx in ITypeBound::get_type_cx: MethodUtils.getMethodDetails / \
			 TypeUtils.replaceClassGenerics take &mut (use TypeBoundInvokeAssign::get_type_cx inherent)"
		)
	}

	/// Java `bound instanceof ITypeBoundDynamic`: this class implements it.
	fn as_dynamic(&self) -> Option<&dyn ITypeBoundDynamic> {
		Some(self)
	}
}

impl JavaToString for TypeBoundInvokeAssign {
	/// Java `public String toString()`. The body is `to_jstring(&mut Ctx)` above: `currentType=" +
	/// getType()` needs `&mut Ctx` (root caches), and this trait method only gets `&Ctx`.
	fn java_to_string(&self, _cx: &Ctx<'_>) -> JStr {
		todo!(
			"needs &mut Ctx in JavaToString::java_to_string: toString() calls getType(), which needs \
			 &mut Ctx (use TypeBoundInvokeAssign::to_jstring)"
		)
	}
}

impl TypeBoundInvokeAssign {
	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` (line 34), with the `&mut Ctx` the
	/// trait method does not receive: `getReturnType` needs `&mut` (`MethodUtils.getMethodDetails`
	/// and `TypeUtils.replaceClassGenerics` write root caches). The only caller
	/// (`TypeUpdate.inBounds`) holds `&mut Ctx`.
	pub fn get_type_type_update_info_mut(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		let instance_arg: ArgId = self.get_instance_arg(cx);
		// JAVA: updateInfo.getType(arg) — null only for non-register args; getReturnType would then NPE
		// in replaceClassGenerics (instanceType.getOuterType()).
		let instance_type: ArgType = update_info.get_type(cx, instance_arg).expect("NPE: TypeUpdateInfo.getType()");
		self.get_return_type(cx, instance_type)
	}
}

impl ITypeBoundDynamic for TypeBoundInvokeAssign {
	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` (line 34).
	fn get_type_type_update_info(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		self.get_type_type_update_info_mut(cx, update_info)
	}
}

impl PartialEq for TypeBoundInvokeAssign {
	/// Java `public boolean equals(Object o)`: `invokeNode.equals(that.invokeNode)`, and
	/// `InsnNode.equals` is identity, so this is `InsnId` equality. `getClass() != o.getClass()` is
	/// covered by the static type (the class is final).
	fn eq(&self, other: &Self) -> bool {
		self.invoke_node == other.invoke_node
	}
}

impl Eq for TypeBoundInvokeAssign {}

impl JavaHash for TypeBoundInvokeAssign {
	/// Java `public int hashCode()`: `invokeNode.hashCode()`, which is `InsnNode`'s final identity
	/// hash. Same stand-in as `InsnNode::hash_code` (the arena index, DIVERGENCES.md "identity hash").
	fn java_hash(&self) -> i32 {
		identity_hash_stand_in(self.invoke_node.index())
	}
}
