// Ported from jadx-core/src/main/java/jadx/core/codegen/ConditionGen.java

//! Java `public class ConditionGen extends InsnGen`.
//!
//! TYPES.tsv: value class, chain `InsnGen`, equality `identity`. PORTING.md resolved question 5
//! (subclass mechanics for value types): the object is an `InsnGen` whose `kind` is
//! `InsnGenKind::ConditionGen` (no subclass fields). This file holds the subclass constructor
//! (`ConditionGen::new(..) -> InsnGen`) and the subclass methods as associated functions taking the
//! base (`this: &InsnGen`). `ConditionGen` itself is only the namespace for those functions.
//!
//! `ICodeWriter` is passed as the handle `&Shared<dyn ICodeWriter>`, matching InsnGen and
//! RegionGen (the callers, which pass their own handle through); each write borrows via `.get()`.

use std::collections::VecDeque;

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::insn_gen::{InsnGen, InsnGenKind};
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::conditions::compare::Compare;
use crate::core::dex::regions::conditions::if_condition::{IfCondition, Mode};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, CompareId, CondId, InsnId, Shared};
use crate::java::{JResult, JStr, JStrBuilder};
use crate::jthrow;

/// Java `private static class CondStack`.
struct CondStack {
	/// Java `private final Queue<IfCondition> stack = new ArrayDeque<>()`.
	stack: VecDeque<CondId>,
}

impl CondStack {
	/// Java implicit default constructor (field initializer `new ArrayDeque<>()`).
	fn new() -> CondStack {
		CondStack { stack: VecDeque::new() }
	}

	/// Java `public Queue<IfCondition> getStack()`.
	pub fn get_stack(&self) -> &VecDeque<CondId> {
		&self.stack
	}

	/// Java `public void push(IfCondition cond)`: `stack.add(cond)` (adds at the tail).
	pub fn push(&mut self, cond: CondId) {
		self.stack.push_back(cond);
	}

	/// Java `public IfCondition pop()`: `stack.poll()` (removes the head; null if empty).
	pub fn pop(&mut self) -> Option<CondId> {
		self.stack.pop_front()
	}
}

/// Namespace for the `ConditionGen` subclass members; the object itself is an `InsnGen` whose
/// `kind` is `InsnGenKind::ConditionGen`.
pub struct ConditionGen;

impl ConditionGen {
	/// Java `public ConditionGen(InsnGen insnGen)`: `super(insnGen.mgen, insnGen.fallback)`.
	pub fn new<'a>(insn_gen: &InsnGen<'a>) -> InsnGen<'a> {
		InsnGen::new_kind(InsnGenKind::ConditionGen, insn_gen.mgen, insn_gen.fallback)
	}

	/// Java `public void add(ICodeWriter code, IfCondition condition) throws CodegenException`.
	pub fn add_i_code_writer_if_condition(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		condition: CondId,
	) -> JResult<()> {
		ConditionGen::add_i_code_writer_cond_stack_if_condition(this, cx, code, &mut CondStack::new(), condition)
	}

	/// Java `void wrap(ICodeWriter code, IfCondition condition) throws CodegenException`
	/// (package-private).
	pub(crate) fn wrap_i_code_writer_if_condition(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		condition: CondId,
	) -> JResult<()> {
		ConditionGen::wrap_i_code_writer_cond_stack_if_condition(this, cx, code, &mut CondStack::new(), condition)
	}

	/// Java `private void add(ICodeWriter code, CondStack stack, IfCondition condition) throws CodegenException`.
	fn add_i_code_writer_cond_stack_if_condition(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		stack: &mut CondStack,
		condition: CondId,
	) -> JResult<()> {
		stack.push(condition);
		match IfCondition::get_mode(cx, condition) {
			Mode::COMPARE => {
				let compare = IfCondition::get_compare(cx, condition).expect("NPE: IfCondition.getCompare() is null in COMPARE mode");
				ConditionGen::add_compare(this, cx, code, stack, compare)?;
			}

			Mode::TERNARY => {
				ConditionGen::add_ternary(this, cx, code, stack, condition)?;
			}

			Mode::NOT => {
				ConditionGen::add_not(this, cx, code, stack, condition)?;
			}

			Mode::AND | Mode::OR => {
				ConditionGen::add_and_or(this, cx, code, stack, condition)?;
			}

			#[allow(unreachable_patterns)]
			_ => {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Unknown condition mode: {}", IfCondition::get_mode(cx, condition).to_jstring());
			}
		}
		stack.pop();
		Ok(())
	}

	/// Java `private void wrap(ICodeWriter code, CondStack stack, IfCondition cond) throws CodegenException`.
	fn wrap_i_code_writer_cond_stack_if_condition(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		stack: &mut CondStack,
		cond: CondId,
	) -> JResult<()> {
		let wrap = ConditionGen::is_wrap_needed(this, cx, cond);
		if wrap {
			code.get().add_char('(' as u16);
		}
		ConditionGen::add_i_code_writer_cond_stack_if_condition(this, cx, code, stack, cond)?;
		if wrap {
			code.get().add_char(')' as u16);
		}
		Ok(())
	}

	/// Java `private void wrap(ICodeWriter code, InsnArg firstArg) throws CodegenException`.
	fn wrap_i_code_writer_insn_arg(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		first_arg: ArgId,
	) -> JResult<()> {
		let wrap = is_arg_wrap_needed(cx, first_arg);
		if wrap {
			code.get().add_char('(' as u16);
		}
		this.add_arg_i_code_writer_insn_arg_boolean(cx, code, first_arg, false)?;
		if wrap {
			code.get().add_char(')' as u16);
		}
		Ok(())
	}

	/// Java `private void addCompare(ICodeWriter code, CondStack stack, Compare compare) throws CodegenException`.
	fn add_compare(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		stack: &mut CondStack,
		compare: CompareId,
	) -> JResult<()> {
		let mut op: IfOp = Compare::get_op(cx, compare);
		let first_arg: ArgId = Compare::get_a(cx, compare);
		let second_arg: ArgId = Compare::get_b(cx, compare);
		if InsnArg::get_type(cx, first_arg).expect("NPE: InsnArg.getType() is null") == *arg_type::BOOLEAN
			&& InsnArg::is_literal(cx, second_arg)
			&& InsnArg::get_type(cx, second_arg).expect("NPE: InsnArg.getType() is null") == *arg_type::BOOLEAN
		{
			// JAVA: (LiteralArg) secondArg — isLiteral() checked above.
			let lit: ArgId = second_arg;
			if LiteralArg::get_literal(cx, lit) == 0 {
				op = op.invert();
			}
			if op == IfOp::EQ {
				// == true
				if stack.get_stack().len() == 1 {
					this.add_arg_i_code_writer_insn_arg_boolean(cx, code, first_arg, false)?;
				} else {
					ConditionGen::wrap_i_code_writer_insn_arg(this, cx, code, first_arg)?;
				}
				return Ok(());
			} else if op == IfOp::NE {
				// != true
				code.get().add_char('!' as u16);
				ConditionGen::wrap_i_code_writer_insn_arg(this, cx, code, first_arg)?;
				return Ok(());
			}
			let mut msg = JStrBuilder::new();
			msg.append_str("Unsupported boolean condition ").append(&op.get_symbol());
			MethodNode::add_warn(&mut *cx.root, this.mth, msg.build());
		}

		let wrap_first = is_arg_wrap_needed(cx, first_arg);
		this.add_arg_i_code_writer_insn_arg_boolean(cx, code, first_arg, wrap_first)?;
		code.get().add_char(' ' as u16).add_string(&op.get_symbol()).add_char(' ' as u16);
		let wrap_second = is_arg_wrap_needed(cx, second_arg);
		this.add_arg_i_code_writer_insn_arg_boolean(cx, code, second_arg, wrap_second)?;
		Ok(())
	}

	/// Java `private void addTernary(ICodeWriter code, CondStack stack, IfCondition condition) throws CodegenException`.
	fn add_ternary(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		stack: &mut CondStack,
		condition: CondId,
	) -> JResult<()> {
		let first = IfCondition::first(cx, condition);
		ConditionGen::add_i_code_writer_cond_stack_if_condition(this, cx, code, stack, first)?;
		code.get().add_string(&JStr::from(" ? "));
		let second = IfCondition::second(cx, condition);
		ConditionGen::add_i_code_writer_cond_stack_if_condition(this, cx, code, stack, second)?;
		code.get().add_string(&JStr::from(" : "));
		let third = IfCondition::third(cx, condition);
		ConditionGen::add_i_code_writer_cond_stack_if_condition(this, cx, code, stack, third)?;
		Ok(())
	}

	/// Java `private void addNot(ICodeWriter code, CondStack stack, IfCondition condition) throws CodegenException`.
	fn add_not(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		stack: &mut CondStack,
		condition: CondId,
	) -> JResult<()> {
		code.get().add_char('!' as u16);
		let arg0 = IfCondition::get_args(cx, condition)[0];
		ConditionGen::wrap_i_code_writer_cond_stack_if_condition(this, cx, code, stack, arg0)
	}

	/// Java `private void addAndOr(ICodeWriter code, CondStack stack, IfCondition condition) throws CodegenException`.
	fn add_and_or(
		this: &InsnGen<'_>,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		stack: &mut CondStack,
		condition: CondId,
	) -> JResult<()> {
		let mode: &str = if IfCondition::get_mode(cx, condition) == Mode::AND { " && " } else { " || " };
		// JAVA: iterator over condition.getArgs(); codegen does not modify the list (Java would
		// throw ConcurrentModificationException), so a snapshot iterates the same elements.
		let args: Vec<CondId> = IfCondition::get_args(cx, condition).to_vec();
		let mut it = args.into_iter().peekable();
		while let Some(next) = it.next() {
			ConditionGen::wrap_i_code_writer_cond_stack_if_condition(this, cx, code, stack, next)?;
			if it.peek().is_some() {
				code.get().add_string(&JStr::from(mode));
			}
		}
		Ok(())
	}

	/// Java `private boolean isWrapNeeded(IfCondition condition)`.
	fn is_wrap_needed(_this: &InsnGen<'_>, cx: &Ctx<'_>, condition: CondId) -> bool {
		if IfCondition::is_compare(cx, condition) || cx.body().conds[condition].contains_a_flag(AFlag::DONT_WRAP) {
			return false;
		}
		IfCondition::get_mode(cx, condition) != Mode::NOT
	}
}

/// Java `private static boolean isArgWrapNeeded(InsnArg arg)`.
fn is_arg_wrap_needed(cx: &Ctx<'_>, arg: ArgId) -> bool {
	if !InsnArg::is_insn_wrap(cx, arg) {
		return false;
	}
	// JAVA: ((InsnWrapArg) arg).getWrapInsn() — isInsnWrap() checked above.
	let insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
	let insn_type: InsnType = InsnNode::get_type(cx, insn);
	if insn_type == InsnType::ARITH {
		// JAVA: ((ArithNode) insn).getOp() — insn type ARITH is always an ArithNode.
		match ArithNode::get_op(cx, insn) {
			ArithOp::ADD | ArithOp::SUB | ArithOp::MUL | ArithOp::DIV | ArithOp::REM => false,

			_ => true,
		}
	} else {
		match insn_type {
			InsnType::INVOKE
			| InsnType::SGET
			| InsnType::IGET
			| InsnType::AGET
			| InsnType::CONST
			| InsnType::ARRAY_LENGTH => false,

			_ => true,
		}
	}
}
