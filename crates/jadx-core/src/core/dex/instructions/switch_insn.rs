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
	/// Java `private Object[] modifiedKeys;`. An element is null when `FixSwitchOverEnum` stores a
	/// null replacement (`modifyKey(i, null)`, duplicate ordinal keys in a malformed switch).
	modified_keys: Option<Box<[Option<SwitchKey>]>>,
	/// Java `private BlockNode[] targetBlocks;`. An element is null when `initBlocks` threw while
	/// resolving the targets: Java assigns the array before the loop, so it stays set with the
	/// unresolved slots null.
	target_blocks: Option<Box<[Option<BlockId>]>>,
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
		// JAVA: `successors` is the block's live list; nothing here modifies it, so a snapshot
		// taken in Java's evaluation order reads the same.
		let successors: Vec<BlockId> = BlockNode::get_successors(cx, cur_block).to_vec();
		let targets = SwitchData::get_targets(cx, switch_data);
		let targets: Vec<i32> = targets.to_vec();
		let len = targets.len();
		// JAVA: `targetBlocks = new BlockNode[len]` before the loop: if `getBlockByOffset` throws
		// for a target (or for `def` below), the array stays set with the unresolved slots null.
		Self::data_mut(cx, this).target_blocks = Some(vec![None; len].into_boxed_slice());
		for i in 0..len {
			let block = get_block_by_offset(cx, targets[i], &successors);
			Self::data_mut(cx, this).target_blocks.as_mut().expect("set above")[i] = Some(block);
		}
		let def = Self::data(cx, this).def;
		let def_target_block = get_block_by_offset(cx, def, &successors);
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
			if target_blocks[i] == Some(origin) {
				target_blocks[i] = Some(replace);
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
			// (OWNERSHIP.tsv `Option<Box<[Option<BlockId>]>>`), see guide_gaps.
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
						// JAVA: StringBuilder.append(Object) prints "null" for an unresolved slot
						match target_blocks[i] {
							Some(b) => {
								sb.append(&BlockNode::to_jstring(cx, b));
							}
							None => {
								sb.append_str("null");
							}
						}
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

	/// Java `public Object getKey(int i)`. `None` is a null element of `modifiedKeys`.
	pub fn get_key(cx: &Ctx<'_>, this: InsnId, i: i32) -> Option<SwitchKey> {
		if let Some(modified_keys) = &Self::data(cx, this).modified_keys {
			return modified_keys[i as usize].clone();
		}
		let sd = Self::get_switch_data(cx, this);
		Some(SwitchKey::Int(SwitchData::get_keys(cx, sd)[i as usize]))
	}

	/// Java `public void modifyKey(int i, Object newKey)`. `new_key` is nullable.
	pub fn modify_key(cx: &mut Ctx<'_>, this: InsnId, i: i32, new_key: Option<SwitchKey>) {
		if Self::data(cx, this).modified_keys.is_none() {
			let keys = Self::get_keys(cx, this);
			let case_count = keys.len();
			let mut new_keys: Vec<Option<SwitchKey>> = Vec::with_capacity(case_count);
			for j in 0..case_count {
				new_keys.push(Some(SwitchKey::Int(keys[j])));
			}
			Self::data_mut(cx, this).modified_keys = Some(new_keys.into_boxed_slice());
		}
		Self::data_mut(cx, this).modified_keys.as_mut().expect("NPE: modifiedKeys")[i as usize] = new_key;
	}

	/// Java `public BlockNode[] getTargetBlocks()` (null before `initBlocks`; an element is null
	/// when `initBlocks` threw before resolving it).
	pub fn get_target_blocks<'a>(cx: &'a Ctx<'_>, this: InsnId) -> Option<&'a [Option<BlockId>]> {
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

#[cfg(test)]
mod tests {
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::instructions::args::arg_type;
	use crate::core::dex::instructions::args::insn_arg;
	use crate::core::dex::nodes::root_node::RootNode;
	use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
	use crate::ir::context::{MethodBody, Unit};
	use crate::ir::{ClassId, Epoch, UnitId};
	use crate::java::exceptions::java_try;
	use jadx_input_api::api::plugins::input::insns::custom::impl_::switch_payload::SwitchPayload;

	/// Java `initBlocks` assigns `targetBlocks = new BlockNode[len]` before resolving the targets:
	/// when `getBlockByOffset` throws for the second target, the array stays set, with the
	/// first slot resolved and the rest null.
	#[test]
	#[allow(deprecated)]
	fn throwing_init_blocks_leaves_partial_target_blocks() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let m = MethodId(0);
		let mut unit = Unit::new(UnitId(0), ClassId(0));
		unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		let mut cx = Ctx::new(&mut root, &mut unit, Some(m));
		let cur = BlockNode::new(&mut cx, 0, 0, 0);
		let b10 = BlockNode::new(&mut cx, 1, 1, 0x10);
		BlockNode::get_successors_mut(&mut cx, cur).add(b10);
		let payload = SwitchPayload::new(3, Box::new([1, 2, 3]), Box::new([0x10, 0x20, 0x10]));
		let data = SwitchData::new(&mut cx, &payload);
		let arg = insn_arg::reg_int_arg_type(&mut cx, 0, Some(arg_type::INT.clone()));
		let sw = SwitchInsn::new(&mut cx, arg, 0, true);
		SwitchInsn::attach_switch_data(&mut cx, sw, data, 0x10);
		let e = java_try(|| {
			SwitchInsn::init_blocks(&mut cx, sw, cur);
			Ok(())
		})
		.unwrap_err();
		assert!(e.is_instance_of(&JADX_RUNTIME_EXCEPTION));
		assert_eq!(SwitchInsn::get_target_blocks(&cx, sw), Some(&[Some(b10), None, None][..]));
		assert_eq!(SwitchInsn::get_def_target_block(&cx, sw), None);
		// replaceTargetBlock skips the null slots
		let b30 = BlockNode::new(&mut cx, 2, 2, 0x30);
		assert!(SwitchInsn::replace_target_block(&mut cx, sw, b10, b30));
		assert_eq!(SwitchInsn::get_target_blocks(&cx, sw), Some(&[Some(b30), None, None][..]));
	}
}
