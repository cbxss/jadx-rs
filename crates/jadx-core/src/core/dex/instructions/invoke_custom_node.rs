// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InvokeCustomNode.java

//! Java `public class InvokeCustomNode extends InvokeNode`.
//!
//! PORTING.md resolved questions 2 and 5: `InvokeCustomNode` is the
//! `InsnNodeKind::InvokeCustomNode(InvokeCustomNode)` kind of the body-scope `InsnNode` arena
//! object (`InsnId`). Java `extends InvokeNode`, so the kind carries the inherited `InvokeNode`
//! data (`invoke`, holding `type` and `mth`) next to its own fields. The inherited `InsnNode` /
//! `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! Overrides: `copy`, `isSame`, `getInstanceArg`, `isStaticCall`, `getFirstArgOffset`, `toString`;
//! the base files (`InsnNode`, `BaseInvokeNode`, `InvokeNode`) match on the kind and delegate here.
//! `isSame` calls `super.isSame` as `InvokeNode::is_same` (no re-dispatch to this file).

use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId, MethodInfoId};
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::InvokeCustomNode` arena object.
#[derive(Clone)]
pub struct InvokeCustomNode {
	/// Inherited `InvokeNode` state (`type`, `mth`), embedded as the base data of the kind.
	pub(crate) invoke: InvokeNode,
	/// Java `private MethodInfo implMthInfo;` (null until set)
	impl_mth_info: Option<MethodInfoId>,
	/// Java `private MethodHandleType handleType;` (null until set)
	handle_type: Option<MethodHandleType>,
	/// Java `private InsnNode callInsn;` (null until set)
	call_insn: Option<InsnId>,
	/// Java `private boolean inlineInsn;`
	inline_insn: bool,
	/// Java `private boolean useRef;`
	use_ref: bool,
}

impl InvokeCustomNode {
	/// Subclass data of the `InvokeCustomNode` kind at `this`; any other kind is a
	/// ClassCastException.
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a InvokeCustomNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InvokeCustomNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeCustomNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a InvokeCustomNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::InvokeCustomNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeCustomNode"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut InvokeCustomNode {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::InvokeCustomNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeCustomNode"),
		}
	}

	/// Fresh kind value with Java's field defaults (null / false).
	fn new_data(mth: MethodInfoId, invoke_type: InvokeType) -> InsnNodeKind {
		InsnNodeKind::InvokeCustomNode(Box::new(InvokeCustomNode {
			invoke: InvokeNode::new_data(mth, invoke_type),
			impl_mth_info: None,
			handle_type: None,
			call_insn: None,
			inline_insn: false,
			use_ref: false,
		}))
	}

	/// Java `public InvokeCustomNode(MethodInfo lambdaInfo, InsnData insn, boolean instanceCall, boolean isRange)`:
	/// `super(lambdaInfo, insn, InvokeType.CUSTOM, instanceCall, isRange)`.
	pub fn new_method_info_insn_data_boolean_boolean(
		cx: &mut Ctx<'_>,
		lambda_info: MethodInfoId,
		insn: &dyn InsnData,
		instance_call: bool,
		is_range: bool,
	) -> InsnId {
		let kind = Self::new_data(lambda_info, InvokeType::CUSTOM);
		InvokeNode::new_kind_method_info_insn_data_boolean_boolean(cx, kind, lambda_info, insn, instance_call, is_range)
	}

	/// Java `private InvokeCustomNode(MethodInfo mth, InvokeType invokeType, int argsCount)`:
	/// `super(mth, invokeType, argsCount)`.
	fn new_method_info_invoke_type_int(cx: &mut Ctx<'_>, mth: MethodInfoId, invoke_type: InvokeType, args_count: i32) -> InsnId {
		let node = InvokeNode::new_kind_int(Self::new_data(mth, invoke_type), args_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `@Override public InsnNode copy()`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let call_mth = InvokeNode::get_call_mth(cx, this);
		let invoke_type = InvokeNode::get_invoke_type(cx, this);
		let args_count = InsnNode::get_args_count(cx, this);
		let copy = Self::new_method_info_invoke_type_int(cx, call_mth, invoke_type, args_count);
		InsnNode::copy_common_params(cx, this, copy);
		let d = Self::data(cx, this);
		let impl_mth_info = d.impl_mth_info;
		let handle_type = d.handle_type;
		let call_insn = d.call_insn;
		let inline_insn = d.inline_insn;
		let use_ref = d.use_ref;
		Self::set_impl_mth_info(cx, copy, impl_mth_info);
		Self::set_handle_type(cx, copy, handle_type);
		Self::set_call_insn(cx, copy, call_insn);
		Self::set_inline_insn(cx, copy, inline_insn);
		Self::set_use_ref(cx, copy, use_ref);
		copy
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		// Java `!(obj instanceof InvokeCustomNode) || !super.isSame(obj)`; `super.isSame` is
		// `InvokeNode.isSame`, called as its body (no re-dispatch).
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::InvokeCustomNode(_))
			|| !InvokeNode::is_same(cx, this, obj)
		{
			return false;
		}
		let this_d = Self::data(cx, this);
		let other = Self::data(cx, obj);
		// Java `handleType == other.handleType` (enum identity, null-safe)
		if this_d.handle_type != other.handle_type {
			return false;
		}
		// Java `implMthInfo.equals(other.implMthInfo)`: NPE if this one is null.
		let impl_mth_info = this_d.impl_mth_info.expect("NPE: InvokeCustomNode.implMthInfo is null");
		if !MethodInfo::java_equals(&*cx.root, impl_mth_info, other.impl_mth_info) {
			return false;
		}
		// Java `callInsn.isSame(other.callInsn)`: NPE if this one is null.
		let call_insn = this_d.call_insn.expect("NPE: InvokeCustomNode.callInsn is null");
		let same_call = match other.call_insn {
			Some(other_call) => InsnNode::is_same(cx, call_insn, other_call),
			// JAVA: `isSame(null)`: overrides start with `this == obj` / `instanceof` (false for
			// null); the base `InsnNode.isSame` reads `other.insnType` and throws NPE.
			None => match &cx.body().insns[call_insn].kind {
				InsnNodeKind::InsnNode
				| InsnNodeKind::GotoNode(_)
				| InsnNodeKind::PhiInsn(_)
				| InsnNodeKind::SwitchData(_)
				| InsnNodeKind::JsrNode(_) => panic!("NPE: InsnNode.isSame(null)"),
				_ => false,
			},
		};
		same_call && this_d.inline_insn == other.inline_insn && this_d.use_ref == other.use_ref
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::InvokeCustomNode(_))
			|| !InvokeNode::is_same_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let this_d = Self::data_of(cx, this_mth, this);
		let other = Self::data_of(cx, other_mth, obj);
		// Java `handleType == other.handleType` (enum identity, null-safe)
		if this_d.handle_type != other.handle_type {
			return false;
		}
		// Java `implMthInfo.equals(other.implMthInfo)`: NPE if this one is null.
		let impl_mth_info = this_d.impl_mth_info.expect("NPE: InvokeCustomNode.implMthInfo is null");
		if !MethodInfo::java_equals(&*cx.root, impl_mth_info, other.impl_mth_info) {
			return false;
		}
		// Java `callInsn.isSame(other.callInsn)`: NPE if this one is null.
		let call_insn = this_d.call_insn.expect("NPE: InvokeCustomNode.callInsn is null");
		let same_call = match other.call_insn {
			Some(other_call) => InsnNode::is_same_cross_body(cx, this_mth, call_insn, other_mth, other_call),
			// JAVA: `isSame(null)`: overrides start with `this == obj` / `instanceof` (false for
			// null); the base `InsnNode.isSame` reads `other.insnType` and throws NPE.
			None => match &cx.body_of(this_mth).insns[call_insn].kind {
				InsnNodeKind::InsnNode
				| InsnNodeKind::GotoNode(_)
				| InsnNodeKind::PhiInsn(_)
				| InsnNodeKind::SwitchData(_)
				| InsnNodeKind::JsrNode(_) => panic!("NPE: InsnNode.isSame(null)"),
				_ => false,
			},
		};
		same_call && this_d.inline_insn == other.inline_insn && this_d.use_ref == other.use_ref
	}

	/// Java `public MethodInfo getImplMthInfo()`.
	pub fn get_impl_mth_info(cx: &Ctx<'_>, this: InsnId) -> Option<MethodInfoId> {
		Self::data(cx, this).impl_mth_info
	}

	/// Java `public void setImplMthInfo(MethodInfo implMthInfo)`.
	pub fn set_impl_mth_info(cx: &mut Ctx<'_>, this: InsnId, impl_mth_info: Option<MethodInfoId>) {
		Self::data_mut(cx, this).impl_mth_info = impl_mth_info;
	}

	/// Java `public MethodHandleType getHandleType()`.
	pub fn get_handle_type(cx: &Ctx<'_>, this: InsnId) -> Option<MethodHandleType> {
		Self::data(cx, this).handle_type
	}

	/// Java `public void setHandleType(MethodHandleType handleType)`.
	pub fn set_handle_type(cx: &mut Ctx<'_>, this: InsnId, handle_type: Option<MethodHandleType>) {
		Self::data_mut(cx, this).handle_type = handle_type;
	}

	/// Java `public InsnNode getCallInsn()`.
	pub fn get_call_insn(cx: &Ctx<'_>, this: InsnId) -> Option<InsnId> {
		Self::data(cx, this).call_insn
	}

	/// Java `public void setCallInsn(InsnNode callInsn)`.
	pub fn set_call_insn(cx: &mut Ctx<'_>, this: InsnId, call_insn: Option<InsnId>) {
		Self::data_mut(cx, this).call_insn = call_insn;
	}

	/// Java `public boolean isInlineInsn()`.
	pub fn is_inline_insn(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).inline_insn
	}

	/// Not Java: the call insn when codegen inlines the lambda body (`isInlineInsn()`), for a reader
	/// of an insn arena that is not the current body (an `InsnTree`, a parked body).
	pub(crate) fn inlined_call_insn(&self) -> Option<InsnId> {
		if self.inline_insn { self.call_insn } else { None }
	}

	/// Java `public void setInlineInsn(boolean inlineInsn)`.
	pub fn set_inline_insn(cx: &mut Ctx<'_>, this: InsnId, inline_insn: bool) {
		Self::data_mut(cx, this).inline_insn = inline_insn;
	}

	/// Java `public boolean isUseRef()`.
	pub fn is_use_ref(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).use_ref
	}

	/// Java `public void setUseRef(boolean useRef)`.
	pub fn set_use_ref(cx: &mut Ctx<'_>, this: InsnId, use_ref: bool) {
		Self::data_mut(cx, this).use_ref = use_ref;
	}

	/// Java `@Nullable public BaseInvokeNode getInvokeCall()`.
	pub fn get_invoke_call(cx: &Ctx<'_>, this: InsnId) -> Option<InsnId> {
		let call_insn = Self::data(cx, this).call_insn.expect("NPE: InvokeCustomNode.callInsn is null");
		if InsnNode::get_type(cx, call_insn) == InsnType::INVOKE {
			// Java `(BaseInvokeNode) callInsn`: every INVOKE-typed insn is a BaseInvokeNode kind.
			return Some(call_insn);
		}
		None
	}

	/// Java `@Override @Nullable public InsnArg getInstanceArg()`.
	pub fn get_instance_arg(_cx: &Ctx<'_>, _this: InsnId) -> Option<ArgId> {
		None
	}

	/// Java `@Override public boolean isStaticCall()`.
	pub fn is_static_call(_cx: &Ctx<'_>, _this: InsnId) -> bool {
		true
	}

	/// Java `@Override public int getFirstArgOffset()`.
	pub fn get_first_arg_offset(_cx: &Ctx<'_>, _this: InsnId) -> i32 {
		0
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&insn_utils::format_offset(InsnNode::get_offset(cx, this)));
		sb.append_str(": INVOKE_CUSTOM ");
		if let Some(result) = InsnNode::get_result(cx, this) {
			sb.append(&InsnArg::to_jstring(cx, result));
			sb.append_str(" = ");
		}
		InsnNode::append_args(cx, this, &mut sb);
		InsnNode::append_attributes(cx, this, &mut sb);
		let d = Self::data(cx, this);
		let handle_type = d.handle_type;
		let impl_mth_info = d.impl_mth_info;
		let call_insn = d.call_insn;
		sb.append_str("\n handle type: ");
		match handle_type {
			Some(t) => {
				sb.append(&t.to_jstring());
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str("\n lambda: ");
		match impl_mth_info {
			Some(m) => {
				sb.append(&MethodInfo::to_jstring(&*cx.root, m));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str("\n call insn: ");
		match call_insn {
			Some(c) => {
				sb.append(&InsnNode::to_jstring(cx, c));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

/// `callInsn` is owned by this insn (Java `copy()` shares it, but a detached tree must carry it),
/// so it is copied along through `IdMap::insn`; `implMthInfo` is a MethodInfo (not a body ID).
impl crate::ir::insn_tree::DetachedCopy for InvokeCustomNode {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		InvokeCustomNode {
			invoke: self.invoke.clone(),
			impl_mth_info: self.impl_mth_info,
			handle_type: self.handle_type,
			call_insn: self.call_insn.map(|id| m.insn(id)),
			inline_insn: self.inline_insn,
			use_ref: self.use_ref,
		}
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for InvokeCustomNode {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.call_insn.trace(m);
	}
}
