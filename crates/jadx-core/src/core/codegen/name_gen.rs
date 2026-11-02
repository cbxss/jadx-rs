// Ported from jadx-core/src/main/java/jadx/core/codegen/NameGen.java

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

use std::cell::RefCell;
use std::rc::Rc;

/// Java `Set<String> varNames = new HashSet<>()`: only used for `contains`/`add` and `addAll` into
/// another `NameGen`, never iterated into output, so a non-Java hasher keeps behavior identical.
type NameSet = std::collections::HashSet<JStr, FxBuildHasher>;

/// Not in Java: the class-level names every `NameGen` of one `ClassGen` starts with (outer
/// `NameGen` names + `addNamesUsedInClass`), built once per (`ClassGen`, parent class) and
/// shared by the method `NameGen`s, which keep their own additions in a separate layer.
#[derive(Default)]
pub struct NameGenBase {
	cache: RefCell<Option<(ClassId, Rc<NameSet>)>>,
}

impl NameGenBase {
	pub fn invalidate(&self) {
		*self.cache.borrow_mut() = None;
	}
}

pub struct NameGen {
	mth: MethodId,
	fallback: bool,
	/// Java `varNames` = `base ∪ local`; names are added to `local` only when absent from `base`.
	base: Rc<NameSet>,
	local: NameSet,
}

impl NameGen {
	pub fn new(root: &RootNode, mth: MethodId, class_gen: &ClassGen) -> NameGen {
		let parent_class = MethodNode::get_parent_class(root, mth);
		let cache = class_gen.name_gen_base();
		let cached = match &*cache.cache.borrow() {
			Some((cls, base)) if *cls == parent_class => Some(base.clone()),
			_ => None,
		};
		let base = match cached {
			Some(base) => base,
			None => {
				let mut set = NameSet::default();
				let outer_name_gen = class_gen.get_outer_name_gen();
				if let Some(outer_name_gen) = outer_name_gen {
					// JAVA: inheritUsedNames(outerNameGen)
					set.extend(outer_name_gen.base.iter().cloned());
					set.extend(outer_name_gen.local.iter().cloned());
				}
				Self::add_names_used_in_class(root, mth, parent_class, &mut set);
				let base = Rc::new(set);
				*cache.cache.borrow_mut() = Some((parent_class, base.clone()));
				base
			}
		};
		NameGen { mth, fallback: class_gen.is_fallback_mode(), base, local: NameSet::default() }
	}

	pub fn inherit_used_names(&mut self, other_name_gen: &NameGen) {
		for name in other_name_gen.base.iter().chain(other_name_gen.local.iter()) {
			self.add_name(name.clone());
		}
	}

	#[inline]
	fn contains_name(&self, name: &JStr) -> bool {
		self.local.contains(name) || self.base.contains(name)
	}

	#[inline]
	fn add_name(&mut self, name: JStr) {
		if !self.base.contains(&name) {
			self.local.insert(name);
		}
	}

	fn add_names_used_in_class(root: &RootNode, mth: MethodId, parent_class: ClassId, set: &mut NameSet) {
		for &field in ClassNode::get_fields(root, parent_class) {
			if FieldNode::is_static(root, field) {
				set.insert(FieldNode::get_alias(root, field));
			}
		}
		for &inner_class in ClassNode::get_inner_classes(root, parent_class) {
			let class_info = ClassNode::get_class_info(root, inner_class);
			set.insert(ClassInfo::get_alias_short_name(root, class_info));
		}
		// add all root package names to avoid collisions with full class names
		for pkg in MethodNode::root(root, mth).get_cache_storage().get_root_pkgs().iter() {
			set.insert(pkg.clone());
		}
	}

	pub fn assign_arg(&mut self, cx: &mut Ctx<'_>, var: CodeVarId) -> JStr {
		if self.fallback {
			return Self::get_fallback_name_code_var(cx, var);
		}
		if CodeVar::is_this(cx, var) {
			return register_arg::THIS_ARG_NAME.clone();
		}
		let arg_name = self.make_arg_name(cx, var);
		let name = self.get_unique_var_name(arg_name);
		CodeVar::set_name(cx, var, Some(name.clone()));
		name
	}

	pub fn assign_named_arg(&mut self, cx: &mut Ctx<'_>, arg: ArgId) -> JStr {
		let name = NamedArg::get_name(cx, arg);
		if self.fallback {
			return name;
		}
		let uniq_name = self.get_unique_var_name(name);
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
		self.add_name(name.clone());
		name
	}

	fn get_unique_var_name(&mut self, name: JStr) -> JStr {
		if !self.contains_name(&name) {
			self.add_name(name.clone());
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
		loop {
			let mut sb = JStrBuilder::new();
			sb.append(&base);
			sb.append_str(&i.to_string());
			i = i.wrapping_add(1);
			let new_name = sb.build();
			if !self.contains_name(&new_name) {
				self.add_name(new_name.clone());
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
	let units = name.as_utf16();
	let len = units.len();
	if len == 0 {
		return None;
	}
	let last = units[len - 1];
	if !(b'0' as u16..=b'9' as u16).contains(&last) {
		return None;
	}
	for &c in &units[..len - 1] {
		if c == 0x0A || c == 0x0D || c == 0x85 || c == 0x2028 || c == 0x2029 {
			return None;
		}
	}
	Some((len - 1) as i32)
}

/// `Integer.parseInt(matcher.group(1))`: the group is a single ASCII digit (see above).
fn parse_int(digits: &JStr) -> i32 {
	let mut value: i32 = 0;
	for &c in digits.as_utf16() {
		value = value.wrapping_mul(10).wrapping_add((c - b'0' as u16) as i32);
	}
	value
}
