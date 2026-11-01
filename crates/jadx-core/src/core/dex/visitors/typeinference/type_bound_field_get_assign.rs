// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeBoundFieldGetAssign.java

use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::ITypeBound;
use crate::core::dex::visitors::typeinference::i_type_bound_dynamic::ITypeBoundDynamic;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::ir::arena::ArenaId;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, FieldInfoId, InsnId};
use crate::java::hash::identity_hash_stand_in;
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public final class TypeBoundFieldGetAssign implements ITypeBoundDynamic`: dynamic bound
/// for instance field get of generic type. Bound type calculated using instance generic type.
///
/// Value type (TYPES.tsv: `java` equality). `getNode` is a body-scope `IndexInsnNode`, held as its
/// `InsnId`; `fieldInfo` is a root-interned `FieldInfoId`. Java's `RootNode root` field is
/// `/*&RootNode param*/` in OWNERSHIP.tsv: it is not stored; every use reads `cx.root`, which is
/// the same object the Java constructor received.
#[derive(Clone)]
pub struct TypeBoundFieldGetAssign {
	get_node: InsnId,
	field_info: FieldInfoId,
	init_type: ArgType,
}

impl TypeBoundFieldGetAssign {
	/// Java `public TypeBoundFieldGetAssign(RootNode root, IndexInsnNode getNode, ArgType initType)`:
	/// single constructor, so `new`. Takes `cx` to read `getNode.getIndex()`.
	pub fn new(cx: &Ctx<'_>, get_node: InsnId, init_type: ArgType) -> TypeBoundFieldGetAssign {
		// Java `(FieldInfo) getNode.getIndex()`
		let field_info: FieldInfoId = match IndexInsnNode::get_index(cx, get_node) {
			InsnIndex::Field(fi) => *fi,
			_ => panic!("ClassCastException: index cannot be cast to FieldInfo"),
		};
		TypeBoundFieldGetAssign { get_node, field_info, init_type }
	}

	/// Java `public ArgType getType()`, with the `cx` the trait method does not receive:
	/// `getResultType(getInstanceArg().getType())`. Callers holding a `Ctx` use this; the
	/// `ITypeBound::get_type` impl below cannot (see its `todo!`).
	/// `&mut Ctx`: `TypeUtils.replaceClassGenerics` takes `&mut RootNode` (lazy class-type-vars cache).
	pub fn get_type_cx(&self, cx: &mut Ctx<'_>) -> ArgType {
		let instance_arg: ArgId = self.get_instance_arg(cx);
		let instance_type: Option<ArgType> = InsnArg::get_type(cx, instance_arg);
		self.get_result_type(cx, instance_type)
	}

	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` with `&mut Ctx`: the full body of
	/// the `ITypeBoundDynamic` method. The trait method only gets `&Ctx` and `TypeUtils` needs
	/// `&mut RootNode`, so the trait impl below `todo!`s and points here.
	pub fn get_type_type_update_info_mut(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		let instance_arg: ArgId = self.get_instance_arg(cx);
		let instance_type: Option<ArgType> = update_info.get_type(cx, instance_arg);
		self.get_result_type(cx, instance_type)
	}

	/// Java `private ArgType getResultType(ArgType instanceType)`. `instanceType` is nullable
	/// (`Typed.type`); Java `replaceClassGenerics` returns null for a null `genericSourceType`
	/// (= `instanceType` in the 2-arg overload), so `None` falls through to `initType`.
	fn get_result_type(&self, cx: &mut Ctx<'_>, instance_type: Option<ArgType>) -> ArgType {
		let result_generic: Option<ArgType> = match instance_type {
			Some(instance_type) => {
				// TypeUtils is Copy: copy it out to free the root borrow
				let type_utils: TypeUtils = *cx.root.get_type_utils();
				type_utils.replace_class_generics_arg_type_arg_type(&mut *cx.root, &instance_type, &self.init_type)
			}
			// JAVA: replaceClassGenerics: if (typeWithGeneric == null || genericSourceType == null) return null;
			None => None,
		};
		if let Some(result_generic) = result_generic {
			if !result_generic.is_wildcard() {
				return result_generic;
			}
		}
		self.init_type.clone() // TODO: check if this type is allowed in current scope
	}

	/// Java `private InsnArg getInstanceArg()`.
	fn get_instance_arg(&self, cx: &Ctx<'_>) -> ArgId {
		InsnNode::get_arg(cx, self.get_node, 0)
	}

	/// Java `public RegisterArg getArg()`: `getNode.getResult()`, with the `cx` the trait method
	/// does not receive (see `ITypeBound::get_arg` below).
	pub fn get_arg_cx(&self, cx: &Ctx<'_>) -> Option<ArgId> {
		InsnNode::get_result(cx, self.get_node)
	}

	/// Java `public String toString()`:
	/// `"FieldGetAssign{" + fieldInfo + ", type=" + getType() + ", instanceArg=" + getInstanceArg()
	///  + '}'`.
	/// `&mut Ctx` because `getType()` needs it (see `get_type_cx`).
	pub fn to_jstring(&self, cx: &mut Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("FieldGetAssign{");
		sb.append(&FieldInfo::to_jstring(&*cx.root, self.field_info));
		sb.append_str(", type=");
		sb.append(&self.get_type_cx(cx).to_jstring());
		sb.append_str(", instanceArg=");
		sb.append(&InsnArg::to_jstring(cx, self.get_instance_arg(cx)));
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl ITypeBound for TypeBoundFieldGetAssign {
	/// Java `public BoundEnum getBound()`.
	fn get_bound(&self) -> BoundEnum {
		BoundEnum::ASSIGN
	}

	/// Java `public ArgType getType()` (line 38). Reads the instance arg through `cx`, and the
	/// trait method has no `cx` parameter. Use `get_type_cx(cx)`; see guide_gaps in the report.
	fn get_type(&self) -> ArgType {
		todo!(
			"TypeBoundFieldGetAssign.java:38: ITypeBound.getType() needs cx to read getNode.getArg(0); \
			 trait method has no cx parameter (use get_type_cx)"
		)
	}

	/// Java `public RegisterArg getArg()` (line 55). Reads `getNode.getResult()` through `cx`, and
	/// the trait method has no `cx` parameter. Use `get_arg_cx(cx)`; see guide_gaps.
	fn get_arg(&self) -> Option<ArgId> {
		todo!(
			"TypeBoundFieldGetAssign.java:55: ITypeBound.getArg() needs cx to read getNode.getResult(); \
			 trait method has no cx parameter (use get_arg_cx)"
		)
	}

	/// Java `public ArgType getType()` (line 38) with `cx`. The body (`get_type_cx` inherent above)
	/// calls `TypeUtils.replaceClassGenerics`, which takes `&mut RootNode` (resolves classes and
	/// caches `ClassTypeVarsAttr`), and this trait method only receives `&Ctx`. Callers holding a
	/// `&mut Ctx` use `TypeBoundFieldGetAssign::get_type_cx`.
	fn get_type_cx(&self, _cx: &Ctx<'_>) -> Option<ArgType> {
		todo!(
			"needs &mut Ctx in ITypeBound::get_type_cx: TypeBoundFieldGetAssign.getType() calls \
			 TypeUtils.replaceClassGenerics, which takes &mut RootNode (use inherent get_type_cx(&mut Ctx))"
		)
	}

	/// Java `bound instanceof ITypeBoundDynamic`: true.
	fn as_dynamic(&self) -> Option<&dyn ITypeBoundDynamic> {
		Some(self)
	}
}

impl JavaToString for TypeBoundFieldGetAssign {
	/// Java `public String toString()`. The body (`to_jstring` above) calls `getType()`, which needs
	/// `&mut RootNode` for `TypeUtils.replaceClassGenerics`; `JavaToString` only receives `&Ctx`.
	fn java_to_string(&self, _cx: &Ctx<'_>) -> JStr {
		todo!(
			"needs &mut Ctx in JavaToString::java_to_string: TypeBoundFieldGetAssign.toString() calls getType() -> \
			 TypeUtils.replaceClassGenerics, which takes &mut RootNode (use inherent to_jstring(&mut Ctx))"
		)
	}
}

impl ITypeBoundDynamic for TypeBoundFieldGetAssign {
	/// Java `public ArgType getType(TypeUpdateInfo updateInfo)` (line 33).
	fn get_type_type_update_info(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType {
		self.get_type_type_update_info_mut(cx, update_info)
	}
}

impl PartialEq for TypeBoundFieldGetAssign {
	/// Java `public boolean equals(Object o)`: `getNode.equals(that.getNode)`, and `InsnNode.equals`
	/// is final identity, so this is `InsnId` equality. `this == o` is subsumed by it, and
	/// `getClass() != o.getClass()` is covered by the static type (the class is final).
	fn eq(&self, other: &Self) -> bool {
		self.get_node == other.get_node
	}
}

impl Eq for TypeBoundFieldGetAssign {}

impl JavaHash for TypeBoundFieldGetAssign {
	/// Java `public int hashCode()`: `getNode.hashCode()`, which is `InsnNode`'s final identity
	/// hash. Same stand-in as `InsnNode::hash_code` (the arena index, DIVERGENCES.md "identity hash").
	fn java_hash(&self) -> i32 {
		identity_hash_stand_in(self.get_node.index())
	}
}
