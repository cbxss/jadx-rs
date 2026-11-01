// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/MethodInlineAttr.java

use std::sync::LazyLock;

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
// and ownership"). crate::ir does not define/export InsnTree yet; same situation as
// FieldInitInsnAttr. Do not store a body InsnId here: it would go stale when the method unloads.
use crate::ir::{ArgId, AttrRef, InsnId, InsnTree, MethodId, Shared};
use crate::java::util::JList;
use crate::java::{JStr, JStrBuilder};

/// Java `private static final MethodInlineAttr INLINE_NOT_NEEDED = new MethodInlineAttr(null, null);`
///
/// One shared object (Java `==` identity): `inlineNotNeeded` adds this same handle to every method
/// that needs no inlining.
// JAVA: `new MethodInlineAttr(null, null)` leaves argsRegNums null; OWNERSHIP.tsv gives
// `Box<[i32]>` (non-null), so the sentinel holds an empty box. Java reads argsRegNums only after
// notNeeded() is false, so the empty box is never observed (see guide_gaps).
static INLINE_NOT_NEEDED: LazyLock<AttrRef<MethodInlineAttr>> = LazyLock::new(|| {
	Shared::new(MethodInlineAttr::new(None, Box::default()))
});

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

impl MethodInlineAttr {
	/// Java `public static MethodInlineAttr markForInline(MethodNode mth, InsnNode replaceInsn)`.
	pub fn mark_for_inline(cx: &mut Ctx<'_>, mth: MethodId, replace_insn: InsnId) -> AttrRef<MethodInlineAttr> {
		// Java: Objects.requireNonNull(replaceInsn). `InsnId` is non-null by type.
		let all_arg_regs: JList<ArgId> = MethodNode::get_all_arg_regs(cx, mth);
		let args_count = all_arg_regs.len();
		let mut reg_nums: Vec<i32> = vec![0; args_count];
		for i in 0..args_count {
			let reg: ArgId = all_arg_regs[i];
			reg_nums[i] = RegisterArg::get_reg_num(cx, reg);
		}
		let inl_insn: InsnTree = todo!(
			"MethodInlineAttr.java:25: copy the body InsnNode `replaceInsn` into the owned detached InsnTree (OWNERSHIP.tsv MethodInlineAttr.insn; copy_into(&InsnTree, &mut MethodBody)); crate::ir has no InsnTree type or InsnId->InsnTree copy API yet"
		);
		let mia: AttrRef<MethodInlineAttr> = AttrRef::new(MethodInlineAttr::new(Some(inl_insn), reg_nums.into_boxed_slice()));
		cx.root.arenas.methods[mth].add_attr_i_jadx_attribute(mia.clone().upcast(|a| a as _));
		// Java: mth.addDebugComment(...) is NotificationAttrNode.addDebugComment (public).
		cx.root.arenas.methods[mth].add_debug_comment(JStr::from("Marked for inline"));
		mia
	}

	/// Java `public static MethodInlineAttr inlineNotNeeded(MethodNode mth)`.
	pub fn inline_not_needed(root: &mut RootNode, mth: MethodId) -> AttrRef<MethodInlineAttr> {
		root.arenas.methods[mth].add_attr_i_jadx_attribute(INLINE_NOT_NEEDED.clone().upcast(|a| a as _));
		INLINE_NOT_NEEDED.clone()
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

	/// Java `public int[] getArgsRegNums()`.
	pub fn get_args_regs_nums(&self) -> &[i32] {
		&self.args_regs_nums
	}

	/// Java `public AType<MethodInlineAttr> getAttrType()`: `return AType.METHOD_INLINE;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::METHOD_INLINE
	}

	/// Java `public String toString()`:
	/// `"INLINE_NOT_NEEDED"` or `"INLINE: " + insn`.
	pub fn to_jstring(&self, _cx: &Ctx<'_>) -> JStr {
		if self.not_needed() {
			return JStr::from("INLINE_NOT_NEEDED");
		}
		let mut sb = JStrBuilder::new();
		sb.append_str("INLINE: ");
		let insn_str: JStr = todo!(
			"MethodInlineAttr.java:70: InsnNode.toString() on the detached insn (self.insn, non-null here) needs the owned-tree rendering API (InsnNode.toString = baseString + attributesString, which needs cx); not defined yet for crate::ir::InsnTree"
		);
		sb.append(&insn_str);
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

	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to MethodInlineAttr.toString()
	/// (MethodInlineAttr.java:66-71), which needs cx to render the InsnTree. The input-API trait is
	/// cx-free, so core rendering goes through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (MethodInlineAttr.java:66-71), which needs cx to render the InsnTree; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (`ir/context.rs` `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for MethodInlineAttr {
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
