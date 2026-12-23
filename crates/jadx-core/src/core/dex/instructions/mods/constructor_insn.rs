// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/mods/ConstructorInsn.java

//! Java `public final class ConstructorInsn extends BaseInvokeNode`.
//!
//! PORTING.md resolved questions 2 and 5: `ConstructorInsn` is the
//! `InsnNodeKind::ConstructorInsn(ConstructorInsn)` kind of the body-scope `InsnNode` arena object
//! (`InsnId`). This struct holds only the fields `ConstructorInsn` declares; the inherited
//! `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`. Overrides are associated
//! functions taking the insn ID; `BaseInvokeNode` / `InsnNode` dispatch on the kind to them.

use std::fmt;

use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassInfoId, InsnId, MethodId, MethodInfoId};
use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder};
use crate::jthrow;

/// Fields declared by Java `ConstructorInsn` (subclass data in `InsnNodeKind::ConstructorInsn`).
#[derive(Clone)]
pub struct ConstructorInsn {
	/// Java `private final MethodInfo callMth;`
	pub(crate) call_mth: MethodInfoId,
	/// Java `private final CallType callType;`
	pub(crate) call_type: CallType,
}

/// Java `public enum CallType` (nested in `ConstructorInsn`).
/// Equality is Java enum identity (`==`); `hashCode` is identity-based (TYPES.tsv
/// `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum CallType {
	/// just new instance
	CONSTRUCTOR,
	/// super call
	SUPER,
	/// call constructor from other constructor
	THIS,
	/// call itself
	SELF,
}

impl JavaEnum for CallType {
	/// Java `CallType.values()` (declaration order).
	const VALUES: &'static [Self] = &[CallType::CONSTRUCTOR, CallType::SUPER, CallType::THIS, CallType::SELF];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl CallType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			CallType::CONSTRUCTOR => "CONSTRUCTOR",
			CallType::SUPER => "SUPER",
			CallType::THIS => "THIS",
			CallType::SELF => "SELF",
		}
	}

	/// Java `Enum.toString()` = `name()`.
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

impl fmt::Display for CallType {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}

impl ConstructorInsn {
	/// The `ConstructorInsn` fields of an insn (Java `(ConstructorInsn) insn`).
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a ConstructorInsn {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstructorInsn(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ConstructorInsn"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a ConstructorInsn {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::ConstructorInsn(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ConstructorInsn"),
		}
	}

	/// Java `public ConstructorInsn(MethodNode mth, InvokeNode invoke)`:
	/// `this(mth, invoke, invoke.getCallMth())`.
	pub fn new_method_node_invoke_node(cx: &mut Ctx<'_>, mth: MethodId, invoke: InsnId) -> InsnId {
		let call_mth = BaseInvokeNode::get_call_mth(cx, invoke);
		Self::new_method_node_invoke_node_method_info(cx, mth, invoke, call_mth)
	}

	/// Java `public ConstructorInsn(MethodNode mth, InvokeNode invoke, MethodInfo callMth)`.
	pub fn new_method_node_invoke_node_method_info(
		cx: &mut Ctx<'_>,
		mth: MethodId,
		invoke: InsnId,
		call_mth: MethodInfoId,
	) -> InsnId {
		// super(InsnType.CONSTRUCTOR, invoke.getArgsCount() - 1);
		let args_count = InsnNode::get_args_count(cx, invoke).wrapping_sub(1);
		// this.callMth = callMth;
		// this.callType = getCallType(mth, callMth.getDeclClass(), invoke.getArg(0));
		// (computed before allocation: it only reads `callMth`, `mth` and the arg, and has no side effects)
		// JAVA: `super(..)` runs first, so an invoke without args (damaged dex) fails in
		// `new ArrayList<>(-1)`, not in `invoke.getArg(0)`.
		if args_count < 0 {
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", args_count);
		}
		let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth);
		let instance_arg = InsnNode::get_arg(cx, invoke, 0);
		let call_type = Self::get_call_type_method_node_class_info_insn_arg(cx, call_mth, mth, decl_class, instance_arg);
		let node = BaseInvokeNode::new_kind(
			InsnNodeKind::ConstructorInsn(ConstructorInsn { call_mth, call_type }),
			InsnType::CONSTRUCTOR,
			args_count,
		);
		let this = cx.body_mut().insns.alloc(node);
		let argc = InsnNode::get_args_count(cx, invoke);
		let mut i = 1;
		while i < argc {
			let arg = InsnNode::get_arg(cx, invoke, i);
			InsnNode::add_arg(cx, this, arg);
			i += 1;
		}
		this
	}

	/// Java `private CallType getCallType(MethodNode mth, ClassInfo classType, InsnArg instanceArg)`.
	/// Java reads the already-assigned field `this.callMth`; it is passed as `call_mth` because the
	/// insn is not yet allocated when the constructor computes the call type.
	fn get_call_type_method_node_class_info_insn_arg(
		cx: &Ctx<'_>,
		call_mth: MethodInfoId,
		mth: MethodId,
		class_type: ClassInfoId,
		instance_arg: ArgId,
	) -> CallType {
		if !InsnArg::is_this(cx, instance_arg) {
			return CallType::CONSTRUCTOR;
		}
		let parent_cls = MethodNode::get_parent_class(&*cx.root, mth);
		let parent_cls_info = ClassNode::get_class_info(&*cx.root, parent_cls);
		if !ClassInfo::java_equals(&*cx.root, class_type, Some(parent_cls_info)) {
			return CallType::SUPER;
		}
		let mth_info = MethodNode::get_method_info(&*cx.root, mth);
		if MethodInfo::get_short_id(&*cx.root, call_mth) == MethodInfo::get_short_id(&*cx.root, mth_info) {
			// self constructor
			return CallType::SELF;
		}
		CallType::THIS
	}

	/// Java `public ConstructorInsn(MethodInfo callMth, CallType callType)`.
	pub fn new_method_info_call_type(cx: &mut Ctx<'_>, call_mth: MethodInfoId, call_type: CallType) -> InsnId {
		// super(InsnType.CONSTRUCTOR, callMth.getArgsCount());
		let args_count = MethodInfo::get_args_count(&*cx.root, call_mth);
		let node = BaseInvokeNode::new_kind(
			InsnNodeKind::ConstructorInsn(ConstructorInsn { call_mth, call_type }),
			InsnType::CONSTRUCTOR,
			args_count,
		);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `@Override public MethodInfo getCallMth()`.
	pub fn get_call_mth(cx: &Ctx<'_>, this: InsnId) -> MethodInfoId {
		Self::data(cx, this).call_mth
	}

	/// Java `@Override @Nullable public RegisterArg getInstanceArg()`: always `null`.
	pub fn get_instance_arg(_cx: &Ctx<'_>, _this: InsnId) -> Option<ArgId> {
		None
	}

	/// Java `public ClassInfo getClassType()`.
	pub fn get_class_type(cx: &Ctx<'_>, this: InsnId) -> ClassInfoId {
		let call_mth = Self::data(cx, this).call_mth;
		MethodInfo::get_decl_class(&*cx.root, call_mth)
	}

	/// Java `public CallType getCallType()`.
	pub fn get_call_type(cx: &Ctx<'_>, this: InsnId) -> CallType {
		Self::data(cx, this).call_type
	}

	/// Java `public boolean isNewInstance()`.
	pub fn is_new_instance(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).call_type == CallType::CONSTRUCTOR
	}

	/// Java `public boolean isSuper()`.
	pub fn is_super(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).call_type == CallType::SUPER
	}

	/// Java `public boolean isThis()`.
	pub fn is_this(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).call_type == CallType::THIS
	}

	/// Java `public boolean isSelf()`.
	pub fn is_self(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).call_type == CallType::SELF
	}

	/// Java `@Override public boolean isStaticCall()`.
	pub fn is_static_call(_cx: &Ctx<'_>, _this: InsnId) -> bool {
		false
	}

	/// Java `@Override public int getFirstArgOffset()`.
	pub fn get_first_arg_offset(_cx: &Ctx<'_>, _this: InsnId) -> i32 {
		0
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		// Java `super.isSame(obj)`: BaseInvokeNode does not override it, so the base `InsnNode.isSame` body.
		if !matches!(cx.body().insns[obj].kind, InsnNodeKind::ConstructorInsn(..)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		let this_data = Self::data(cx, this);
		let other = Self::data(cx, obj);
		MethodInfo::java_equals(&*cx.root, this_data.call_mth, Some(other.call_mth))
			&& this_data.call_type == other.call_type
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::ConstructorInsn(..))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let this_data = Self::data_of(cx, this_mth, this);
		let other = Self::data_of(cx, other_mth, obj);
		MethodInfo::java_equals(&*cx.root, this_data.call_mth, Some(other.call_mth))
			&& this_data.call_type == other.call_type
	}

	/// Java `@Override public InsnNode copy()`:
	/// `copyCommonParams(new ConstructorInsn(callMth, callType))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let data = Self::data(cx, this);
		let call_mth = data.call_mth;
		let call_type = data.call_type;
		let copy = Self::new_method_info_call_type(cx, call_mth, call_type);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`:
	/// `super.toString() + " call: " + callMth + " type: " + callType`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let data = Self::data(cx, this);
		let call_mth = data.call_mth;
		let call_type = data.call_type;
		let mut sb = JStrBuilder::new();
		// `super.toString()`: BaseInvokeNode does not override it, so the base `InsnNode.toString` body.
		sb.append(&InsnNode::to_jstring_base(cx, this));
		sb.append_str(" call: ");
		sb.append(&MethodInfo::to_jstring(&*cx.root, call_mth));
		sb.append_str(" type: ");
		sb.append(&call_type.to_jstring());
		sb.build()
	}
}
