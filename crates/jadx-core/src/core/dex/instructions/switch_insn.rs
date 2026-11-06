// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/SwitchInsn.java

//! Java `public class SwitchInsn extends TargetInsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `SwitchInsn` is the `InsnNodeKind::SwitchInsn(SwitchInsn)`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! fields; the inherited `TargetInsnNode` / `InsnNode` / `LineAttrNode` / `AttrNode` state stays in
//! `InsnNode`. The overrides (`initBlocks`, `replaceTargetBlock`, `isSame`, `copy`, `toString`) are
//! matched on the kind by the base files and delegate to the associated functions below.
//!
//! `modifiedKeys` is a Java `Object[]` (OWNERSHIP.tsv override): the stored types are
//! `Integer`, `IFieldInfoRef` (ModVisitor, FixSwitchOverEnum) and `String` (SwitchOverStringVisitor),
//! plus the `SwitchRegion.DEFAULT_CASE_KEY` sentinel when the same values flow into
//! `SwitchRegion.CaseInfo.keys`; they form the `SwitchKey` enum defined here.

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::switch_data::SwitchData;
use crate::core::dex::instructions::target_insn_node::TargetInsnNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::block_utils::get_block_by_offset;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};
use crate::jthrow;

/// Values held in Java's `Object[] modifiedKeys` / returned by `Object getKey(int)`
/// (OWNERSHIP.tsv `SwitchInsn.modifiedKeys`: `Int(i32)|Field(FieldInfoRef)|Str(JStr)|Default`).
#[derive(Clone)]
pub enum SwitchKey {
	/// boxed `Integer` (original switch key)
	Int(i32),
	/// `IFieldInfoRef` (enum / constant field replacing the literal key)
	Field(FieldInfoRef),
	/// `String` (switch over string)
	Str(JStr),
	/// `SwitchRegion.DEFAULT_CASE_KEY` sentinel (`new Object()`, compared by identity)
	Default,
}

/// Subclass fields of the `InsnNodeKind::SwitchInsn` arena object.
pub struct SwitchInsn {
	/// Java `private final int dataTarget;`
	data_target: i32,
	/// Java `private final boolean packed;` type of switch insn, if true can contain filler keys
	packed: bool,
	/// Java `@Nullable private SwitchData switchData;`
	switch_data: Option<InsnId>,
	/// Java `private int def;` next instruction
	def: i32,
	/// Java `private Object[] modifiedKeys;`
	modified_keys: Option<Box<[SwitchKey]>>,
	/// Java `private BlockNode[] targetBlocks;`
	target_blocks: Option<Box<[BlockId]>>,
	/// Java `private BlockNode defTargetBlock;`
	def_target_block: Option<BlockId>,
}

impl SwitchInsn {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a SwitchInsn {
		match &cx.body().insns[this].kind {
			InsnNodeKind::SwitchInsn(s) => s,
			_ => panic!("ClassCastException: InsnNode cannot be cast to SwitchInsn"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a SwitchInsn {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::SwitchInsn(s) => s,
			_ => panic!("ClassCastException: InsnNode cannot be cast to SwitchInsn"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut SwitchInsn {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::SwitchInsn(s) => s,
			_ => panic!("ClassCastException: InsnNode cannot be cast to SwitchInsn"),
		}
	}

	/// Java `public SwitchInsn(InsnArg arg, int dataTarget, boolean packed)`:
	/// `super(InsnType.SWITCH, 1); addArg(arg); this.dataTarget = dataTarget; this.packed = packed;`
	pub fn new(cx: &mut Ctx<'_>, arg: ArgId, data_target: i32, packed: bool) -> InsnId {
		let node = TargetInsnNode::new_kind(
			InsnNodeKind::SwitchInsn(Box::new(SwitchInsn {
				data_target,
				packed,
				switch_data: None,
				def: 0,
				modified_keys: None,
				target_blocks: None,
				def_target_block: None,
			})),
			InsnType::SWITCH,
			1,
		);
		let id = cx.body_mut().insns.alloc(node);
		InsnNode::add_arg(cx, id, arg);
		id
	}

	/// Java `public boolean needData()`.
	pub fn need_data(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).switch_data.is_none()
	}

	/// Java `public void attachSwitchData(SwitchData data, int def)`.
	pub fn attach_switch_data(cx: &mut Ctx<'_>, this: InsnId, data: InsnId, def: i32) {
		let d = Self::data_mut(cx, this);
		d.switch_data = Some(data);
		d.def = def;
	}

	/// Java `@Override public void initBlocks(BlockNode curBlock)`.
	pub fn init_blocks(cx: &mut Ctx<'_>, this: InsnId, cur_block: BlockId) {
		let switch_data = match Self::data(cx, this).switch_data {
			None => jthrow!(JADX_RUNTIME_EXCEPTION, "Switch data not yet attached"),
			Some(sd) => sd,
		};
		let successors = BlockNode::get_successors(cx, cur_block);
		let targets = SwitchData::get_targets(cx, switch_data);
		let len = targets.len();
		let mut target_blocks: Vec<BlockId> = Vec::with_capacity(len);
		for i in 0..len {
			target_blocks.push(get_block_by_offset(cx, targets[i], successors));
		}
		let def = Self::data(cx, this).def;
		// Java assigns `targetBlocks` before resolving `defTargetBlock`; if the latter throws,
		// `targetBlocks` stays set.
		let target_blocks = target_blocks.into_boxed_slice();
		Self::data_mut(cx, this).target_blocks = Some(target_blocks);
		let successors = BlockNode::get_successors(cx, cur_block);
		let def_target_block = get_block_by_offset(cx, def, successors);
		Self::data_mut(cx, this).def_target_block = Some(def_target_block);
	}

	/// Java `@Override public boolean replaceTargetBlock(BlockNode origin, BlockNode replace)`.
	pub fn replace_target_block(cx: &mut Ctx<'_>, this: InsnId, origin: BlockId, replace: BlockId) -> bool {
		let d = Self::data_mut(cx, this);
		let target_blocks = match &mut d.target_blocks {
			None => return false,
			Some(tb) => tb,
		};
		let mut count = 0i32;
		let len = target_blocks.len();
		for i in 0..len {
			if target_blocks[i] == origin {
				target_blocks[i] = replace;
				count = count.wrapping_add(1);
			}
		}
		if d.def_target_block == Some(origin) {
			d.def_target_block = Some(replace);
			count = count.wrapping_add(1);
		}
		count > 0
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(cx.body().insns[obj].kind, InsnNodeKind::SwitchInsn(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		let me = Self::data(cx, this);
		let other = Self::data(cx, obj);
		me.data_target == other.data_target && me.packed == other.packed
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::SwitchInsn(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let me = Self::data_of(cx, this_mth, this);
		let other = Self::data_of(cx, other_mth, obj);
		me.data_target == other.data_target && me.packed == other.packed
	}

	/// Java `@Override public InsnNode copy()`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let arg0 = InsnNode::get_arg(cx, this, 0);
		let (data_target, packed) = {
			let d = Self::data(cx, this);
			(d.data_target, d.packed)
		};
		let copy = Self::new(cx, arg0, data_target, packed);
		let (switch_data, def, target_blocks, def_target_block) = {
			let d = Self::data(cx, this);
			// JAVA: `copy.targetBlocks = targetBlocks` aliases the array; here it is a copy
			// (OWNERSHIP.tsv `Option<Box<[BlockId]>>`), see guide_gaps.
			(d.switch_data, d.def, d.target_blocks.clone(), d.def_target_block)
		};
		{
			let c = Self::data_mut(cx, copy);
			c.switch_data = switch_data;
			c.def = def;
			c.target_blocks = target_blocks;
			c.def_target_block = def_target_block;
		}
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		let d = Self::data(cx, this);
		match d.switch_data {
			None => {
				sb.append_str("no payload");
			}
			Some(switch_data) => {
				let size = SwitchData::get_size(cx, switch_data);
				let keys = SwitchData::get_keys(cx, switch_data);
				if let Some(target_blocks) = &d.target_blocks {
					for i in 0..size {
						let i = i as usize;
						sb.append_char(b'\n' as u16);
						sb.append_str(" case ");
						sb.append_str(&keys[i].to_string());
						sb.append_str(": goto ");
						sb.append(&BlockNode::to_jstring(cx, target_blocks[i]));
					}
					if d.def != -1 {
						sb.append_char(b'\n' as u16);
						sb.append_str(" default: goto ");
						match d.def_target_block {
							Some(b) => {
								sb.append(&BlockNode::to_jstring(cx, b));
							}
							None => {
								sb.append_str("null");
							}
						}
					}
				} else {
					let targets = SwitchData::get_targets(cx, switch_data);
					for i in 0..size {
						let i = i as usize;
						sb.append_char(b'\n' as u16);
						sb.append_str(" case ");
						sb.append_str(&keys[i].to_string());
						sb.append_str(": goto ");
						sb.append(&insn_utils::format_offset(targets[i]));
					}
					if d.def != -1 {
						sb.append_char(b'\n' as u16);
						sb.append_str(" default: goto ");
						sb.append(&insn_utils::format_offset(d.def));
					}
				}
			}
		}
		InsnNode::append_attributes(cx, this, &mut sb);
		sb.build()
	}

	/// Java `public int getDataTarget()`.
	pub fn get_data_target(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).data_target
	}

	/// Java `public boolean isPacked()`.
	pub fn is_packed(cx: &Ctx<'_>, this: InsnId) -> bool {
		Self::data(cx, this).packed
	}

	/// Java `public int getDefaultCaseOffset()`.
	pub fn get_default_case_offset(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).def
	}

	/// Java `@NotNull private SwitchData getSwitchData()`.
	fn get_switch_data(cx: &Ctx<'_>, this: InsnId) -> InsnId {
		match Self::data(cx, this).switch_data {
			None => jthrow!(JADX_RUNTIME_EXCEPTION, "Switch data not yet attached"),
			Some(sd) => sd,
		}
	}

	/// Java `public int[] getTargets()`: the `SwitchData` internal array (live view).
	pub fn get_targets<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a [i32] {
		let sd = Self::get_switch_data(cx, this);
		SwitchData::get_targets(cx, sd)
	}

	/// Java `public int[] getKeys()`: the `SwitchData` internal array (live view).
	pub fn get_keys<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a [i32] {
		let sd = Self::get_switch_data(cx, this);
		SwitchData::get_keys(cx, sd)
	}

	/// Java `public Object getKey(int i)`.
	pub fn get_key(cx: &Ctx<'_>, this: InsnId, i: i32) -> SwitchKey {
		if let Some(modified_keys) = &Self::data(cx, this).modified_keys {
			return modified_keys[i as usize].clone();
		}
		let sd = Self::get_switch_data(cx, this);
		SwitchKey::Int(SwitchData::get_keys(cx, sd)[i as usize])
	}

	/// Java `public void modifyKey(int i, Object newKey)`.
	pub fn modify_key(cx: &mut Ctx<'_>, this: InsnId, i: i32, new_key: SwitchKey) {
		if Self::data(cx, this).modified_keys.is_none() {
			let keys = Self::get_keys(cx, this);
			let case_count = keys.len();
			let mut new_keys: Vec<SwitchKey> = Vec::with_capacity(case_count);
			for j in 0..case_count {
				new_keys.push(SwitchKey::Int(keys[j]));
			}
			Self::data_mut(cx, this).modified_keys = Some(new_keys.into_boxed_slice());
		}
		Self::data_mut(cx, this).modified_keys.as_mut().expect("NPE: modifiedKeys")[i as usize] = new_key;
	}

	/// Java `public BlockNode[] getTargetBlocks()` (null before `initBlocks`).
	pub fn get_target_blocks<'a>(cx: &'a Ctx<'_>, this: InsnId) -> Option<&'a [BlockId]> {
		Self::data(cx, this).target_blocks.as_deref()
	}

	/// Java `public BlockNode getDefTargetBlock()` (null before `initBlocks`).
	pub fn get_def_target_block(cx: &Ctx<'_>, this: InsnId) -> Option<BlockId> {
		Self::data(cx, this).def_target_block
	}
}

/// `switchData` references a separate `SwitchData` insn of the body and `targetBlocks` /
/// `defTargetBlock` reference body blocks (none owned by this insn), so they are kept as-is and
/// reported as body references.
impl crate::ir::insn_tree::DetachedCopy for SwitchInsn {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		if self.switch_data.is_some() {
			m.body_ref("SwitchInsn.switchData");
		}
		if self.target_blocks.is_some() {
			m.body_ref("SwitchInsn.targetBlocks");
		}
		if self.def_target_block.is_some() {
			m.body_ref("SwitchInsn.defTargetBlock");
		}
		SwitchInsn {
			data_target: self.data_target,
			packed: self.packed,
			switch_data: self.switch_data,
			def: self.def,
			modified_keys: self.modified_keys.clone(),
			target_blocks: self.target_blocks.clone(),
			def_target_block: self.def_target_block,
		}
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for SwitchInsn {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.switch_data.trace(m);
		self.target_blocks.trace(m);
		self.def_target_block.trace(m);
	}
}
