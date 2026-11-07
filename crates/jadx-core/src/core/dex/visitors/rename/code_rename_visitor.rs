// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/rename/CodeRenameVisitor.java

use crate::api::data::code_ref_type::CodeRefType;
use crate::api::data::i_code_data::ICodeData;
use crate::api::data::i_code_rename::ICodeRename;
use crate::api::data::i_java_code_ref::IJavaCodeRef;
use crate::api::data::i_java_node_ref::RefType;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_code_data_update_listener::ICodeDataUpdateListener;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, Shared};
use crate::java::util::HashMap;
use crate::java::{JList, JResult, JStr};

/// Java `@JadxVisitor(name = "ApplyCodeRename", desc = "...", runAfter = {InitCodeVariables.class,
/// DebugInfoApplyVisitor.class})` on the class.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { InitCodeVariables.class, DebugInfoApplyVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.InitCodeVariables"),
		crate::java::JClass::of("jadx.core.dex.visitors.debuginfo.DebugInfoApplyVisitor"),
	];
	JadxVisitor::new(
		JStr::from("ApplyCodeRename"),
		JStr::from("Rename variables and other entities in methods"),
	)
		.with_run_after(RUN_AFTER)
}

/// Java `Map<String, List<ICodeRename>>` built by `Collectors.groupingBy` (a `HashMap` of
/// `ArrayList`s). Lookup-only, never iterated, so Java's `HashMap` order does not matter.
type ClsRenamesMap = HashMap<JStr, JList<Shared<dyn ICodeRename>>>;

/// Java `public class CodeRenameVisitor extends AbstractVisitor`.
///
/// `clsRenamesMap` is `Option<..>` (OWNERSHIP.tsv: null until `init`, null-checked in
/// `getRenames`). It sits in a `Shared` cell because `init` registers the bound method reference
/// `this::updateRenamesMap` with `RootNode`: the listener and the visitor must update and read the
/// same field. `Clone` clones the handle, so a clone is the same Java object (`this`).
#[derive(Clone)]
pub struct CodeRenameVisitor {
	cls_renames_map: Shared<Option<ClsRenamesMap>>,
}

crate::java_object!(CodeRenameVisitor, "jadx.core.dex.visitors.rename.CodeRenameVisitor");

impl Default for CodeRenameVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl CodeRenameVisitor {
	/// Java implicit default constructor (`clsRenamesMap` starts null).
	pub fn new() -> CodeRenameVisitor {
		CodeRenameVisitor { cls_renames_map: Shared::new(None) }
	}

	/// Java `AbstractVisitor.toString()`: `return getName();`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	fn get_renames(&self, root: &RootNode, cls: ClassId) -> JList<Shared<dyn ICodeRename>> {
		// The Java method returns the map's internal list (or an empty list); the caller only
		// iterates it while nothing changes the map, so a copy of the handles is equivalent and
		// avoids holding the map guard across `applyRenames`.
		let map = self.cls_renames_map.get_ref();
		let Some(cls_renames_map) = map.as_ref() else {
			return JList::empty_list();
		};
		let cls_comments = cls_renames_map.get(&ClassInfo::get_raw_name(root, ClassNode::get_class_info(root, cls)));
		match cls_comments {
			None => JList::empty_list(),
			Some(cls_comments) => cls_comments.clone(),
		}
	}

	fn update_renames_map(&self, data: Option<Shared<dyn ICodeData>>) {
		match data {
			None => {
				*self.cls_renames_map.get() = Some(HashMap::new());
			}
			Some(data) => {
				let data = data.get();
				let mut map: ClsRenamesMap = HashMap::new();
				for r in data.get_renames() {
					// .filter(r -> r.getCodeRef() != null)
					if r.get().get_code_ref().is_none() {
						continue;
					}
					// .collect(Collectors.groupingBy(r -> r.getNodeRef().getDeclaringClass()))
					let key = r
						.get()
						.get_node_ref()
						.get_declaring_class()
						.expect("NPE: element cannot be mapped to a null key");
					map.compute_if_absent(key, |_| JList::new()).add(r.clone());
				}
				*self.cls_renames_map.get() = Some(map);
			}
		}
	}
}

impl IDexTreeVisitor for CodeRenameVisitor {
	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("CodeRenameVisitor")
	}

	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		self.update_renames_map(root.get_args().get_code_data());
		// root.registerCodeDataUpdateListener(this::updateRenamesMap);
		root.register_code_data_update_listener(Box::new(UpdateRenamesMapListener(self.clone())));
		Ok(())
	}

	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		let renames = self.get_renames(cx.root, cls);
		if !renames.is_empty() {
			apply_renames(cx, cls, &renames);
		}
		// cls.getInnerClasses().forEach(this::visit); the list is not modified by visiting, so a
		// snapshot of the IDs iterates the same elements.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, cls).to_vec();
		for inner in inner_classes {
			self.visit_class_node(cx, inner)?;
		}
		Ok(false)
	}

	/// Java `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// The listener object Java creates for the method reference `this::updateRenamesMap`.
struct UpdateRenamesMapListener(CodeRenameVisitor);

impl ICodeDataUpdateListener for UpdateRenamesMapListener {
	// JAVA: the lambda `this::updateRenamesMap` ignores the root; the `_root` parameter comes from
	// the Rust trait signature (listeners are handed the root because they live inside it).
	fn updated(&mut self, _root: &mut RootNode, code_data: Option<Shared<dyn ICodeData>>) {
		self.0.update_renames_map(code_data);
	}
}

fn apply_renames(cx: &mut Ctx<'_>, cls: ClassId, renames: &JList<Shared<dyn ICodeRename>>) {
	for rename in renames {
		let rename_guard = rename.get();
		let node_ref = rename_guard.get_node_ref();
		if node_ref.get_type() == Some(RefType::METHOD) {
			let method_node = match node_ref.get_short_id() {
				Some(short_id) => ClassNode::search_method_by_short_id(cx.root, cls, &short_id),
				// JAVA: searchMethodByShortId(null) compares every short id with
				// `equals(null)`, which is false, so it returns null.
				None => None,
			};
			match method_node {
				None => {
					tracing::warn!("Method reference not found: {}", node_ref.to_jstring());
				}
				Some(method_node) => {
					let code_ref = rename_guard.get_code_ref();
					if let Some(code_ref) = code_ref {
						process_rename(&mut cx.for_mth(method_node), method_node, code_ref, &*rename_guard);
					}
				}
			}
		}
	}
}

fn process_rename(cx: &mut Ctx<'_>, mth: MethodId, code_ref: &dyn IJavaCodeRef, rename: &dyn ICodeRename) {
	match code_ref.get_attach_type().expect("NPE: switch on null CodeRefType") {
		CodeRefType::MTH_ARG => {
			let arg_regs_size = MethodNode::get_arg_regs(cx, mth).len() as i32;
			let arg_num = code_ref.get_index();
			if arg_num < arg_regs_size {
				// JAVA: `argRegs.get(argNum)`: a negative argNum passes the check and throws
				// IndexOutOfBoundsException with the message of the list class
				let arg_reg = *MethodNode::get_arg_regs_list(cx, mth).java_get(arg_num);
				let s_var = RegisterArg::get_s_var(cx, arg_reg).expect("NPE: RegisterArg.sVar is null");
				let code_var = SSAVar::get_code_var(cx, s_var);
				CodeVar::set_name(cx, code_var, rename.get_new_name());
			} else {
				tracing::warn!(
					"Incorrect method arg ref {}, should be less than {}",
					arg_num,
					arg_regs_size
				);
			}
		}
		CodeRefType::VAR => {
			let reg_num = code_ref.get_index() >> 16;
			let ssa_ver = code_ref.get_index() & 0xFFFF;
			let mut i = 0;
			while i < MethodNode::get_s_vars(cx, mth).len() {
				let ssa_var = MethodNode::get_s_vars(cx, mth)[i];
				if SSAVar::get_reg_num(cx, ssa_var) == reg_num && SSAVar::get_version(cx, ssa_var) == ssa_ver {
					let code_var = SSAVar::get_code_var(cx, ssa_var);
					CodeVar::set_name(cx, code_var, rename.get_new_name());
					return;
				}
				i += 1;
			}
			tracing::warn!("Can't find variable ref by {}_{}", reg_num, ssa_ver);
		}

		attach_type => {
			tracing::warn!("Rename code ref type {} not yet supported", attach_type.to_jstring());
		}
	}
}
