// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/rename/SourceFileRename.java

use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;

use crate::api::args::use_source_name_as_class_name_alias::UseSourceNameAsClassNameAlias;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::better_name;
use crate::core::utils::string_utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, MethodId};
use crate::java::util::HashMap;
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java `public class SourceFileRename extends AbstractVisitor`. No fields.
#[derive(Clone, Default)]
pub struct SourceFileRename;

impl SourceFileRename {
	/// Java implicit default constructor.
	pub fn new() -> SourceFileRename {
		SourceFileRename
	}

	/// Java `AbstractVisitor.toString()`: `return getName();`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}
}

/// Java `Object.getClass()` for `SourceFileRename`.
impl crate::java::JavaObject for SourceFileRename {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.rename.SourceFileRename"
	}
}

impl IDexTreeVisitor for SourceFileRename {
	fn get_name(&self) -> JStr {
		JStr::from("SourceFileRename")
	}

	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let use_source_name = root.get_args().get_use_source_name_as_class_name_alias();
		if use_source_name == UseSourceNameAsClassNameAlias::NEVER {
			return Ok(());
		}
		let repeat_limit: i32 = root.get_args().get_source_name_repeat_limit();
		if repeat_limit <= 1 {
			return Ok(());
		}

		// List<ClassNode> classes = root.getClasses(); the list is not modified below, so a
		// snapshot of the IDs iterates the same elements.
		let classes: Vec<ClassId> = root.get_classes().to_vec();
		let mut alias_use_count: HashMap<JStr, i32> = HashMap::new();
		for &cls in classes.iter() {
			alias_use_count.insert(ClassInfo::get_short_name(root, ClassNode::get_class_info(root, cls)), 1);
		}
		let mut renames: JList<ClsRename> = JList::new();
		for &cls in classes.iter() {
			if root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node.contains_a_flag(AFlag::DONT_RENAME) {
				continue;
			}
			let alias = get_alias_from_source_file(root, cls);
			if let Some(alias) = alias {
				// aliasUseCount.merge(alias, 1, Integer::sum)
				let count: i32 = match alias_use_count.get(&alias) {
					Some(&old) => old.wrapping_add(1),
					None => 1,
				};
				alias_use_count.insert(alias.clone(), count);
				if count < repeat_limit {
					renames.add(ClsRename::new(cls, alias, count));
				}
			}
		}
		for cls_rename in renames.iter() {
			let alias = cls_rename.get_alias();
			// Integer count = aliasUseCount.get(alias); always present (inserted by merge above),
			// unboxing a null would be an NPE.
			let count: i32 = *alias_use_count.get(alias).expect("NPE: aliasUseCount.get(alias) unboxed null");
			if count < repeat_limit {
				apply_rename(root, cls_rename.get_cls(), &cls_rename.build_alias(), use_source_name);
			}
		}
		Ok(())
	}

	/// Java `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		abstract_visitor::visit_method_node(cx, mth)
	}
}

fn apply_rename(root: &mut RootNode, cls: ClassId, alias: &JStr, use_source_name: UseSourceNameAsClassNameAlias) {
	if ClassInfo::has_alias(root, ClassNode::get_class_info(root, cls)) {
		let current_alias = ClassNode::get_alias(root, cls);
		let better_name = get_better_name(&current_alias, alias, use_source_name);
		if better_name == current_alias {
			return;
		}
	}
	let cls_info = ClassNode::get_class_info(root, cls);
	ClassInfo::change_short_name(root, cls_info, Some(alias));
	// cls.addAttr(new RenameReasonAttr(cls).append("use source file name"));
	let mut attr = RenameReasonAttr::new_attr_node(&root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node);
	attr.append(&JStr::from("use source file name"));
	root.arenas.classes[cls]
		.notification_attr_node
		.line_attr_node
		.attr_node
		.add_attr_i_jadx_attribute(AttrRef::new(attr).upcast(|a| a as _));
}

fn get_better_name(current_name: &JStr, source_name: &JStr, use_source_name: UseSourceNameAsClassNameAlias) -> JStr {
	match use_source_name {
		UseSourceNameAsClassNameAlias::ALWAYS => source_name.clone(),
		UseSourceNameAsClassNameAlias::IF_BETTER => better_name::get_better_class_name(source_name, current_name),
		UseSourceNameAsClassNameAlias::NEVER => current_name.clone(),
		// JAVA: default: throw new JadxRuntimeException("Unhandled strategy: " + useSourceName);
		// unreachable — the Rust match over the enum is exhaustive.
	}
}

fn get_alias_from_source_file(root: &RootNode, cls: ClassId) -> Option<JStr> {
	let source_file_attr: Option<AttrRef<SourceFileAttr>> =
		root.arenas.classes[cls]
			.notification_attr_node
			.line_attr_node
			.attr_node
			.get::<SourceFileAttr>(&jadx_attr_type::SOURCE_FILE);
	let Some(source_file_attr) = source_file_attr else {
		return None;
	};
	if ClassInfo::is_inner(root, ClassNode::get_class_info(root, cls)) {
		return None;
	}
	// JAVA: StringUtils.removeSuffix(fileName, ".java") calls str.endsWith → NPE on null fileName.
	let mut name: JStr = source_file_attr
		.get()
		.get_file_name()
		.expect("NPE: SourceFileRename: StringUtils.removeSuffix(fileName)")
		.clone();
	name = string_utils::remove_suffix(&name, &JStr::from(".java"));
	name = string_utils::remove_suffix(&name, &JStr::from(".kt"));
	if !name_mapper::is_valid_and_printable(&name) {
		return None;
	}
	if name == ClassNode::get_name(root, cls) {
		return None;
	}
	Some(name)
}

/// Java `private static final class ClsRename`.
struct ClsRename {
	cls: ClassId,
	alias: JStr,
	suffix: i32,
}

impl ClsRename {
	fn new(cls: ClassId, alias: JStr, suffix: i32) -> ClsRename {
		ClsRename { cls, alias, suffix }
	}

	pub fn get_cls(&self) -> ClassId {
		self.cls
	}

	pub fn get_alias(&self) -> &JStr {
		&self.alias
	}

	#[allow(dead_code)]
	pub fn get_suffix(&self) -> i32 {
		self.suffix
	}

	pub fn build_alias(&self) -> JStr {
		if self.suffix < 2 {
			self.alias.clone()
		} else {
			let mut sb = JStrBuilder::new();
			sb.append(&self.alias).append_str(&self.suffix.to_string());
			sb.build()
		}
	}

	/// Java `toString()`: `"ClsRename{" + cls + " -> '" + alias + suffix + "'}"`.
	#[allow(dead_code)]
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ClsRename{")
			.append(&ClassNode::to_jstring(root, self.cls))
			.append_str(" -> '")
			.append(&self.alias)
			.append_str(&self.suffix.to_string())
			.append_str("'}");
		sb.build()
	}
}
