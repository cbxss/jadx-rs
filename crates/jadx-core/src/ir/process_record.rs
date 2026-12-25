//! Not Java: what processing a class left on the root for other classes to read, so that a class
//! that was already generated is not processed a second time.
//!
//! Java unloads a class after its code is generated. When a later class depends on it, Java loads
//! it again and runs every pass on it again (about a third of the time spent decompiling an app).
//! In a batch save its own code is never generated again, so the second run matters only through
//! what other classes read from it afterwards:
//! - method bodies: only by the readers that the keep rules of `ir/body_drop.rs` cover. A class
//!   with a method that one of these rules keeps is still processed again;
//! - attributes that survive an unload (`keepLoaded`), access flags, types and usage lists: left by
//!   the first run, which the second one repeats;
//! - `ENUM_CLASS` / `ENUM_MAP` (`FixSwitchOverEnum`): a class with one is still processed again;
//! - the flags `CLASS_FLAGS`, `METHOD_FLAGS` and `FIELD_FLAGS`: an unload clears them and the passes
//!   set them again. Only those that a pass set are recorded. The ones that the pre-decompile passes
//!   set (e.g. `METHOD_CANDIDATE_FOR_INLINE`, or `DONT_GENERATE` of an anonymous class) stay cleared
//!   after an unload in Java too;
//! - method and field aliases. Two classes can rename the same method (`MethodNode.rename` renames
//!   all related methods), so the last run wins, and the renames are repeated in order. A class that
//!   renamed a class or package is still processed again;
//! - the counts of errors and warnings.
//!
//! Used only while `RootNode::is_drop_completed_bodies` (the CLI batch save).
//! `JADX_REPROCESS=1` turns it off, to compare the output of both ways.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, FieldId, FieldInfoId, MethodId, MethodInfoId};
use crate::java::JStr;

/// Flags that a pass sets on a class (or its members) and that another class reads.
const CLASS_FLAGS: [AFlag; 2] = [AFlag::DONT_GENERATE, AFlag::CONVERTED_ENUM];
const METHOD_FLAGS: [AFlag; 3] = [AFlag::DONT_GENERATE, AFlag::SKIP_FIRST_ARG, AFlag::NO_SKIP_ARGS];
const FIELD_FLAGS: [AFlag; 1] = [AFlag::DONT_GENERATE];

/// Whether the second run is replaced by the record.
pub fn enabled() -> bool {
	static ENABLED: OnceLock<bool> = OnceLock::new();
	*ENABLED.get_or_init(|| std::env::var_os("JADX_REPROCESS").is_none_or(|v| v != "1"))
}

/// The recorded flags of a top-level class, its inner classes and their members.
#[derive(Default, PartialEq, Debug)]
pub struct NodeFlags {
	classes: Vec<(ClassId, AFlag)>,
	methods: Vec<(MethodId, AFlag)>,
	fields: Vec<(FieldId, AFlag)>,
}

impl NodeFlags {
	pub fn read(root: &RootNode, top: ClassId) -> NodeFlags {
		let mut r = NodeFlags::default();
		for c in with_inner_classes(root, top) {
			let node = &root.arenas.classes[c];
			r.classes.extend(CLASS_FLAGS.iter().filter(|&&f| node.contains_a_flag(f)).map(|&f| (c, f)));
			for &m in ClassNode::get_methods(root, c) {
				let node = &root.arenas.methods[m];
				r.methods.extend(METHOD_FLAGS.iter().filter(|&&f| node.contains_a_flag(f)).map(|&f| (m, f)));
			}
			for &fld in ClassNode::get_fields(root, c) {
				let node = &root.arenas.fields[fld];
				r.fields.extend(FIELD_FLAGS.iter().filter(|&&f| node.contains_a_flag(f)).map(|&f| (fld, f)));
			}
		}
		r
	}

	/// The flags of `self` that `before` does not have.
	fn added_since(mut self, before: &NodeFlags) -> NodeFlags {
		self.classes.retain(|x| !before.classes.contains(x));
		self.methods.retain(|x| !before.methods.contains(x));
		self.fields.retain(|x| !before.fields.contains(x));
		self
	}

	fn apply(&self, root: &mut RootNode) {
		for &(c, f) in &self.classes {
			root.arenas.classes[c].add_a_flag(f);
		}
		for &(m, f) in &self.methods {
			root.arenas.methods[m].add_a_flag(f);
		}
		for &(fld, f) in &self.fields {
			root.arenas.fields[fld].add_a_flag(f);
		}
	}
}

/// `top` and all classes inside it.
pub fn with_inner_classes(root: &RootNode, top: ClassId) -> Vec<ClassId> {
	let mut classes = vec![top];
	let mut k = 0;
	while k < classes.len() {
		classes.extend_from_slice(ClassNode::get_inner_classes(root, classes[k]));
		k += 1;
	}
	classes
}

enum AliasWrite {
	Method(MethodInfoId, Option<JStr>),
	Field(FieldInfoId, Option<JStr>),
}

/// What one run of the passes on a top-level class did.
#[derive(Default)]
struct ProcessRecord {
	flags: NodeFlags,
	aliases: Vec<AliasWrite>,
	errors: i32,
	warns: i32,
	/// The run changed the alias of a class.
	class_renamed: bool,
	/// This record is all that other classes need of the class (`set_replaceable`).
	replaceable: bool,
}

/// The records of a `RootNode`.
#[derive(Default)]
pub struct ProcessRecords {
	/// The runs on the stack, innermost last: a pass can process another class.
	open: Vec<(ClassId, NodeFlags, ProcessRecord)>,
	done: HashMap<ClassId, ProcessRecord>,
}

impl ProcessRecords {
	pub fn clear(&mut self) {
		self.open.clear();
		self.done.clear();
	}

	pub fn on_method_alias(&mut self, id: MethodInfoId, alias: &Option<JStr>) {
		if let Some((_, _, r)) = self.open.last_mut() {
			r.aliases.push(AliasWrite::Method(id, alias.clone()));
		}
	}

	pub fn on_field_alias(&mut self, id: FieldInfoId, alias: &Option<JStr>) {
		if let Some((_, _, r)) = self.open.last_mut() {
			r.aliases.push(AliasWrite::Field(id, alias.clone()));
		}
	}

	pub fn on_class_alias(&mut self) {
		if let Some((_, _, r)) = self.open.last_mut() {
			r.class_renamed = true;
		}
	}

	pub fn on_error(&mut self) {
		if let Some((_, _, r)) = self.open.last_mut() {
			r.errors += 1;
		}
	}

	pub fn on_warning(&mut self) {
		if let Some((_, _, r)) = self.open.last_mut() {
			r.warns += 1;
		}
	}
}

/// Start the record of a run on `cls` (before the class is loaded, which can report errors).
/// Every `begin` needs an `end` or a `discard`.
pub fn begin(root: &mut RootNode, cls: ClassId) {
	let before = NodeFlags::read(root, cls);
	root.process_records.open.push((cls, before, ProcessRecord::default()));
}

/// The passes ran to the end.
pub fn end(root: &mut RootNode, cls: ClassId) {
	let (open_cls, before, mut r) = root.process_records.open.pop().expect("process record");
	debug_assert_eq!(open_cls, cls);
	r.flags = NodeFlags::read(root, cls).added_since(&before);
	root.process_records.done.insert(cls, r);
}

/// The run failed.
pub fn discard(root: &mut RootNode, cls: ClassId) {
	let (open_cls, _, _) = root.process_records.open.pop().expect("process record");
	debug_assert_eq!(open_cls, cls);
	root.process_records.done.remove(&cls);
}

/// `cls` is about to be generated and unloaded: record whether nothing but the record will be
/// needed of it.
pub fn set_replaceable(root: &mut RootNode, cls: ClassId, replaceable: bool) {
	if let Some(r) = root.process_records.done.get_mut(&cls) {
		r.replaceable = replaceable && !r.class_renamed;
	}
}

/// Bring the root to the state after another run on `cls` without running it. False when the
/// class has to be processed.
pub fn replay(root: &mut RootNode, cls: ClassId) -> bool {
	if !root.process_records.done.get(&cls).is_some_and(|r| r.replaceable) {
		return false;
	}
	// The class stays `PROCESS_COMPLETE` from now on, so its record is not needed again.
	let r = root.process_records.done.remove(&cls).expect("checked above");
	r.flags.apply(root);
	for w in r.aliases {
		match w {
			AliasWrite::Method(id, alias) => MethodInfo::set_alias(root, id, alias),
			AliasWrite::Field(id, alias) => FieldInfo::set_alias(root, id, alias),
		}
	}
	root.get_errors_counter_mut().add_counts(r.errors, r.warns);
	true
}
