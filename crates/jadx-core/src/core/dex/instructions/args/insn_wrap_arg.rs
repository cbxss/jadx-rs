// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/InsnWrapArg.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::insn_tree::{DetachedCopy, IdMap};
use crate::ir::{ArgId, InsnId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JStr, JStrBuilder};

/// Subclass data in `InsnArgKind::InsnWrapArg`; inherited fields live in `InsnArg`.
pub struct InsnWrapArg {
	/// OWNERSHIP.tsv: non-null `InsnId`, Java `private final InsnNode wrappedInsn`.
	wrapped_insn: InsnId,
}

impl InsnWrapArg {
	/// Use `insn_arg::wrap_insn_into_arg` instead of this constructor.
	pub(crate) fn new(cx: &mut Ctx, insn: InsnId) -> ArgId {
		let result = InsnNode::get_result(cx, insn);
		let type_ = match result {
			Some(result) => InsnArg::get_type(cx, result),
			None => Some(arg_type::UNKNOWN.clone()),
		};
		let mut arg = InsnArg::new_kind(InsnArgKind::InsnWrapArg(Self { wrapped_insn: insn }));
		arg.typed.type_ = type_;
		cx.body_mut().args.alloc(arg)
	}

	pub fn get_wrap_insn(cx: &Ctx, this: ArgId) -> InsnId {
		Self::data(cx, this).wrapped_insn
	}

	/// Body-agnostic accessor for the wrapped insn id (for callers holding an explicit body).
	pub fn wrapped_insn(&self) -> InsnId {
		self.wrapped_insn
	}

	pub fn un_wrap_with_copy(cx: &mut Ctx, this: ArgId) -> InsnId {
		let wrapped_insn = Self::data(cx, this).wrapped_insn;
		let copy = InsnNode::copy_without_result(cx, wrapped_insn);
		cx.body_mut().insns[copy].remove_a_flag(AFlag::WRAPPED);
		copy
	}

	pub fn set_parent_insn(cx: &mut Ctx, this: ArgId, parent_insn: Option<InsnId>) {
		let wrapped_insn = Self::data(cx, this).wrapped_insn;
		if parent_insn == Some(wrapped_insn) {
			let mut message = JStrBuilder::new();
			message.append_str("Can't wrap instruction info itself: ");
			message.append(&InsnNode::to_jstring(cx, parent_insn.expect("NPE: parentInsn")));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
		}
		cx.body_mut().args[this].parent_insn = parent_insn;
	}

	pub fn duplicate(cx: &mut Ctx, this: ArgId) -> ArgId {
		let wrap_insn = Self::data(cx, this).wrapped_insn;
		let wrap_insn_copy = InsnNode::copy_without_result(cx, wrap_insn);
		if InsnNode::get_result(cx, wrap_insn).is_some()
			&& cx.body().insns[wrap_insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE)
		{
			// keep same SSA var in result arg, this will break previous version, mark it for removal
			let result = InsnNode::get_result(cx, wrap_insn).expect("NPE: wrapInsn.getResult()");
			let result_copy = RegisterArg::duplicate(cx, result);
			InsnNode::set_result(cx, wrap_insn_copy, Some(result_copy));
			cx.body_mut().insns[wrap_insn].add_a_flag(AFlag::DONT_GENERATE);
		}
		let copy = Self::new(cx, wrap_insn_copy);
		let type_ = cx.body().args[this].typed.type_.clone();
		cx.body_mut().args[copy].typed.set_type(type_);
		InsnArg::copy_common_params(cx, this, copy)
	}

	pub fn is_insn_wrap(_cx: &Ctx, _this: ArgId) -> bool {
		true
	}

	pub fn hash_code(cx: &Ctx, this: ArgId) -> i32 {
		let wrapped_insn = Self::data(cx, this).wrapped_insn;
		InsnNode::hash_code(cx, wrapped_insn)
	}

	/// Java `equals(Object)`; no caller passes null (PORTING.md resolved question 4).
	pub fn java_equals(cx: &Ctx, this: ArgId, o: ArgId) -> bool {
		if this == o {
			return true;
		}
		if !matches!(&cx.body().args[o].kind, InsnArgKind::InsnWrapArg(_)) {
			return false;
		}
		let this_insn = Self::data(cx, this).wrapped_insn;
		let that_insn = Self::data(cx, o).wrapped_insn;
		if !InsnNode::is_same(cx, this_insn, that_insn) {
			return false;
		}
		let count = InsnNode::get_args_count(cx, this_insn);
		let mut i: i32 = 0;
		while i < count {
			let this_arg = InsnNode::get_arg(cx, this_insn, i);
			let that_arg = InsnNode::get_arg(cx, that_insn, i);
			if !InsnArg::java_equals(cx, this_arg, that_arg) {
				return false;
			}
			i = i.wrapping_add(1);
		}
		true
	}

	pub fn to_short_string(cx: &Ctx, this: ArgId) -> JStr {
		let wrapped_insn = Self::data(cx, this).wrapped_insn;
		if InsnNode::get_type(cx, wrapped_insn) == InsnType::CONST_STR {
			let mut sb = JStrBuilder::new();
			sb.append_str("(\"");
			sb.append(&ConstStringNode::get_string(cx, wrapped_insn).unwrap_or_else(|| JStr::from("null")));
			sb.append_str("\")");
			return sb.build();
		}
		let type_ = cx.body().args[this].typed.type_.clone();
		let mut sb = JStrBuilder::new();
		sb.append_str("(wrap ");
		append_type(&mut sb, &type_);
		sb.append_str(":");
		sb.append(&InsnNode::get_type(cx, wrapped_insn).to_jstring());
		sb.append_char(b')' as u16);
		sb.build()
	}

	pub fn to_jstring(cx: &Ctx, this: ArgId) -> JStr {
		let wrapped_insn = Self::data(cx, this).wrapped_insn;
		if InsnNode::get_type(cx, wrapped_insn) == InsnType::CONST_STR {
			let mut sb = JStrBuilder::new();
			sb.append_str("(\"");
			sb.append(&ConstStringNode::get_string(cx, wrapped_insn).unwrap_or_else(|| JStr::from("null")));
			sb.append_str("\")");
			return sb.build();
		}
		let type_ = cx.body().args[this].typed.type_.clone();
		let mut sb = JStrBuilder::new();
		sb.append_str("(wrap ");
		append_type(&mut sb, &type_);
		sb.append_str(":");
		sb.append(&InsnNode::to_jstring(cx, wrapped_insn));
		sb.append_char(b')' as u16);
		sb.build()
	}

	fn data<'c>(cx: &'c Ctx<'_>, this: ArgId) -> &'c InsnWrapArg {
		match &cx.body().args[this].kind {
			InsnArgKind::InsnWrapArg(wrap) => wrap,
			_ => panic!("ClassCastException: InsnArg is not InsnWrapArg"),
		}
	}
}

/// Detached copies of the owned wrapped insn go through the `IdMap` (see `ir::insn_tree`).
impl DetachedCopy for InsnWrapArg {
	fn detached_copy(&self, m: &mut dyn IdMap) -> Self {
		InsnWrapArg { wrapped_insn: m.insn(self.wrapped_insn) }
	}
}

fn append_type(sb: &mut JStrBuilder, type_: &Option<ArgType>) {
	match type_ {
		Some(type_) => { sb.append(&type_.to_jstring()); }
		None => { sb.append_str("null"); }
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for InsnWrapArg {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.wrapped_insn.trace(m);
	}
}
