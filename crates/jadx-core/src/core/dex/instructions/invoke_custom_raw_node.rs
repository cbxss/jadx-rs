// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InvokeCustomRawNode.java

//! Java `public class InvokeCustomRawNode extends InvokeNode`.
//!
//! Information for raw invoke-custom instruction.
//! Output will be formatted as polymorphic call with equivalent semantic
//! Contains two parts:
//! - resolve: treated as additional invoke insn (uses only constant args)
//! - invoke: call of resolved method (base for this invoke)
//!
//! See `CustomRawCall` class for build details
//!
//! PORTING.md resolved questions 2 and 5: `InvokeCustomRawNode` is the
//! `InsnNodeKind::InvokeCustomRawNode(InvokeCustomRawNode)` kind of the body-scope `InsnNode`
//! arena object (`InsnId`). Java `extends InvokeNode`, so the kind carries the inherited
//! `InvokeNode` data (`invoke`, holding `type` and `mth`) next to its own fields. The inherited
//! `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! Overrides: `copy`, `isStaticCall`, `getFirstArgOffset`, `getInstanceArg`, `isSame`, `toString`;
//! the base files (`InsnNode`, `BaseInvokeNode`, `InvokeNode`) match on the kind and delegate here.
//! `isSame` calls `super.isSame` as `InvokeNode::is_same` (no re-dispatch to this file).

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::{insn_utils, utils};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId, MethodInfoId};
use crate::java::{JList, JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::InvokeCustomRawNode` arena object.
#[derive(Clone)]
pub struct InvokeCustomRawNode {
	/// Inherited `InvokeNode` state (`type`, `mth`), embedded as the base data of the kind.
	pub(crate) invoke: InvokeNode,
	/// Java `private final InvokeNode resolve;`
	resolve: InsnId,
	/// Java `private List<EncodedValue> callSiteValues;` (null until set)
	call_site_values: Option<JList<EncodedValue>>,
}

impl InvokeCustomRawNode {
	/// Subclass data of the `InvokeCustomRawNode` kind at `this`; any other kind is a
	/// ClassCastException.
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a InvokeCustomRawNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InvokeCustomRawNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeCustomRawNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a InvokeCustomRawNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::InvokeCustomRawNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeCustomRawNode"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut InvokeCustomRawNode {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::InvokeCustomRawNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeCustomRawNode"),
		}
	}

	/// Fresh kind value: inherited `mth` / `type`, `this.resolve = resolve`, `callSiteValues` null.
	fn new_data(resolve: InsnId, mth: MethodInfoId, invoke_type: InvokeType) -> InsnNodeKind {
		InsnNodeKind::InvokeCustomRawNode(Box::new(InvokeCustomRawNode {
			invoke: InvokeNode::new_data(mth, invoke_type),
			resolve,
			call_site_values: None,
		}))
	}

	/// Java `public InvokeCustomRawNode(InvokeNode resolve, MethodInfo mthInfo, InsnData insn, boolean isRange)`:
	/// `super(mthInfo, insn, InvokeType.CUSTOM_RAW, false, isRange); this.resolve = resolve;`
	pub fn new_invoke_node_method_info_insn_data_boolean(
		cx: &mut Ctx<'_>,
		resolve: InsnId,
		mth_info: MethodInfoId,
		insn: &dyn InsnData,
		is_range: bool,
	) -> InsnId {
		let kind = Self::new_data(resolve, mth_info, InvokeType::CUSTOM_RAW);
		InvokeNode::new_kind_method_info_insn_data_boolean_boolean(cx, kind, mth_info, insn, false, is_range)
	}

	/// Java `public InvokeCustomRawNode(InvokeNode resolve, MethodInfo mthInfo, InvokeType invokeType, int argsCount)`:
	/// `super(mthInfo, invokeType, argsCount); this.resolve = resolve;`
	pub fn new_invoke_node_method_info_invoke_type_int(
		cx: &mut Ctx<'_>,
		resolve: InsnId,
		mth_info: MethodInfoId,
		invoke_type: InvokeType,
		args_count: i32,
	) -> InsnId {
		let node = InvokeNode::new_kind_int(Self::new_data(resolve, mth_info, invoke_type), args_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public InvokeNode getResolveInvoke()`.
	pub fn get_resolve_invoke(cx: &Ctx<'_>, this: InsnId) -> InsnId {
		Self::data(cx, this).resolve
	}

	/// Java `public void setCallSiteValues(List<EncodedValue> callSiteValues)`.
	pub fn set_call_site_values(cx: &mut Ctx<'_>, this: InsnId, call_site_values: Option<JList<EncodedValue>>) {
		Self::data_mut(cx, this).call_site_values = call_site_values;
	}

	/// Java `public List<EncodedValue> getCallSiteValues()`.
	pub fn get_call_site_values<'a>(cx: &'a Ctx<'_>, this: InsnId) -> Option<&'a JList<EncodedValue>> {
		Self::data(cx, this).call_site_values.as_ref()
	}

	/// Java `@Override public InsnNode copy()`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let resolve = Self::data(cx, this).resolve;
		let call_mth = InvokeNode::get_call_mth(cx, this);
		let invoke_type = InvokeNode::get_invoke_type(cx, this);
		let args_count = InsnNode::get_args_count(cx, this);
		let copy = Self::new_invoke_node_method_info_invoke_type_int(cx, resolve, call_mth, invoke_type, args_count);
		InsnNode::copy_common_params(cx, this, copy);
		// Java shares the same list reference; the list is never mutated after being set, so a
		// clone is observationally equal.
		let call_site_values = Self::data(cx, this).call_site_values.clone();
		Self::set_call_site_values(cx, copy, call_site_values);
		copy
	}

	/// Java `@Override public boolean isStaticCall()`.
	pub fn is_static_call(_cx: &Ctx<'_>, _this: InsnId) -> bool {
		true
	}

	/// Java `@Override public int getFirstArgOffset()`.
	pub fn get_first_arg_offset(_cx: &Ctx<'_>, _this: InsnId) -> i32 {
		0
	}

	/// Java `@Override public @Nullable InsnArg getInstanceArg()`.
	pub fn get_instance_arg(_cx: &Ctx<'_>, _this: InsnId) -> Option<ArgId> {
		None
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if matches!(&cx.body().insns[obj].kind, InsnNodeKind::InvokeCustomRawNode(_)) {
			// Java `super.isSame(obj)` is `InvokeNode.isSame`, called as its body (no re-dispatch);
			// `resolve.isSame(other.resolve)` is a virtual call on the resolve insn.
			return InvokeNode::is_same(cx, this, obj)
				&& InsnNode::is_same(cx, Self::data(cx, this).resolve, Self::data(cx, obj).resolve);
		}
		false
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::InvokeCustomRawNode(_)) {
			// Java `super.isSame(obj)` is `InvokeNode.isSame` (no re-dispatch); `resolve.isSame(other.resolve)`
			// is a virtual call on the resolve insn, each read from its own body.
			return InvokeNode::is_same_cross_body(cx, this_mth, this, other_mth, obj)
				&& InsnNode::is_same_cross_body(
					cx,
					this_mth,
					Self::data_of(cx, this_mth, this).resolve,
					other_mth,
					Self::data_of(cx, other_mth, obj).resolve,
				);
		}
		false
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
		if !InsnNode::append_args(cx, this, &mut sb) {
			sb.append_char(b'\n' as u16);
		}
		InsnNode::append_attributes(cx, this, &mut sb);
		sb.append_str(" call-site: \n  ");
		// Java `Utils.listToString(callSiteValues, "\n  ")`: returns "" for a null list.
		let values_str = match &Self::data(cx, this).call_site_values {
			Some(values) => {
				utils::list_to_string_iterable_string_function(values.iter(), &JStr::from("\n  "), |v: &EncodedValue| {
					v.to_jstring()
				})
			}
			None => JStr::from(""),
		};
		sb.append(&values_str);
		sb.append_char(b'\n' as u16);
		sb.build()
	}
}

/// `ir::insn_tree::DetachedCopy` payload copy (PORTING.md resolved question 11f/17f): the
/// inherited `InvokeNode` data (`type`, `mth`) and `callSiteValues` hold no body IDs; `resolve`
/// is an insn owned by this one (Java `private final InvokeNode resolve`), so it is copied along.
impl crate::ir::insn_tree::DetachedCopy for InvokeCustomRawNode {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		InvokeCustomRawNode {
			invoke: self.invoke.clone(),
			resolve: m.insn(self.resolve),
			call_site_values: self.call_site_values.clone(),
		}
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for InvokeCustomRawNode {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.resolve.trace(m);
	}
}
