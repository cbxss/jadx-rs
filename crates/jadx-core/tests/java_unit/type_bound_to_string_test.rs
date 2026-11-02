//! Not a port of a Java test: checks that every `ITypeBound` implementor's `toString()` renders
//! exactly the Java text (`TypeBoundConst`, `TypeBoundCheckCastAssign`, `TypeBoundFieldGetAssign`,
//! `TypeBoundInvokeAssign`, `TypeBoundInvokeUse`), through the `ITypeBound::java_to_string_cx`
//! path used by `TypeUpdate` debug logging and `TypeInfo.toString()`.
//! The dynamic bounds' `getType()` resolves `java.util.List<E>` generics through the jadx class
//! set, so `currentType` is the substituted `java.lang.String`.

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::info::{class_info, field_info, method_info};
use jadx_core::core::dex::instructions::args::arg_type::{self, ArgType, INT, OBJECT, STRING};
use jadx_core::core::dex::instructions::args::insn_arg;
use jadx_core::core::dex::instructions::args::ssa_var::SSAVar;
use jadx_core::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use jadx_core::core::dex::instructions::insn_type::InsnType;
use jadx_core::core::dex::instructions::invoke_node::InvokeNode;
use jadx_core::core::dex::instructions::invoke_type::InvokeType;
use jadx_core::core::dex::nodes::insn_node::InsnNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use jadx_core::core::dex::visitors::typeinference::i_type_bound::{ITypeBound, TypeBoundKey};
use jadx_core::core::dex::visitors::typeinference::type_bound_check_cast_assign::TypeBoundCheckCastAssign;
use jadx_core::core::dex::visitors::typeinference::type_bound_const::TypeBoundConst;
use jadx_core::core::dex::visitors::typeinference::type_bound_field_get_assign::TypeBoundFieldGetAssign;
use jadx_core::core::dex::visitors::typeinference::type_bound_invoke_assign::TypeBoundInvokeAssign;
use jadx_core::core::dex::visitors::typeinference::type_bound_invoke_use::TypeBoundInvokeUse;
use jadx_core::core::dex::visitors::typeinference::type_info::TypeInfo;
use jadx_core::ir::arena::Arena;
use jadx_core::ir::context::{Ctx, MethodBody, Unit};
use jadx_core::ir::{ArgId, ClassId, Epoch, MethodId, Shared, UnitId};
use jadx_core::java::util::LinkedHashMap;
use jadx_core::java::JStr;

/// A root with the jadx class set loaded and a standalone body of a dummy method.
#[allow(deprecated)]
fn with_cx(f: impl FnOnce(&mut Ctx<'_>)) {
	let mut root = RootNode::new_jadx_args(JadxArgs::new());
	root.init_class_path();
	let mth = MethodId(0);
	let mut bodies = LinkedHashMap::default();
	bodies.insert(mth, Some(Box::new(MethodBody::new(Epoch(0)))));
	let mut unit = Unit {
		id: UnitId(0),
		top: ClassId(0),
		bodies,
		code_vars: Arena::new(),
		retired: Default::default(),
	};
	let mut cx = Ctx::new(&mut root, &mut unit, Some(mth));
	f(&mut cx);
}

fn list_type() -> ArgType {
	arg_type::object(&JStr::from("java.util.List"))
}

/// `java.util.List<java.lang.String>`
fn list_of_string() -> ArgType {
	arg_type::generic_arg_type_arg_type_varargs(&list_type(), &[STRING.clone()])
}

/// `E` (the type variable of `java.util.List`)
fn type_var_e() -> ArgType {
	arg_type::generic_type_string(&JStr::from("E"))
}

/// A register `r<reg>v0` with an SSA variable of type `type_`.
fn ssa_reg(cx: &mut Ctx<'_>, reg: i32, type_: ArgType) -> ArgId {
	let arg = insn_arg::reg_int_arg_type(cx, reg, Some(type_.clone()));
	let ssa_var = SSAVar::new(cx, reg, 0, arg);
	SSAVar::set_type(cx, ssa_var, type_);
	arg
}

fn shared(b: impl ITypeBound + 'static) -> Shared<dyn ITypeBound> {
	Shared::new(b).upcast(|a| a as _)
}

#[test]
fn type_bound_const_to_string() {
	with_cx(|cx| {
		let bound = TypeBoundConst::new_bound_enum_arg_type(BoundEnum::USE, INT.clone());
		assert_eq!(bound.java_to_string_cx(cx).to_string(), "{USE: int}");
	});
}

#[test]
fn type_bound_check_cast_assign_to_string() {
	with_cx(|cx| {
		// check-cast (java.lang.String) r1v0 ; r1v0: java.lang.Object
		let insn = IndexInsnNode::new(cx, InsnType::CHECK_CAST, InsnIndex::Type(STRING.clone()), 1);
		let arg = ssa_reg(cx, 1, OBJECT.clone());
		InsnNode::add_arg(cx, insn, arg);
		let bound = TypeBoundCheckCastAssign::new(insn);
		assert_eq!(bound.java_to_string_cx(cx).to_string(), "CHECK_CAST_ASSIGN{(java.lang.String) java.lang.Object}");
	});
}

#[test]
fn type_bound_field_get_assign_to_string() {
	with_cx(|cx| {
		// r0v0 = r1v0.value ; field `com.example.Holder.value : E`, r1v0: List<String>
		let decl_cls = class_info::from_type(cx.root, &arg_type::object(&JStr::from("com.example.Holder")));
		let fld = field_info::from(cx.root, decl_cls, JStr::from("value"), type_var_e());
		let insn = IndexInsnNode::new(cx, InsnType::IGET, InsnIndex::Field(fld), 1);
		let instance = ssa_reg(cx, 1, list_of_string());
		InsnNode::add_arg(cx, insn, instance);
		let result = ssa_reg(cx, 0, OBJECT.clone());
		InsnNode::set_result(cx, insn, Some(result));

		let bound = TypeBoundFieldGetAssign::new(cx, insn, type_var_e());
		assert_eq!(
			bound.java_to_string_cx(cx).to_string(),
			"FieldGetAssign{com.example.Holder.value E, type=java.lang.String, \
			 instanceArg=(r1v0 java.util.List<java.lang.String>)}"
		);
	});
}

#[test]
fn type_bound_invoke_assign_to_string() {
	with_cx(|cx| {
		// r0v0 = r1v0.get(r2v0) ; java.util.List.get(I)Ljava/lang/Object; returns E
		let list_cls = class_info::from_type(cx.root, &list_type());
		let mth = method_info::from_details(cx.root, list_cls, JStr::from("get"), vec![INT.clone()].into(), OBJECT.clone());
		let insn = InvokeNode::new_method_info_invoke_type_int(cx, mth, InvokeType::INTERFACE, 2);
		let instance = ssa_reg(cx, 1, list_of_string());
		InsnNode::add_arg(cx, insn, instance);
		let idx = ssa_reg(cx, 2, INT.clone());
		InsnNode::add_arg(cx, insn, idx);
		let result = ssa_reg(cx, 0, OBJECT.clone());
		InsnNode::set_result(cx, insn, Some(result));

		let bound = TypeBoundInvokeAssign::new(insn, type_var_e());
		assert_eq!(
			bound.java_to_string_cx(cx).to_string(),
			"InvokeAssign{get(I)Ljava/lang/Object;, returnType=E, currentType=java.lang.String, \
			 instanceArg=(r1v0 java.util.List<java.lang.String>)}"
		);
	});
}

#[test]
fn type_bound_invoke_use_to_string() {
	with_cx(|cx| {
		// r1v0.add(r2v0) ; java.util.List.add(Ljava/lang/Object;)Z takes E
		let list_cls = class_info::from_type(cx.root, &list_type());
		let mth =
			method_info::from_details(cx.root, list_cls, JStr::from("add"), vec![OBJECT.clone()].into(), arg_type::BOOLEAN.clone());
		let insn = InvokeNode::new_method_info_invoke_type_int(cx, mth, InvokeType::INTERFACE, 2);
		let instance = ssa_reg(cx, 1, list_of_string());
		InsnNode::add_arg(cx, insn, instance);
		let value = ssa_reg(cx, 2, OBJECT.clone());
		InsnNode::add_arg(cx, insn, value);

		let bound = TypeBoundInvokeUse::new(insn, value, type_var_e());
		// Java's TypeBoundInvokeUse.toString() also starts with "InvokeAssign{".
		assert_eq!(
			bound.java_to_string_cx(cx).to_string(),
			"InvokeAssign{add(Ljava/lang/Object;)Z, argType=E, currentType=java.lang.String, \
			 instanceArg=(r1v0 java.util.List<java.lang.String>)}"
		);

		// Same text through the `TypeInfo.bounds` element and `TypeInfo.toString()`.
		let key = TypeBoundKey::new(shared(bound));
		let mut type_info = TypeInfo::new();
		type_info.get_bounds_mut().insert(key.clone());
		type_info.get_bounds_mut().insert(TypeBoundKey::new(shared(TypeBoundConst::new_bound_enum_arg_type(
			BoundEnum::ASSIGN,
			STRING.clone(),
		))));
		assert_eq!(
			key.to_jstring(cx).to_string(),
			"InvokeAssign{add(Ljava/lang/Object;)Z, argType=E, currentType=java.lang.String, \
			 instanceArg=(r1v0 java.util.List<java.lang.String>)}"
		);
		assert_eq!(
			type_info.to_jstring(cx).to_string(),
			"TypeInfo{type=??, bounds=[InvokeAssign{add(Ljava/lang/Object;)Z, argType=E, \
			 currentType=java.lang.String, instanceArg=(r1v0 java.util.List<java.lang.String>)}, \
			 {ASSIGN: java.lang.String}]}"
		);
	});
}
