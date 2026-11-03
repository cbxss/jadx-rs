// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InvokeNode.java

//! Java `public class InvokeNode extends BaseInvokeNode`.
//!
//! PORTING.md resolved questions 2 and 5: `InvokeNode` is the `InsnNodeKind::InvokeNode(InvokeNode)`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the fields
//! `InvokeNode` declares; the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in
//! `InsnNode`.
//!
//! `InvokeNode` itself has subclasses (`InvokeCustomNode`, `InvokeCustomRawNode`,
//! `InvokePolymorphicNode`), which are their own `InsnNodeKind` variants. Each subclass struct
//! embeds this struct as `pub(crate) invoke: InvokeNode` (Java's inherited `type` / `mth` fields),
//! and its constructors build the kind with [`InvokeNode::new_data`] and run Java's `super(..)`
//! through [`InvokeNode::new_kind_method_info_insn_data_boolean_boolean`] /
//! [`InvokeNode::new_kind_int`].
//!
//! Methods of `BaseInvokeNode` that the subclasses override (`getInstanceArg`, `isStaticCall`,
//! `getFirstArgOffset`) match on the kind here and delegate to the subclass functions; none of
//! those overrides call `super`, so there is no separate non-dispatching body. The `InsnNode`
//! overrides (`copy`, `isSame`, `toString`) are this class's bodies only: the base `InsnNode`
//! file dispatches on the kind, and subclasses' `super.isSame(..)` calls `InvokeNode::is_same`.

use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_custom_node::InvokeCustomNode;
use crate::core::dex::instructions::invoke_custom_raw_node::InvokeCustomRawNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId, MethodInfoId};
use crate::java::{JStr, JStrBuilder};

/// Fields declared by Java `InvokeNode` (also embedded in the subclass kinds as `invoke`).
#[derive(Clone)]
pub struct InvokeNode {
	/// Java `private final InvokeType type;`
	pub(crate) type_: InvokeType,
	/// Java `private final MethodInfo mth;`
	pub(crate) mth: MethodInfoId,
}

impl InvokeNode {
	/// The `InvokeNode` fields of an insn whose kind is `InvokeNode` or one of its subclasses
	/// (Java `(InvokeNode) insn`).
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a InvokeNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InvokeNode(d) => d,
			InsnNodeKind::InvokeCustomNode(d) => &d.invoke,
			InsnNodeKind::InvokeCustomRawNode(d) => &d.invoke,
			InsnNodeKind::InvokePolymorphicNode(d) => &d.invoke,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a InvokeNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::InvokeNode(d) => d,
			InsnNodeKind::InvokeCustomNode(d) => &d.invoke,
			InsnNodeKind::InvokeCustomRawNode(d) => &d.invoke,
			InsnNodeKind::InvokePolymorphicNode(d) => &d.invoke,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeNode"),
		}
	}

	/// Java `x instanceof InvokeNode` (includes the subclasses).
	fn is_invoke_node_kind(kind: &InsnNodeKind) -> bool {
		matches!(
			kind,
			InsnNodeKind::InvokeNode(..)
				| InsnNodeKind::InvokeCustomNode(..)
				| InsnNodeKind::InvokeCustomRawNode(..)
				| InsnNodeKind::InvokePolymorphicNode(..)
		)
	}

	/// The field initializers `this.mth = mth; this.type = type;` as a value, for this class's
	/// constructors and for the subclass kinds.
	pub(crate) fn new_data(mth: MethodInfoId, type_: InvokeType) -> InvokeNode {
		InvokeNode { type_, mth }
	}

	/// Java `public InvokeNode(MethodInfo mthInfo, InsnData insn, InvokeType invokeType, boolean isRange)`:
	/// `this(mthInfo, insn, invokeType, invokeType != InvokeType.STATIC, isRange)`.
	pub fn new_method_info_insn_data_invoke_type_boolean(
		cx: &mut Ctx<'_>,
		mth_info: MethodInfoId,
		insn: &dyn InsnData,
		invoke_type: InvokeType,
		is_range: bool,
	) -> InsnId {
		Self::new_method_info_insn_data_invoke_type_boolean_boolean(
			cx,
			mth_info,
			insn,
			invoke_type,
			invoke_type != InvokeType::STATIC,
			is_range,
		)
	}

	/// Java `public InvokeNode(MethodInfo mth, InsnData insn, InvokeType type, boolean instanceCall, boolean isRange)`.
	pub fn new_method_info_insn_data_invoke_type_boolean_boolean(
		cx: &mut Ctx<'_>,
		mth: MethodInfoId,
		insn: &dyn InsnData,
		type_: InvokeType,
		instance_call: bool,
		is_range: bool,
	) -> InsnId {
		let kind = InsnNodeKind::InvokeNode(Self::new_data(mth, type_));
		Self::new_kind_method_info_insn_data_boolean_boolean(cx, kind, mth, insn, instance_call, is_range)
	}

	/// Body of Java `InvokeNode(MethodInfo mth, InsnData insn, InvokeType type, boolean instanceCall,
	/// boolean isRange)` for a given kind (this class or a subclass, whose `super(..)` it is).
	/// `kind` already carries `mth` / `type` (see [`InvokeNode::new_data`]).
	pub(crate) fn new_kind_method_info_insn_data_boolean_boolean(
		cx: &mut Ctx<'_>,
		kind: InsnNodeKind,
		mth: MethodInfoId,
		insn: &dyn InsnData,
		instance_call: bool,
		is_range: bool,
	) -> InsnId {
		// super(InsnType.INVOKE, mth.getArgsCount() + (instanceCall ? 1 : 0));
		let args_count = MethodInfo::get_args_count(&*cx.root, mth).wrapping_add(if instance_call { 1 } else { 0 });
		let node = BaseInvokeNode::new_kind(kind, InsnType::INVOKE, args_count);
		let this = cx.body_mut().insns.alloc(node);
		// this.mth = mth; this.type = type; — set in `kind`.

		let mut k = if is_range { insn.get_reg(0) } else { 0 };
		if instance_call {
			let r = if is_range { k } else { insn.get_reg(k) };
			let decl_class = MethodInfo::get_decl_class(&*cx.root, mth);
			let decl_type = ClassInfo::get_type(&*cx.root, decl_class).clone();
			InsnNode::add_reg_int_arg_type(cx, this, r, decl_type);
			k = k.wrapping_add(1);
		}
		// Java for-each over `mth.getArgumentsTypes()` (immutable list on an interned MethodInfo).
		let arg_types: Vec<ArgType> = MethodInfo::get_arguments_types(&*cx.root, mth).to_vec();
		for arg in arg_types {
			let reg = if is_range { k } else { insn.get_reg(k) };
			let reg_count = arg.get_reg_count();
			InsnNode::add_reg_int_arg_type(cx, this, reg, arg);
			k = k.wrapping_add(reg_count);
		}
		let res_reg = insn.get_result_reg();
		if res_reg != -1 {
			let return_type = MethodInfo::get_return_type(&*cx.root, mth);
			let res = insn_arg::reg_int_arg_type(cx, res_reg, Some(return_type));
			InsnNode::set_result(cx, this, Some(res));
		}
		this
	}

	/// Java `public InvokeNode(MethodInfo mth, InvokeType invokeType, int argsCount)`.
	pub fn new_method_info_invoke_type_int(cx: &mut Ctx<'_>, mth: MethodInfoId, invoke_type: InvokeType, args_count: i32) -> InsnId {
		let node = Self::new_kind_int(InsnNodeKind::InvokeNode(Self::new_data(mth, invoke_type)), args_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Body of Java `InvokeNode(MethodInfo mth, InvokeType invokeType, int argsCount)` for a given
	/// kind: `super(InsnType.INVOKE, argsCount)`; `mth` / `type` are carried by `kind`.
	pub(crate) fn new_kind_int(kind: InsnNodeKind, args_count: i32) -> InsnNode {
		BaseInvokeNode::new_kind(kind, InsnType::INVOKE, args_count)
	}

	/// Java `public InvokeType getInvokeType()`.
	pub fn get_invoke_type(cx: &Ctx<'_>, this: InsnId) -> InvokeType {
		Self::data(cx, this).type_
	}

	/// Java `@Override public MethodInfo getCallMth()`.
	pub fn get_call_mth(cx: &Ctx<'_>, this: InsnId) -> MethodInfoId {
		Self::data(cx, this).mth
	}

	/// Java `@Override @Nullable public InsnArg getInstanceArg()`.
	/// Overridden by `InvokeCustomNode` and `InvokeCustomRawNode`.
	pub fn get_instance_arg(cx: &Ctx<'_>, this: InsnId) -> Option<ArgId> {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InvokeCustomNode(..) => return InvokeCustomNode::get_instance_arg(cx, this),
			InsnNodeKind::InvokeCustomRawNode(..) => return InvokeCustomRawNode::get_instance_arg(cx, this),
			_ => {}
		}
		if Self::data(cx, this).type_ != InvokeType::STATIC && InsnNode::get_args_count(cx, this) > 0 {
			return Some(InsnNode::get_arg(cx, this, 0));
		}
		None
	}

	/// Java `@Override public boolean isStaticCall()`.
	/// Overridden by `InvokeCustomNode` and `InvokeCustomRawNode`.
	pub fn is_static_call(cx: &Ctx<'_>, this: InsnId) -> bool {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InvokeCustomNode(..) => return InvokeCustomNode::is_static_call(cx, this),
			InsnNodeKind::InvokeCustomRawNode(..) => return InvokeCustomRawNode::is_static_call(cx, this),
			_ => {}
		}
		Self::data(cx, this).type_ == InvokeType::STATIC
	}

	/// Java `public boolean isPolymorphicCall()`.
	pub fn is_polymorphic_call(cx: &Ctx<'_>, this: InsnId) -> bool {
		let data = Self::data(cx, this);
		let type_ = data.type_;
		let mth = data.mth;
		if type_ == InvokeType::POLYMORPHIC {
			return true;
		}
		// java bytecode uses virtual call with modified method info
		if type_ == InvokeType::VIRTUAL
			&& ClassInfo::get_full_name(&*cx.root, MethodInfo::get_decl_class(&*cx.root, mth))
				== JStr::from("java.lang.invoke.MethodHandle")
			&& (MethodInfo::get_name(&*cx.root, mth) == JStr::from("invoke")
				|| MethodInfo::get_name(&*cx.root, mth) == JStr::from("invokeExact"))
		{
			return true;
		}
		false
	}

	/// Java `public int getFirstArgOffset()`.
	/// Overridden by `InvokeCustomNode` and `InvokeCustomRawNode`.
	pub fn get_first_arg_offset(cx: &Ctx<'_>, this: InsnId) -> i32 {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InvokeCustomNode(..) => return InvokeCustomNode::get_first_arg_offset(cx, this),
			InsnNodeKind::InvokeCustomRawNode(..) => return InvokeCustomRawNode::get_first_arg_offset(cx, this),
			_ => {}
		}
		if Self::data(cx, this).type_ == InvokeType::STATIC {
			0
		} else {
			1
		}
	}

	/// Java `@Override public InsnNode copy()`:
	/// `copyCommonParams(new InvokeNode(mth, type, getArgsCount()))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let data = Self::data(cx, this);
		let mth = data.mth;
		let type_ = data.type_;
		let args_count = InsnNode::get_args_count(cx, this);
		let copy = Self::new_method_info_invoke_type_int(cx, mth, type_, args_count);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		// Java `super.isSame(obj)`: base `InsnNode.isSame` body.
		if !Self::is_invoke_node_kind(&cx.body().insns[obj].kind) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		let this_data = Self::data(cx, this);
		let other = Self::data(cx, obj);
		this_data.type_ == other.type_ && MethodInfo::java_equals(&*cx.root, this_data.mth, Some(other.mth))
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		// Java `super.isSame(obj)`: base `InsnNode.isSame` body.
		if !Self::is_invoke_node_kind(&cx.body_of(other_mth).insns[obj].kind)
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let this_data = Self::data_of(cx, this_mth, this);
		let other = Self::data_of(cx, other_mth, obj);
		this_data.type_ == other.type_ && MethodInfo::java_equals(&*cx.root, this_data.mth, Some(other.mth))
	}

	/// Java `@Override public String toString()`:
	/// `baseString() + " " + type + " call: " + mth + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let data = Self::data(cx, this);
		let type_ = data.type_;
		let mth = data.mth;
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append_str(" ");
		sb.append(&type_.to_jstring());
		sb.append_str(" call: ");
		sb.append(&MethodInfo::to_jstring(&*cx.root, mth));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.build()
	}
}
