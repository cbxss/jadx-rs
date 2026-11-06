// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodInlineAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::{Attr, Ctx};
// OWNERSHIP.tsv: MethodInlineAttr.insn is `detached` -> owned `InsnTree` (PORTING.md "Object graph
// and ownership", resolved question 11f); same as FieldInitInsnAttr. Do not store a body InsnId
// here: it would go stale when the method unloads.
use crate::ir::{ArgId, AttrRef, InsnId, InsnTree, MethodId, Shared};
use crate::java::{JStr, JStrBuilder};

// Java `private static final MethodInlineAttr INLINE_NOT_NEEDED = new MethodInlineAttr(null, null);`
//
// One shared object (Java `==` identity): `inlineNotNeeded` adds this same handle to every method
// that needs no inlining.
// JAVA: `new MethodInlineAttr(null, null)` leaves argsRegNums null; OWNERSHIP.tsv gives
// `Box<[i32]>` (non-null), so the sentinel holds an empty box. Java reads argsRegNums only after
// notNeeded() is false, so the empty box is never observed (see guide_gaps).
// `MethodInlineAttr` holds an `InsnTree` (InsnNode attribute storage contains `Shared<dyn ..>`),
// so it is not `Sync`: the single instance lives in a `thread_local!` with an accessor
// (PORTING.md rule 16).
thread_local! {
	static INLINE_NOT_NEEDED: AttrRef<MethodInlineAttr> = Shared::new(MethodInlineAttr::new(None, Box::default()));
}

/// Accessor for the Java constant `MethodInlineAttr.INLINE_NOT_NEEDED` (identity preserved).
fn inline_not_needed_const() -> AttrRef<MethodInlineAttr> {
	INLINE_NOT_NEEDED.with(|a| a.clone())
}

/// Java `public class MethodInlineAttr extends PinnedAttribute`.
///
/// Stored as `AttrRef<MethodInlineAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv (both `final`):
/// - `insn: InsnNode` (null check) -> `Option<InsnTree>` (detached, owned copy).
/// - `argsRegNums: int[]` -> `Box<[i32]>`.
pub struct MethodInlineAttr {
	insn: Option<InsnTree>,
	/// Store method arguments register numbers to allow remap registers
	args_regs_nums: Box<[i32]>,
}

crate::java_object!(MethodInlineAttr, "jadx.core.dex.attributes.nodes.MethodInlineAttr");

impl MethodInlineAttr {
	/// Java `public static MethodInlineAttr markForInline(MethodNode mth, InsnNode replaceInsn)`.
	pub fn mark_for_inline(cx: &mut Ctx<'_>, mth: MethodId, replace_insn: InsnId) -> AttrRef<MethodInlineAttr> {
		// Java: Objects.requireNonNull(replaceInsn). `InsnId` is non-null by type.
		// `replace_insn` is an id in `mth`'s body, read through `cx` (copy_from below), so `cx` must
		// be scoped to `mth` (Java holds the InsnNode reference directly).
		debug_assert_eq!(cx.mth, Some(mth));
		let all_arg_regs: Vec<ArgId> = MethodNode::get_all_arg_regs(cx, mth).into_owned();
		let args_count = all_arg_regs.len();
		let mut reg_nums: Vec<i32> = vec![0; args_count];
		for i in 0..args_count {
			let reg: ArgId = all_arg_regs[i];
			reg_nums[i] = RegisterArg::get_reg_num(cx, reg);
		}
		// JAVA: `new MethodInlineAttr(replaceInsn, regNums)` stores the insn reference -> owned
		// detached copy (ir/insn_tree.rs: "Java site that stores the insn ... markForInline").
		let inl_insn: InsnTree = InsnTree::copy_from(cx, replace_insn);
		let mia: AttrRef<MethodInlineAttr> = AttrRef::new(MethodInlineAttr::new(Some(inl_insn), reg_nums.into_boxed_slice()));
		cx.root.arenas.methods[mth].add_attr_i_jadx_attribute(mia.clone().upcast(|a| a as _));
		MethodNode::add_debug_comment(cx.root, mth, JStr::from("Marked for inline"));
		mia
	}

	/// Java `public static MethodInlineAttr inlineNotNeeded(MethodNode mth)`.
	pub fn inline_not_needed(root: &mut RootNode, mth: MethodId) -> AttrRef<MethodInlineAttr> {
		let inline_not_needed: AttrRef<MethodInlineAttr> = inline_not_needed_const();
		root.arenas.methods[mth].add_attr_i_jadx_attribute(inline_not_needed.clone().upcast(|a| a as _));
		inline_not_needed
	}

	/// Java `private MethodInlineAttr(InsnNode insn, int[] argsRegNums)`. Single constructor, so the
	/// name is `new`.
	fn new(insn: Option<InsnTree>, args_regs_nums: Box<[i32]>) -> MethodInlineAttr {
		MethodInlineAttr {
			insn,
			args_regs_nums,
		}
	}

	/// Java `public boolean notNeeded()`: `return insn == null;`.
	pub fn not_needed(&self) -> bool {
		self.insn.is_none()
	}

	/// Java `public InsnNode getInsn()`. `None` is Java's `null` (notNeeded).
	pub fn get_insn(&self) -> Option<&InsnTree> {
		self.insn.as_ref()
	}

	/// No Java counterpart: Java's `insn` field is final but the `InsnNode` it references is
	/// mutable and partly shared with inlined copies (`TernaryInsn.copy()` shares its condition).
	/// `InlineMethods` replaces the owned tree to reflect such a mutation.
	pub fn replace_insn_tree(&mut self, tree: InsnTree) {
		self.insn = Some(tree);
	}

	/// Java `public int[] getArgsRegNums()`.
	pub fn get_args_regs_nums(&self) -> &[i32] {
		&self.args_regs_nums
	}

	/// Java `public AType<MethodInlineAttr> getAttrType()`: `return AType.METHOD_INLINE;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		a_type::METHOD_INLINE.clone()
	}

	/// Java `public String toString()`:
	/// `"INLINE_NOT_NEEDED"` or `"INLINE: " + insn`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let Some(insn) = &self.insn else {
			return JStr::from("INLINE_NOT_NEEDED");
		};
		let mut sb = JStrBuilder::new();
		sb.append_str("INLINE: ");
		// JAVA: insn (InsnNode.toString) -> InsnTree::to_jstring (DIVERGENCES.md "InsnTree debug_string")
		sb.append(&insn.to_jstring(&*cx.root));
		sb.build()
	}
}

impl IJadxAttribute for MethodInlineAttr {
	/// Java `@Override public AType<MethodInlineAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		MethodInlineAttr::get_attr_type(self)
	}

	/// Inherited `public final boolean keepLoaded()` (PinnedAttribute.java:5-7): the single body
	/// lives in `PinnedAttribute::keep_loaded`.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	// IJadxAttribute.java:17-19 toAttrString() -> toString(): core attributes never implement the
	// cx-free `to_attr_string` (PORTING.md 17a); the text lives in `Attr::to_attr_string_cx` below.
}

/// Core attribute view (`ir/context.rs` `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for MethodInlineAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		#[allow(unused_imports)]
		use crate::ir::sweep::Trace;
		self.insn.trace(m);
	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
