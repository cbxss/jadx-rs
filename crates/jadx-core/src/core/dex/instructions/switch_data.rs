// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/SwitchData.java

//! Java `public class SwitchData extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `SwitchData` is the `InsnNodeKind::SwitchData` kind of
//! the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass fields;
//! the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`. The base
//! `InsnNode.toString()` override is matched on the kind by the base file and delegates to
//! `SwitchData::to_jstring`.

use jadx_input_api::api::plugins::input::insns::custom::i_switch_payload::ISwitchPayload;

use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::InsnId;
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::SwitchData` arena object.
pub struct SwitchData {
	/// Java `private final int size;`
	size: i32,
	/// Java `private final int[] keys;` (OWNERSHIP.tsv: `Box<[i32]>`).
	keys: Box<[i32]>,
	/// Java `private final int[] targets;` (OWNERSHIP.tsv: `Box<[i32]>`). Mutated by `fix_targets`.
	targets: Box<[i32]>,
}

impl SwitchData {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a SwitchData {
		match &cx.body().insns[this].kind {
			InsnNodeKind::SwitchData(s) => s,
			_ => panic!("ClassCastException: InsnNode cannot be cast to SwitchData"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut SwitchData {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::SwitchData(s) => s,
			_ => panic!("ClassCastException: InsnNode cannot be cast to SwitchData"),
		}
	}

	/// Java `public SwitchData(ISwitchPayload payload)`:
	/// `super(InsnType.SWITCH_DATA, 0)`, then `size`, `keys` and `targets` from the payload.
	/// The payload's getters return its internal arrays; the Java field aliases them, and this
	/// port takes an owned copy (see the `ISwitchPayload` trait doc: the copy is what
	/// `fixTargets` mutates).
	pub fn new(cx: &mut Ctx<'_>, payload: &dyn ISwitchPayload) -> InsnId {
		let size = payload.get_size();
		let keys: Box<[i32]> = payload.get_keys().to_vec().into_boxed_slice();
		let targets: Box<[i32]> = payload.get_targets().to_vec().into_boxed_slice();
		let node = InsnNode::new_kind(
			InsnNodeKind::SwitchData(Box::new(SwitchData { size, keys, targets })),
			InsnType::SWITCH_DATA,
			0,
		);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public void fixTargets(int switchOffset)`:
	/// `targets[i] += switchOffset` for `i < size`.
	pub fn fix_targets(cx: &mut Ctx<'_>, this: InsnId, switch_offset: i32) {
		let d = Self::data_mut(cx, this);
		let size = d.size;
		for i in 0..size {
			let t = &mut d.targets[i as usize];
			*t = t.wrapping_add(switch_offset);
		}
	}

	/// Java `public int getSize()`.
	pub fn get_size(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).size
	}

	/// Java `public int[] getKeys()`: the internal array (live view).
	pub fn get_keys<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a [i32] {
		&Self::data(cx, this).keys[..]
	}

	/// Java `public int[] getTargets()`: the internal array (live view).
	pub fn get_targets<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a [i32] {
		&Self::data(cx, this).targets[..]
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let d = Self::data(cx, this);
		let mut sb = JStrBuilder::new();
		sb.append_str("switch-data {");
		for i in 0..d.size {
			let i = i as usize;
			sb.append_str(&d.keys[i].to_string());
			sb.append_str("->");
			sb.append(&insn_utils::format_offset(d.targets[i]));
			sb.append_str(", ");
		}
		sb.append_char(b'}' as u16);
		InsnNode::append_attributes(cx, this, &mut sb);
		sb.build()
	}
}

/// Detached copy of the subclass fields (Java `InsnNode.copy()` path for `SwitchData`, which
/// has no `copy()` override; the base `InsnNode` copy carries the kind-specific state).
impl crate::ir::insn_tree::DetachedCopy for SwitchData {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		SwitchData { size: self.size, keys: self.keys.clone(), targets: self.targets.clone() }
	}
}
