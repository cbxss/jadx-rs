// Ported from jadx-core/src/main/java/jadx/core/codegen/NameGen.java

use std::collections::HashMap;
use std::rc::Rc;

use crate::core::codegen::class_gen::ClassGen;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::attributes::nodes::loop_label_attr::LoopLabelAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::register_arg::{self, RegisterArg};
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, ClassId, CodeVarId, MethodId};
use crate::java::util::FxBuildHasher;
use crate::java::{JStr, JStrBuilder};

/// Java `Set<String> varNames = new HashSet<>()`: only used for `contains`/`add` and `addAll` into
/// another `NameGen`, never iterated into output, so a non-Java hasher keeps behavior identical.
pub(crate) type NameSet = std::collections::HashSet<JStr, FxBuildHasher>;

/// Java `varNames` is one set holding the outer `NameGen`'s names, the class names
/// (`addNamesUsedInClass`), all root package names and the names this generator adds. Here the
/// set is split by owner instead of copied: `local` holds the names this generator added,
/// `used_in_class` the static field aliases and inner class short names (one set for all methods of
/// a class, see `ClassGen::names_used_in_class`), the outer generator is borrowed (it cannot
/// change while `ClassGen` holds it, see `ClassGen::outer_name_gen`), and the root package names
/// are read from `CacheStorage` at query time (the set is never modified during codegen).
/// `contains_name` is the union; a name goes into `local` only when the union does not have it.
pub struct NameGen<'a> {
	mth: MethodId,
	fallback: bool,
	/// The part of Java `varNames` owned by this generator.
	local: NameSet,
	/// Java `addNamesUsedInClass()` without the root package names.
	used_in_class: Rc<NameSet>,
	/// Not Java: where the last search of `get_unique_var_name` for a base name and first index
	/// ended. Names are only ever added, so the indexes before it are still taken.
	next_index: HashMap<(JStr, i32), i32, FxBuildHasher>,
	/// Java `inheritUsedNames(outerNameGen)` in the constructor: the outer names, borrowed.
	outer: Option<&'a NameGen<'a>>,
}

impl<'a> NameGen<'a> {
	pub fn new(root: &RootNode, mth: MethodId, class_gen: &ClassGen<'a>) -> NameGen<'a> {
		let used_in_class = class_gen.names_used_in_class(|| {
			debug_assert!(class_gen.get_class_node() == MethodNode::get_parent_class(root, mth));
			Self::names_used_in_class(root, class_gen.get_class_node())
		});
		NameGen {
			mth,
			fallback: class_gen.is_fallback_mode(),
			local: NameSet::default(),
			used_in_class,
			next_index: HashMap::default(),
			outer: class_gen.get_outer_name_gen(),
		}
	}

	/// Java `varNames.addAll(otherNameGen.varNames)`. The root package names are the same set on
	/// both sides, so only the other generator's own names and its outer chain are added.
	pub fn inherit_used_names(&mut self, other_name_gen: &NameGen<'_>) {
		let mut other = Some(other_name_gen);
		while let Some(g) = other {
			for name in g.local.iter().chain(g.used_in_class.iter()) {
				if !self.contains_own_name(name) {
					self.local.insert(name.clone());
				}
			}
			other = g.outer;
		}
	}

	/// `varNames.contains(name)` without the root package names.
	fn contains_own_name(&self, name: &JStr) -> bool {
		let mut cur = Some(self);
		while let Some(g) = cur {
			if g.local.contains(name) || g.used_in_class.contains(name) {
				return true;
			}
			cur = g.outer;
		}
		false
	}

	/// Java `varNames.contains(name)`.
	#[inline]
	fn contains_name(&self, root: &RootNode, name: &JStr) -> bool {
		self.contains_own_name(name) || root.get_cache_storage().get_root_pkgs().contains(name)
	}

	/// Java `varNames.add(name)`.
	#[inline]
	fn add_name(&mut self, root: &RootNode, name: JStr) {
		if !self.contains_name(root, &name) {
			self.local.insert(name);
		}
	}

	/// Java `addNamesUsedInClass()`.
	fn names_used_in_class(root: &RootNode, parent_class: ClassId) -> NameSet {
		let mut names = NameSet::default();
		for &field in ClassNode::get_fields(root, parent_class) {
			if FieldNode::is_static(root, field) {
				names.insert(FieldNode::get_alias(root, field));
			}
		}
		for &inner_class in ClassNode::get_inner_classes(root, parent_class) {
			let class_info = ClassNode::get_class_info(root, inner_class);
			names.insert(ClassInfo::get_alias_short_name(root, class_info));
		}
		// add all root package names to avoid collisions with full class names
		// JAVA: varNames.addAll(mth.root().getCacheStorage().getRootPkgs()); — read in `contains_name`
		names
	}

	pub fn assign_arg(&mut self, cx: &mut Ctx<'_>, var: CodeVarId) -> JStr {
		if self.fallback {
			return Self::get_fallback_name_code_var(cx, var);
		}
		if CodeVar::is_this(cx, var) {
			return register_arg::THIS_ARG_NAME.clone();
		}
		let arg_name = self.make_arg_name(cx, var);
		let name = self.get_unique_var_name(cx.root, arg_name);
		CodeVar::set_name(cx, var, Some(name.clone()));
		name
	}

	pub fn assign_named_arg(&mut self, cx: &mut Ctx<'_>, arg: ArgId) -> JStr {
		let name = NamedArg::get_name(cx, arg);
		if self.fallback {
			return name;
		}
		let uniq_name = self.get_unique_var_name(cx.root, name);
		NamedArg::set_name(cx, arg, uniq_name.clone());
		uniq_name
	}

	pub fn use_arg(&self, cx: &Ctx<'_>, arg: ArgId) -> JStr {
		let name = RegisterArg::get_name(cx, arg);
		match name {
			Some(name) if !self.fallback => name,
			_ => Self::get_fallback_name_register_arg(cx, arg),
		}
	}

	// TODO: avoid name collision with variables names
	pub fn get_loop_label(&mut self, cx: &Ctx<'_>, attr: &AttrRef<LoopLabelAttr>) -> JStr {
		let loop_ = attr.get().get_loop();
		let mut sb = JStrBuilder::new();
		sb.append_str("loop");
		sb.append_str(&LoopInfo::get_id(cx, loop_).to_string());
		let name = sb.build();
		self.add_name(cx.root, name.clone());
		name
	}

	fn get_unique_var_name(&mut self, root: &RootNode, name: JStr) -> JStr {
		if !self.contains_name(root, &name) {
			self.local.insert(name.clone());
			return name;
		}
		// code duplication reuse same variable in different places
		// parse variable name and increment index
		let base: JStr;
		let mut i: i32;
		match ends_with_number_match(&name) {
			Some(group_start) => {
				base = name.substring(0, group_start);
				i = 1i32.wrapping_add(parse_int(&name.substring_from(group_start)));
			}
			None => {
				base = name;
				i = 2;
			}
		}
		let start = (base.clone(), i);
		if let Some(&next) = self.next_index.get(&start) {
			i = next;
		}
		loop {
			let mut sb = JStrBuilder::new();
			sb.append(&base);
			sb.append_str(&i.to_string());
			i = i.wrapping_add(1);
			let new_name = sb.build();
			if !self.contains_name(root, &new_name) {
				self.local.insert(new_name.clone());
				self.next_index.insert(start, i);
				return new_name;
			}
		}
	}

	fn make_arg_name(&self, cx: &mut Ctx<'_>, var: CodeVarId) -> JStr {
		let name = CodeVar::get_name(cx, var);
		// NameMapper.isValidAndPrintable(null) returns false (isValidIdentifier null check)
		if let Some(name) = name {
			if name_mapper::is_valid_and_printable(&name) {
				return name;
			}
		}
		Self::get_fallback_name_code_var(cx, var)
	}

	fn get_fallback_name_code_var(cx: &mut Ctx<'_>, var: CodeVarId) -> JStr {
		let ssa_vars = CodeVar::get_ssa_vars(cx, var);
		if ssa_vars.is_empty() {
			return JStr::from("v");
		}
		let first = ssa_vars[0];
		assert_eq!(cx.body_of(first.mth).epoch, first.epoch, "stale SSA variable body reference");
		let sub = cx.for_mth(first.mth);
		let assign = SSAVar::get_assign(&sub, first.id);
		Self::get_fallback_name_register_arg(&sub, assign)
	}

	fn get_fallback_name_register_arg(cx: &Ctx<'_>, arg: ArgId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("r");
		sb.append_str(&RegisterArg::get_reg_num(cx, arg).to_string());
		sb.build()
	}
}

/// `ENDS_WITH_NUMBER = Pattern.compile(".*(\\d+)$")` with `matcher.matches()`.
/// Returns `matcher.start(1)` on a match. The greedy `.*` leaves exactly one digit to the group;
/// `.` rejects Java line terminators, `\d` is ASCII `[0-9]` (no UNICODE_CHARACTER_CLASS).
fn ends_with_number_match(name: &JStr) -> Option<i32> {
	// PORTING.md §32 D5: read through the unit view.
	let units = name.units();
	let len = units.len();
	if len == 0 {
		return None;
	}
	let last = units.at(len - 1);
	if !(b'0' as u16..=b'9' as u16).contains(&last) {
		return None;
	}
	for c in units.slice(0, len - 1).iter() {
		if c == 0x0A || c == 0x0D || c == 0x85 || c == 0x2028 || c == 0x2029 {
			return None;
		}
	}
	Some((len - 1) as i32)
}

/// `Integer.parseInt(matcher.group(1))`: the group is a single ASCII digit (see above).
fn parse_int(digits: &JStr) -> i32 {
	let mut value: i32 = 0;
	for c in digits.units().iter() {
		value = value.wrapping_mul(10).wrapping_add((c - b'0' as u16) as i32);
	}
	value
}
