// Ported from jadx-core/src/main/java/jadx/core/dex/regions/conditions/IfCondition.java

//! Java `public final class IfCondition extends AttrNode`.
//!
//! TYPES.tsv: body scope, `CondId` (stored in `MethodBody.conds`), equality `identity-mixed`
//! (Java `equals` is structural over `mode`/`args` with `Compare` by identity; the copy
//! constructor shares children, so children keep arena identity). Instance methods are
//! associated functions taking `cx` and `this: CondId`; Java statics are free functions.
//!
//! `args` is a `JList<CondId>` (OWNERSHIP.tsv lists `Vec<CondId>`; PORTING.md maps a `List`
//! field to `JList`): `Collections.emptyList()` → `JList::empty_list()` (mutators throw UOE like
//! the JDK), `Collections.singletonList` → `JList::singleton_list`, `new ArrayList<>(..)` →
//! a plain `JList`. `Arrays.asList(..)` (fixed-size: `add` throws UOE, `set` allowed) is a plain
//! `JList`: the only mutator call, `addArg` from `merge`, always targets a fresh copy-constructed
//! `ArrayList`, so the fixed-size `add` throw is never reached in Java.

use crate::core::dex::attributes::attr_node::{forward_attribute_node, AttrNode};
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::{self, LiteralArg};
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::regions::conditions::compare::Compare;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, CompareId, CondId, InsnId, MethodId};
use crate::java::hash::{identity_hash_stand_in, list_hash, JavaHash};
use crate::java::util::JavaEnum;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public enum Mode` (nested in `IfCondition`). Equality is enum identity (variant
/// equality); `hashCode` is the identity hash (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
	COMPARE,
	TERNARY,
	NOT,
	AND,
	OR,
}

impl JavaEnum for Mode {
	const VALUES: &'static [Self] = &[Mode::COMPARE, Mode::TERNARY, Mode::NOT, Mode::AND, Mode::OR];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl Mode {
	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			Mode::COMPARE => "COMPARE",
			Mode::TERNARY => "TERNARY",
			Mode::NOT => "NOT",
			Mode::AND => "AND",
			Mode::OR => "OR",
		}
	}

	/// Java `Enum.toString()` (not overridden: equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `IfCondition`.
pub struct IfCondition {
	/// Inherited `AttrNode` state.
	pub attr_node: AttrNode,
	/// Java `private final List<IfCondition> args` (never null). `None` is the
	/// `Collections.emptyList()` of the `COMPARE` constructors (most conditions); other lists are
	/// boxed (PORTING.md 25 L5).
	args: Option<Box<JList<CondId>>>,
	/// Java `private final Compare compare` (null unless `mode == COMPARE`): the `CompareId`
	/// index, `NO_COMPARE` = null.
	compare: u32,
	/// Java `private final Mode mode`.
	mode: Mode,
}

forward_attribute_node!(IfCondition, attr_node);

// Layout check (PORTING.md 25 L5).
const _: () = assert!(std::mem::size_of::<IfCondition>() == 32);

/// Null `compare` (compare IDs are arena indices, far below `u32::MAX`).
const NO_COMPARE: u32 = u32::MAX;

#[inline]
fn raw_compare(compare: Option<CompareId>) -> u32 {
	match compare {
		Some(c) => {
			debug_assert!(c.0 != NO_COMPARE);
			c.0
		}
		None => NO_COMPARE,
	}
}

impl IfCondition {
	/// `args` as a list (`Collections.emptyList()` for `None`).
	#[inline]
	fn args(&self) -> &[CondId] {
		match &self.args {
			Some(list) => &list[..],
			None => &[],
		}
	}

	/// `compare` (null for `NO_COMPARE`).
	#[inline]
	fn compare(&self) -> Option<CompareId> {
		if self.compare == NO_COMPARE {
			None
		} else {
			Some(CompareId(self.compare))
		}
	}
}

impl IfCondition {
	/// Java `private IfCondition(Compare compare)`.
	fn new_compare(cx: &mut Ctx, compare: CompareId) -> CondId {
		cx.body_mut().conds.alloc(IfCondition {
			attr_node: AttrNode::new(),
			mode: Mode::COMPARE,
			compare: raw_compare(Some(compare)),
			// Java `Collections.emptyList()`.
			args: None,
		})
	}

	/// Java `private IfCondition(Mode mode, List<IfCondition> args)`.
	fn new_mode_list(cx: &mut Ctx, mode: Mode, args: JList<CondId>) -> CondId {
		cx.body_mut().conds.alloc(IfCondition {
			attr_node: AttrNode::new(),
			mode,
			args: Some(Box::new(args)),
			compare: NO_COMPARE,
		})
	}

	/// Java `private IfCondition(IfCondition c)`.
	fn new_if_condition(cx: &mut Ctx, c: CondId) -> CondId {
		let c_mode = cx.body().conds[c].mode;
		let c_compare = cx.body().conds[c].compare;
		let args = if c_mode == Mode::COMPARE {
			// Java `Collections.emptyList()`.
			None
		} else {
			Some(Box::new(JList::from(cx.body().conds[c].args().to_vec())))
		};
		cx.body_mut().conds.alloc(IfCondition { attr_node: AttrNode::new(), mode: c_mode, compare: c_compare, args })
	}

	/// Java `public Mode getMode()`.
	pub fn get_mode(cx: &Ctx, this: CondId) -> Mode {
		cx.body().conds[this].mode
	}

	/// Java `public List<IfCondition> getArgs()` (live internal list).
	pub fn get_args<'a>(cx: &'a Ctx, this: CondId) -> &'a [CondId] {
		&cx.body().conds[this].args()
	}

	/// Java `public IfCondition first()`.
	pub fn first(cx: &Ctx, this: CondId) -> CondId {
		cx.body().conds[this].args()[0]
	}

	/// Java `public IfCondition second()`.
	pub fn second(cx: &Ctx, this: CondId) -> CondId {
		cx.body().conds[this].args()[1]
	}

	/// Java `public IfCondition third()`.
	pub fn third(cx: &Ctx, this: CondId) -> CondId {
		cx.body().conds[this].args()[2]
	}

	/// Java `public void addArg(IfCondition c)`.
	pub fn add_arg(cx: &mut Ctx, this: CondId, c: CondId) {
		match &mut cx.body_mut().conds[this].args {
			Some(list) => list.add(c),
			// `Collections.emptyList().add`: throws UnsupportedOperationException.
			None => JList::<CondId>::empty_list().add(c),
		}
	}

	/// Java `public boolean isCompare()`.
	pub fn is_compare(cx: &Ctx, this: CondId) -> bool {
		cx.body().conds[this].mode == Mode::COMPARE
	}

	/// Java `public Compare getCompare()` (null for non-COMPARE modes).
	pub fn get_compare(cx: &Ctx, this: CondId) -> Option<CompareId> {
		cx.body().conds[this].compare()
	}

	/// Java `public List<RegisterArg> getRegisterArgs()`.
	pub fn get_register_args(cx: &Ctx, this: CondId) -> JList<ArgId> {
		let mut list: JList<ArgId> = JList::new();
		if cx.body().conds[this].mode == Mode::COMPARE {
			let compare = cx.body().conds[this].compare().expect("NPE: IfCondition.compare is null");
			let insn = Compare::get_insn(cx, compare);
			InsnNode::get_register_args(cx, insn, &mut list);
		} else {
			let args = cx.body().conds[this].args().to_vec();
			for arg in args {
				let sub = IfCondition::get_register_args(cx, arg);
				list.add_all(sub);
			}
		}
		list
	}

	/// Java `public boolean replaceArg(InsnArg from, InsnArg to)`.
	pub fn replace_arg(cx: &mut Ctx, this: CondId, from: ArgId, to: ArgId) -> bool {
		if cx.body().conds[this].mode == Mode::COMPARE {
			let compare = cx.body().conds[this].compare().expect("NPE: IfCondition.compare is null");
			let insn = Compare::get_insn(cx, compare);
			return InsnNode::replace_arg(cx, insn, from, to);
		}
		// `args` is never mutated during this loop (only `addArg` mutates, on fresh copies).
		let args = cx.body().conds[this].args().to_vec();
		for arg in args {
			if IfCondition::replace_arg(cx, arg, from, to) {
				return true;
			}
		}
		false
	}

	/// Java `public void visitInsns(Consumer<InsnNode> visitor)`.
	pub fn visit_insns(cx: &mut Ctx, this: CondId, visitor: &mut dyn FnMut(&mut Ctx, InsnId)) {
		if cx.body().conds[this].mode == Mode::COMPARE {
			let compare = cx.body().conds[this].compare().expect("NPE: IfCondition.compare is null");
			let insn = Compare::get_insn(cx, compare);
			InsnNode::visit_insns_consumer(cx, insn, visitor);
		} else {
			let args = cx.body().conds[this].args().to_vec();
			for arg in args {
				IfCondition::visit_insns(cx, arg, visitor);
			}
		}
	}

	/// Java `public List<InsnNode> collectInsns()`.
	pub fn collect_insns(cx: &mut Ctx, this: CondId) -> JList<InsnId> {
		let mut list: JList<InsnId> = JList::new();
		IfCondition::visit_insns(cx, this, &mut |_, insn| list.add(insn));
		list
	}

	/// Java `public int getSourceLine()`.
	pub fn get_source_line(cx: &mut Ctx, this: CondId) -> i32 {
		for insn in IfCondition::collect_insns(cx, this) {
			let line = cx.body().insns[insn].get_source_line();
			if line != 0 {
				return line;
			}
		}
		0
	}

	/// Java `@Nullable public InsnNode getFirstInsn()`.
	pub fn get_first_insn(cx: &Ctx, this: CondId) -> Option<InsnId> {
		if cx.body().conds[this].mode == Mode::COMPARE {
			let compare = cx.body().conds[this].compare().expect("NPE: IfCondition.compare is null");
			return Some(Compare::get_insn(cx, compare));
		}
		let first = cx.body().conds[this].args()[0];
		IfCondition::get_first_insn(cx, first)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx, this: CondId) -> JStr {
		let mode = cx.body().conds[this].mode;
		match mode {
			Mode::COMPARE => {
				let compare = cx.body().conds[this].compare().expect("NPE: IfCondition.compare is null");
				Compare::to_jstring(cx, compare)
			}
			Mode::TERNARY => {
				let mut sb = JStrBuilder::new();
				sb.append(&IfCondition::to_jstring(cx, IfCondition::first(cx, this)));
				sb.append_str(" ? ");
				sb.append(&IfCondition::to_jstring(cx, IfCondition::second(cx, this)));
				sb.append_str(" : ");
				sb.append(&IfCondition::to_jstring(cx, IfCondition::third(cx, this)));
				sb.build()
			}
			Mode::NOT => {
				let mut sb = JStrBuilder::new();
				sb.append_str("!(");
				sb.append(&IfCondition::to_jstring(cx, IfCondition::first(cx, this)));
				sb.append_char(b')' as u16);
				sb.build()
			}
			Mode::AND | Mode::OR => {
				let op = if mode == Mode::OR { " || " } else { " && " };
				let mut sb = JStrBuilder::new();
				sb.append_char(b'(' as u16);
				let args = cx.body().conds[this].args().to_vec();
				let mut it = args.into_iter().peekable();
				while let Some(arg) = it.next() {
					sb.append(&IfCondition::to_jstring(cx, arg));
					if it.peek().is_some() {
						sb.append_str(op);
					}
				}
				sb.append_char(b')' as u16);
				sb.build()
			}
		}
		// JAVA: `return "??";` after the switch is unreachable: the match over Mode is exhaustive.
	}

	/// Java `@Override public boolean equals(Object obj)`.
	pub fn java_equals(cx: &Ctx, this: CondId, obj: CondId) -> bool {
		if this == obj {
			return true;
		}
		// JAVA: `!(obj instanceof IfCondition)` — callers only pass IfCondition.
		let this_mode = cx.body().conds[this].mode;
		let other_mode = cx.body().conds[obj].mode;
		if this_mode != other_mode {
			return false;
		}
		// Objects.equals(args, other.args): List.equals with element IfCondition.equals.
		let args_equal = {
			let a = &cx.body().conds[this].args();
			let b = &cx.body().conds[obj].args();
			a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| IfCondition::java_equals(cx, *x, *y))
		};
		// Compare has no equals override: identity.
		args_equal && cx.body().conds[this].compare() == cx.body().conds[obj].compare()
	}

	/// Java `@Override public boolean equals(Object obj)` with `this` in the body of `this_mth` and
	/// `obj` in the body of `other_mth`; each side (mode, args, compare) is read from its own body.
	/// Identity (and Compare identity) can only hold when both live in the same body.
	pub fn java_equals_cross_body(cx: &Ctx, this_mth: MethodId, this: CondId, other_mth: MethodId, obj: CondId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		// JAVA: `!(obj instanceof IfCondition)` — callers only pass IfCondition.
		let this_cond = &cx.body_of(this_mth).conds[this];
		let other_cond = &cx.body_of(other_mth).conds[obj];
		if this_cond.mode != other_cond.mode {
			return false;
		}
		// Objects.equals(args, other.args): List.equals with element IfCondition.equals.
		let args_equal = {
			let a = this_cond.args();
			let b = other_cond.args();
			a.len() == b.len()
				&& a.iter().zip(b.iter()).all(|(x, y)| IfCondition::java_equals_cross_body(cx, this_mth, *x, other_mth, *y))
		};
		// Compare has no equals override: identity (distinct bodies never share a Compare object).
		let compare_equal = match (this_cond.compare(), other_cond.compare()) {
			(None, None) => true,
			(Some(a), Some(b)) => this_mth == other_mth && a == b,
			_ => false,
		};
		args_equal && compare_equal
	}

	/// Java `@Override public int hashCode()`.
	///
	/// `super.hashCode()` (AttrNode, not overridden), `Mode.hashCode()` and `Compare.hashCode()`
	/// are Java identity hashes → `identity_hash_stand_in` (DIVERGENCES.md "identity hash").
	pub fn hash_code(cx: &Ctx, this: CondId) -> i32 {
		let mut result: i32 = identity_hash_stand_in(this.0 as usize);
		let mode = cx.body().conds[this].mode;
		result = result.wrapping_mul(31).wrapping_add(identity_hash_stand_in(mode.ordinal()));
		// List.hashCode over IfCondition.hashCode of each element.
		let args = cx.body().conds[this].args().to_vec();
		let hashes: Vec<CondHash> = args.iter().map(|a| CondHash(IfCondition::hash_code(cx, *a))).collect();
		result = result.wrapping_mul(31).wrapping_add(list_hash(&hashes));
		let compare_hash = match cx.body().conds[this].compare() {
			Some(c) => identity_hash_stand_in(c.0 as usize),
			None => 0,
		};
		result = result.wrapping_mul(31).wrapping_add(compare_hash);
		result
	}
}

/// Precomputed element hash for `list_hash` (List.hashCode needs `cx` per element).
struct CondHash(i32);

impl JavaHash for CondHash {
	fn java_hash(&self) -> i32 {
		self.0
	}
}

/// Java `public static IfCondition fromIfBlock(BlockNode header)`.
pub fn from_if_block(cx: &mut Ctx, header: BlockId) -> Option<CondId> {
	let last_insn = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(header)));
	let last_insn = last_insn?;
	// `(IfNode) lastInsn`
	if !matches!(cx.body().insns[last_insn].kind, InsnNodeKind::IfNode(..)) {
		panic!("ClassCastException: IfCondition.fromIfBlock: last insn is not IfNode");
	}
	Some(from_if_node(cx, last_insn))
}

/// Java `public static IfCondition fromIfNode(IfNode insn)`.
pub fn from_if_node(cx: &mut Ctx, insn: InsnId) -> CondId {
	let compare = Compare::new(cx, insn);
	IfCondition::new_compare(cx, compare)
}

/// Java `public static IfCondition ternary(IfCondition a, IfCondition b, IfCondition c)`.
pub fn ternary(cx: &mut Ctx, a: CondId, b: CondId, c: CondId) -> CondId {
	IfCondition::new_mode_list(cx, Mode::TERNARY, JList::from(vec![a, b, c]))
}

/// Java `public static IfCondition merge(Mode mode, IfCondition a, IfCondition b)`.
pub fn merge(cx: &mut Ctx, mode: Mode, a: CondId, b: CondId) -> CondId {
	if IfCondition::get_mode(cx, a) == mode {
		let n = IfCondition::new_if_condition(cx, a);
		IfCondition::add_arg(cx, n, b);
		return n;
	}
	IfCondition::new_mode_list(cx, mode, JList::from(vec![a, b]))
}

/// Java `public static IfCondition invert(IfCondition cond)`.
pub fn invert(cx: &mut Ctx, cond: CondId) -> CondId {
	let mode = IfCondition::get_mode(cx, cond);
	match mode {
		Mode::COMPARE => {
			let compare = IfCondition::get_compare(cx, cond).expect("NPE: IfCondition.compare is null");
			let inverted = Compare::invert(cx, compare);
			IfCondition::new_compare(cx, inverted)
		}
		Mode::TERNARY => {
			let first = IfCondition::first(cx, cond);
			let second = IfCondition::second(cx, cond);
			let not_second = not(cx, second);
			let third = IfCondition::third(cx, cond);
			let not_third = not(cx, third);
			ternary(cx, first, not_second, not_third)
		}
		Mode::NOT => IfCondition::first(cx, cond),
		Mode::AND | Mode::OR => {
			let args = IfCondition::get_args(cx, cond).to_vec();
			let mut new_args: JList<CondId> = JList::with_capacity(args.len());
			for arg in args {
				let inv = invert(cx, arg);
				new_args.add(inv);
			}
			IfCondition::new_mode_list(cx, if mode == Mode::AND { Mode::OR } else { Mode::AND }, new_args)
		}
	}
	// JAVA: `throw new JadxRuntimeException("Unknown mode for invert: " + mode)` is unreachable:
	// the match over Mode is exhaustive.
}

/// Java `public static IfCondition not(IfCondition cond)`.
pub fn not(cx: &mut Ctx, cond: CondId) -> CondId {
	if IfCondition::get_mode(cx, cond) == Mode::NOT {
		return IfCondition::first(cx, cond);
	}
	if let Some(compare) = IfCondition::get_compare(cx, cond) {
		let inverted = Compare::invert(cx, compare);
		return IfCondition::new_compare(cx, inverted);
	}
	IfCondition::new_mode_list(cx, Mode::NOT, JList::singleton_list(cond))
}

/// Java `public static IfCondition simplify(IfCondition cond)`.
pub fn simplify(cx: &mut Ctx, cond: CondId) -> CondId {
	let mut cond = cond;
	if IfCondition::is_compare(cx, cond) {
		let c = IfCondition::get_compare(cx, cond).expect("NPE: IfCondition.compare is null");
		let i = simplify_cmp_op(cx, c);
		if let Some(i) = i {
			return i;
		}
		if Compare::get_op(cx, c) == IfOp::EQ && {
			let b = Compare::get_b(cx, c);
			InsnArg::is_false(cx, b)
		} {
			let inverted = Compare::invert(cx, c);
			let inner = IfCondition::new_compare(cx, inverted);
			cond = IfCondition::new_mode_list(cx, Mode::NOT, JList::singleton_list(inner));
		} else {
			Compare::normalize(cx, c);
		}
	}
	let mut args: Option<JList<CondId>> = None;
	let mut i: usize = 0;
	while i < IfCondition::get_args(cx, cond).len() {
		let arg = IfCondition::get_args(cx, cond)[i];
		let simpl = simplify(cx, arg);
		if simpl != arg {
			if args.is_none() {
				args = Some(JList::from(IfCondition::get_args(cx, cond).to_vec()));
			}
			args.as_mut().unwrap().set(i, simpl);
		}
		i += 1;
	}
	if let Some(args) = args {
		// arguments was changed
		let mode = IfCondition::get_mode(cx, cond);
		cond = IfCondition::new_mode_list(cx, mode, args);
	}
	if IfCondition::get_mode(cx, cond) == Mode::NOT
		&& IfCondition::get_mode(cx, IfCondition::first(cx, cond)) == Mode::NOT
	{
		let first = IfCondition::first(cx, cond);
		cond = invert(cx, first);
	}
	if IfCondition::get_mode(cx, cond) == Mode::TERNARY
		&& IfCondition::get_mode(cx, IfCondition::first(cx, cond)) == Mode::NOT
	{
		cond = invert(cx, cond);
	}

	// for condition with a lot of negations => make invert
	if IfCondition::get_mode(cx, cond) == Mode::OR || IfCondition::get_mode(cx, cond) == Mode::AND {
		let count = IfCondition::get_args(cx, cond).len() as i32;
		if count > 1 {
			let mut neg_count: i32 = 0;
			let cond_args = IfCondition::get_args(cx, cond).to_vec();
			for arg in cond_args {
				if IfCondition::get_mode(cx, arg) == Mode::NOT
					|| (IfCondition::is_compare(cx, arg)
						&& Compare::get_op(
							cx,
							IfCondition::get_compare(cx, arg).expect("NPE: IfCondition.compare is null"),
						) == IfOp::NE)
				{
					neg_count += 1;
				}
			}
			if neg_count > count / 2 {
				let inv = invert(cx, cond);
				return not(cx, inv);
			}
		}
	}
	cond
}

/// Java `private static IfCondition simplifyCmpOp(Compare c)`.
fn simplify_cmp_op(cx: &mut Ctx, c: CompareId) -> Option<CondId> {
	let a = Compare::get_a(cx, c);
	if !InsnArg::is_insn_wrap(cx, a) {
		return None;
	}
	let b = Compare::get_b(cx, c);
	if !InsnArg::is_literal(cx, b) {
		return None;
	}
	// `((LiteralArg) c.getB()).getLiteral()`
	let lit: i64 = LiteralArg::get_literal(cx, b);
	if lit != 0 && lit != 1 {
		return None;
	}

	// `((InsnWrapArg) c.getA()).getWrapInsn()`
	let wrap_insn = InsnWrapArg::get_wrap_insn(cx, Compare::get_a(cx, c));
	match InsnNode::get_type(cx, wrap_insn) {
		InsnType::CMP_L | InsnType::CMP_G => {
			if lit == 0 {
				let insn = Compare::get_insn(cx, c);
				let op = IfNode::get_op(cx, insn);
				let arg0 = InsnNode::get_arg(cx, wrap_insn, 0);
				let arg1 = InsnNode::get_arg(cx, wrap_insn, 1);
				IfNode::change_condition(cx, insn, op, arg0, arg1);
			}
		}

		InsnType::ARITH => {
			let b_type = InsnArg::get_type(cx, Compare::get_b(cx, c));
			if matches!(&b_type, Some(t) if t.same(&arg_type::BOOLEAN)) {
				// `((ArithNode) wrapInsn).getOp()`
				let arith_op = ArithNode::get_op(cx, wrap_insn);
				if arith_op == ArithOp::OR || arith_op == ArithOp::AND {
					let if_op = IfNode::get_op(cx, Compare::get_insn(cx, c));
					let is_true = if_op == IfOp::NE && lit == 0 || if_op == IfOp::EQ && lit == 1;

					let op = if is_true { IfOp::NE } else { IfOp::EQ };
					let mode = if is_true && arith_op == ArithOp::OR || !is_true && arith_op == ArithOp::AND {
						Mode::OR
					} else {
						Mode::AND
					};

					let w0 = InsnNode::get_arg(cx, wrap_insn, 0);
					let f0 = literal_arg::lit_false(cx);
					let if1 = IfNode::new_if_op_int_insn_arg_insn_arg(cx, op, -1, w0, f0);
					let w1 = InsnNode::get_arg(cx, wrap_insn, 1);
					let f1 = literal_arg::lit_false(cx);
					let if2 = IfNode::new_if_op_int_insn_arg_insn_arg(cx, op, -1, w1, f1);
					let c1 = Compare::new(cx, if1);
					let cond1 = IfCondition::new_compare(cx, c1);
					let c2 = Compare::new(cx, if2);
					let cond2 = IfCondition::new_compare(cx, c2);
					return Some(IfCondition::new_mode_list(cx, mode, JList::from(vec![cond1, cond2])));
				}
			}
		}

		_ => {}
	}

	None
}

/// `ir::insn_tree::DetachedCopy`: owned copy of the condition (Java's `TernaryInsn.copy()` shares it).
/// Sub-conditions go through `m.cond`, the compare through `m.compare`, and attributes are copied.
impl crate::ir::insn_tree::DetachedCopy for IfCondition {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		let args = self.args.as_deref().map(|list| {
			Box::new(if list.is_empty() {
				list.clone()
			} else if list.is_immutable() {
				let mapped: Vec<CondId> = list.iter().map(|&c| m.cond(c)).collect();
				JList::unmodifiable(mapped)
			} else {
				let mut copy = list.clone();
				for i in 0..copy.len() {
					let c = copy[i];
					*copy.get_mut(i) = m.cond(c);
				}
				copy
			})
		});
		let mut attr_node = AttrNode::new();
		attr_node.copy_attributes_from_attr_node(&self.attr_node);
		IfCondition { attr_node, mode: self.mode, args, compare: raw_compare(self.compare().map(|c| m.compare(c))) }
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for IfCondition {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.attr_node.trace(m);
		self.args().trace(m);
		self.compare().trace(m);
	}
}
