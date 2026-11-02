// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/load/CodeMappingsPass.java

use std::any::Any;

use jadx_core::api::data::i_code_data::ICodeData;
use jadx_core::api::plugins::pass::impl_::ordered_jadx_pass_info::OrderedJadxPassInfo;
use jadx_core::api::plugins::pass::jadx_pass::JadxPass;
use jadx_core::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use jadx_core::api::plugins::pass::types::jadx_decompile_pass::{self, JadxDecompilePass};
use jadx_core::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::instructions::args::code_var::CodeVar;
use jadx_core::core::dex::instructions::args::ssa_var::SSAVar;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::i_code_data_update_listener::ICodeDataUpdateListener;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::context::Ctx;
use jadx_core::ir::{ClassId, MethodId, Shared, SsaVarId};
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;

use crate::ext::mapping_io::tree::mapping_tree_view::{
	ClassMappingView, MappingTreeView, MethodArgMappingView, MethodMappingView,
};
use crate::plugins::mappings::rename_mappings_data::RenameMappingsData;
use crate::plugins::mappings::utils::dalvik_to_java_bytecode_utils;

/// Java `Map<String, ClassMappingView>` (a `HashMap`). Lookup-only, never iterated, so Java's
/// `HashMap` order does not matter.
type ClsRenamesMap = HashMap<JStr, ClassMappingView>;

/// Java `public class CodeMappingsPass implements JadxDecompilePass`.
///
/// `clsRenamesMap` is null until `init` assigns it (and stays null when the root carries no
/// `RenameMappingsData`), so `Option<..>`. It is rewritten by the code-data update listener
/// registered in `init` and read in `visit(ClassNode)`, so it lives in a `Shared` cell shared by
/// the pass and its listener (PORTING.md 18c, same pattern as `CodeRenameVisitor`). Guards on it
/// are taken for one read/write only.
pub struct CodeMappingsPass {
	cls_renames_map: Shared<Option<ClsRenamesMap>>,
}

jadx_java::java_object!(CodeMappingsPass, "jadx.plugins.mappings.load.CodeMappingsPass");

impl Default for CodeMappingsPass {
	fn default() -> Self {
		Self::new()
	}
}

impl CodeMappingsPass {
	/// Java implicit default constructor (`clsRenamesMap` starts null).
	pub fn new() -> CodeMappingsPass {
		CodeMappingsPass { cls_renames_map: Shared::new(None) }
	}

	/// Body of Java `public boolean visit(ClassNode cls)`; the trait method delegates here so the
	/// recursive `this::visit` reference is a plain call on `&self` (PORTING.md 18c).
	fn visit(&self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		let class_mapping = self.get_mapping(cx.root, cls);
		if let Some(class_mapping) = class_mapping {
			apply_renames(cx, cls, &class_mapping);
		}
		// cls.getInnerClasses().forEach(this::visit); visiting does not modify the list, so a
		// snapshot of the IDs iterates the same elements.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, cls).to_vec();
		for inner in inner_classes {
			self.visit(cx, inner);
		}
		false
	}

	/// Java `private ClassMappingView getMapping(ClassNode cls)`. Returns a clone of the view
	/// handle (same tree entry), so no guard on the map outlives the lookup.
	fn get_mapping(&self, root: &RootNode, cls: ClassId) -> Option<ClassMappingView> {
		let map = self.cls_renames_map.get_ref();
		let cls_renames_map = match map.as_ref() {
			Some(m) if !m.is_empty() => m,
			_ => return None,
		};
		// JAVA: `.replace('.', '/')` (char replace; same result as the one-char String replace).
		let class_path = ClassInfo::make_raw_full_name(root, ClassNode::get_class_info(root, cls))
			.replace(&JStr::from("."), &JStr::from("/"));
		cls_renames_map.get(&class_path).cloned()
	}
}

/// Java `private void updateMappingsMap(MappingTreeView mappings)`. Takes the cell instead of
/// `this`, so the listener (holding a clone of the same cell) can call it.
fn update_mappings_map(cls_renames_map: &Shared<Option<ClsRenamesMap>>, mappings: &MappingTreeView) {
	let mut map: ClsRenamesMap = HashMap::new();
	for cls in mappings.get_classes() {
		for mth in cls.get_methods() {
			if !mth.get_args().is_empty() || !mth.get_vars().is_empty() {
				map.insert(cls.get_src_name(), cls.clone());
				break;
			}
		}
	}
	*cls_renames_map.get() = Some(map);
}

/// Java `private static void applyRenames(ClassNode cls, ClassMappingView classMapping)`.
fn apply_renames(cx: &mut Ctx<'_>, cls: ClassId, class_mapping: &ClassMappingView) {
	// JAVA: `for (MethodNode mth : cls.getMethods())`; renaming code vars does not change the
	// method list, so a snapshot iterates the same elements.
	let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
	for mth in methods {
		let mth_info = MethodNode::get_method_info(cx.root, mth);
		let method_name: JStr = MethodInfo::get_name(cx.root, mth_info);
		let method_desc: JStr =
			MethodInfo::get_short_id(cx.root, mth_info).substring_from(method_name.len_utf16() as i32);
		// SSA vars and code vars belong to `mth`'s body: run on a context with `mth` current.
		let mut mcx = cx.for_mth(mth);
		let ssa_vars: Vec<SsaVarId> = MethodNode::get_s_vars(&mcx, mth).to_vec();
		if ssa_vars.is_empty() {
			continue;
		}
		let method_mapping: Option<MethodMappingView> =
			class_mapping.get_method_string_string(&method_name, Some(&method_desc));
		let Some(method_mapping) = method_mapping else {
			continue;
		};
		// Method args
		let args: Vec<MethodArgMappingView> = method_mapping.get_args();
		for arg_mapping in args.iter() {
			// JAVA: `Integer mappingLvIndex = argMapping.getLvIndex();` (boxed int, never null)
			let mapping_lv_index: i32 = arg_mapping.get_lv_index();
			for &ssa_var in ssa_vars.iter() {
				let actual_lv_index: Option<i32> =
					dalvik_to_java_bytecode_utils::get_method_arg_lv_index_ssa_var_method_node(&mcx, ssa_var, mth);
				// JAVA: `actualLvIndex.equals(mappingLvIndex)` -> NPE on a null receiver.
				if actual_lv_index.expect("NPE: actualLvIndex.equals(..) on null Integer") == mapping_lv_index {
					let code_var = SSAVar::get_code_var(&mcx, ssa_var);
					CodeVar::set_name(&mut mcx, code_var, arg_mapping.get_dst_name(0));
					break;
				}
			}
		}
		// TODO: Method vars (if ever feasible)
	}
}

impl JadxPass for CodeMappingsPass {
	/// Java `getInfo()`: a new `OrderedJadxPassInfo` on every call.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		let mut info = OrderedJadxPassInfo::new_string_string(
			JStr::from("CodeMappings"),
			JStr::from("Apply mappings to method args and vars"),
		);
		info.before(JStr::from("CodeRenameVisitor"));
		Shared::new(info).upcast(|a| a as _)
	}

	/// Java default `JadxDecompilePass.getPassType()`: `return TYPE;`.
	fn get_pass_type(&self) -> JadxPassType {
		jadx_decompile_pass::TYPE.clone()
	}

	/// Java cast `(JadxDecompilePass) p` (`RootNode.mergePasses`).
	fn as_decompile_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxDecompilePass>> {
		this.downcast::<CodeMappingsPass>(pass_as_any).map(|s| s.upcast(|a| a as _))
	}
}

/// `Shared::downcast` never calls its `as_any` argument (the type is recorded at `new`);
/// `JadxPass` has no `Any` supertrait to coerce through.
fn pass_as_any<'a>(_: &'a (dyn JadxPass + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast never calls as_any")
}

impl JadxDecompilePass for CodeMappingsPass {
	/// Java `public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) {
		let data = RenameMappingsData::get_data(root);
		let Some(data) = data else {
			return;
		};
		let mapping_tree: MappingTreeView = data.get_ref().get_mappings();
		update_mappings_map(&self.cls_renames_map, &mapping_tree);
		// root.registerCodeDataUpdateListener(codeData -> updateMappingsMap(mappingTree));
		root.register_code_data_update_listener(Box::new(UpdateMappingsMapListener {
			cls_renames_map: self.cls_renames_map.clone(),
			mapping_tree,
		}));
	}

	/// Java `public boolean visit(ClassNode cls)`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		self.visit(cx, cls)
	}

	/// Java `public void visit(MethodNode mth) {}`.
	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) {}
}

/// The listener object Java creates for the lambda `codeData -> updateMappingsMap(mappingTree)`:
/// captures `this` (here: the pass's `clsRenamesMap` cell) and `mappingTree`.
struct UpdateMappingsMapListener {
	cls_renames_map: Shared<Option<ClsRenamesMap>>,
	mapping_tree: MappingTreeView,
}

impl ICodeDataUpdateListener for UpdateMappingsMapListener {
	// JAVA: the lambda ignores `codeData`; `_root` comes from the Rust trait signature.
	fn updated(&mut self, _root: &mut RootNode, _code_data: Option<Shared<dyn ICodeData>>) {
		update_mappings_map(&self.cls_renames_map, &self.mapping_tree);
	}
}
