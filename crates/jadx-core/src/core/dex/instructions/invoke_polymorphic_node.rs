// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InvokePolymorphicNode.java

//! Java `public class InvokePolymorphicNode extends InvokeNode`.
//!
//! PORTING.md resolved questions 2 and 5: `InvokePolymorphicNode` is the
//! `InsnNodeKind::InvokePolymorphicNode(InvokePolymorphicNode)` kind of the body-scope `InsnNode`
//! arena object (`InsnId`). Java `extends InvokeNode`, so the kind carries the inherited
//! `InvokeNode` data (`invoke`, holding `type` and `mth`) next to its own fields (`proto`,
//! `baseCallRef`); the same embedding as `GotoNode` inside `IfNode`. The inherited `InsnNode` /
//! `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! Overrides: `copy`, `isSame`, `toString`. `isSame` calls `super.isSame` as
//! `InvokeNode::is_same` (no re-dispatch to this file). `getCallMth`, `getInstanceArg`,
//! `isStaticCall`, `getFirstArgOffset` are inherited from `InvokeNode` and reached through
//! `BaseInvokeNode`'s kind match.

use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{InsnId, MethodId, MethodInfoId};
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::InvokePolymorphicNode` arena object.
pub struct InvokePolymorphicNode {
	/// Inherited `InvokeNode` state (`type`, `mth`), embedded as the base data of the kind.
	pub(crate) invoke: InvokeNode,
	/// Java `private final IMethodProto proto;`
	proto: Box<dyn IMethodProto>,
	/// Java `private final MethodInfo baseCallRef;`
	base_call_ref: MethodInfoId,
}

impl InvokePolymorphicNode {
	/// Subclass data of the `InvokePolymorphicNode` kind at `this`; any other kind is a
	/// ClassCastException.
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a InvokePolymorphicNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InvokePolymorphicNode(p) => p,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokePolymorphicNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a InvokePolymorphicNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::InvokePolymorphicNode(p) => p,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokePolymorphicNode"),
		}
	}

	/// Java `public InvokePolymorphicNode(MethodInfo callMth, InsnData insn, IMethodProto proto,
	/// MethodInfo baseRef, boolean isRange)`:
	/// `super(callMth, insn, InvokeType.POLYMORPHIC, true, isRange)`, then the two fields.
	pub fn new_method_info_insn_data_i_method_proto_method_info_boolean(
		cx: &mut Ctx<'_>,
		call_mth: MethodInfoId,
		insn: &dyn InsnData,
		proto: Box<dyn IMethodProto>,
		base_ref: MethodInfoId,
		is_range: bool,
	) -> InsnId {
		let kind = InsnNodeKind::InvokePolymorphicNode(Box::new(InvokePolymorphicNode {
			invoke: InvokeNode::new_data(call_mth, InvokeType::POLYMORPHIC),
			proto,
			base_call_ref: base_ref,
		}));
		InvokeNode::new_kind_method_info_insn_data_boolean_boolean(cx, kind, call_mth, insn, true, is_range)
	}

	/// Java `public InvokePolymorphicNode(MethodInfo callMth, int argsCount, IMethodProto proto,
	/// MethodInfo baseRef)`: `super(callMth, InvokeType.POLYMORPHIC, argsCount)`, then the two fields.
	pub fn new_method_info_int_i_method_proto_method_info(
		cx: &mut Ctx<'_>,
		call_mth: MethodInfoId,
		args_count: i32,
		proto: Box<dyn IMethodProto>,
		base_ref: MethodInfoId,
	) -> InsnId {
		let kind = InsnNodeKind::InvokePolymorphicNode(Box::new(InvokePolymorphicNode {
			invoke: InvokeNode::new_data(call_mth, InvokeType::POLYMORPHIC),
			proto,
			base_call_ref: base_ref,
		}));
		let node = InvokeNode::new_kind_int(kind, args_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public IMethodProto getProto()`.
	pub fn get_proto<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a dyn IMethodProto {
		&*Self::data(cx, this).proto
	}

	/// Java `public MethodInfo getBaseCallRef()`.
	pub fn get_base_call_ref(cx: &Ctx<'_>, this: InsnId) -> MethodInfoId {
		Self::data(cx, this).base_call_ref
	}

	/// Java `@Override public InsnNode copy()`:
	/// `InvokePolymorphicNode copy = new InvokePolymorphicNode(getCallMth(), getArgsCount(), proto,
	/// baseCallRef); copyCommonParams(copy); return copy;`
	/// The proto is shared by reference in Java; `clone_box` is the Rust equivalent (protos are
	/// immutable once built).
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let call_mth = InvokeNode::get_call_mth(cx, this);
		let args_count = InsnNode::get_args_count(cx, this);
		let proto = Self::data(cx, this).proto.clone_box();
		let base_ref = Self::data(cx, this).base_call_ref;
		let copy = Self::new_method_info_int_i_method_proto_method_info(cx, call_mth, args_count, proto, base_ref);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		// Java `!(obj instanceof InvokePolymorphicNode) || !super.isSame(obj)`; `super.isSame` is
		// `InvokeNode.isSame`, called as its body (no re-dispatch).
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::InvokePolymorphicNode(_))
			|| !InvokeNode::is_same(cx, this, obj)
		{
			return false;
		}
		let other = Self::data(cx, obj);
		// Java `proto.equals(other.proto)`
		Self::data(cx, this).proto.java_equals(Some(&*other.proto))
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::InvokePolymorphicNode(_))
			|| !InvokeNode::is_same_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let other = Self::data_of(cx, other_mth, obj);
		// Java `proto.equals(other.proto)`
		Self::data_of(cx, this_mth, this).proto.java_equals(Some(&*other.proto))
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&insn_utils::format_offset(InsnNode::get_offset(cx, this)));
		sb.append_str(": INVOKE_POLYMORPHIC ");
		if let Some(result) = InsnNode::get_result(cx, this) {
			sb.append(&InsnArg::to_jstring(cx, result));
			sb.append_str(" = ");
		}
		if !InsnNode::append_args(cx, this, &mut sb) {
			sb.append_char(b'\n' as u16);
		}
		InsnNode::append_attributes(cx, this, &mut sb);
		sb.append_str(" base: ");
		sb.append(&MethodInfo::to_jstring(&*cx.root, Self::get_base_call_ref(cx, this)));
		sb.append_char(b'\n' as u16);
		sb.append_str(" proto: ");
		sb.append(&Self::data(cx, this).proto.to_jstring());
		sb.append_char(b'\n' as u16);
		sb.build()
	}
}

/// No owned insn/arg IDs: `invoke` holds only `InvokeType` and a `MethodInfoId` (root scoped);
/// the proto is shared by reference in Java, `clone_box` is the Rust equivalent (protos are
/// immutable once built).
impl crate::ir::insn_tree::DetachedCopy for InvokePolymorphicNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		InvokePolymorphicNode {
			invoke: self.invoke.clone(),
			proto: self.proto.clone_box(),
			base_call_ref: self.base_call_ref,
		}
	}
}
