// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/utils/VariablesUtils.java
//
// Java `public class VariablesUtils`: static methods only → free functions. The nested classes
// `VarInfo` (public) and `CodeVisitor` (private) are structs in this module.

use std::any::Any;

use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::metadata::annotations::insn_code_offset::InsnCodeOffset;
use jadx_core::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use jadx_core::api::metadata::annotations::var_node::VarNodeRef;
use jadx_core::api::metadata::i_code_annotation::ICodeAnnotation;
use jadx_core::api::metadata::i_code_metadata::ICodeMetadata;
use jadx_core::api::metadata::i_code_node_ref::CodeNodeRef;
use jadx_core::api::metadata::impl_::code_metadata_storage::CodeMetadataStorage;
use jadx_core::api::utils::code_utils;
use jadx_core::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::context::Ctx;
use jadx_core::ir::{MethodId, Shared};

/// Java `public static class VarInfo`.
///
/// OWNERSHIP.tsv: `var` is a `VarNode` reference (`VarNodeRef`, a detached shared handle).
pub struct VarInfo {
	var: VarNodeRef,
	start_op_idx: i32,
	end_op_idx: i32,
}

impl VarInfo {
	/// Java `public VarInfo(VarNode var, int startOpIdx)`.
	pub fn new(var: VarNodeRef, start_op_idx: i32) -> VarInfo {
		VarInfo { var, start_op_idx, end_op_idx: start_op_idx }
	}

	/// Java `public VarNode getVar()`.
	pub fn get_var(&self) -> &VarNodeRef {
		&self.var
	}

	/// Java `public int getStartOpIdx()`.
	pub fn get_start_op_idx(&self) -> i32 {
		self.start_op_idx
	}

	/// Java `public int getEndOpIdx()`.
	pub fn get_end_op_idx(&self) -> i32 {
		self.end_op_idx
	}

	/// Java `public void setEndOpIdx(int endOpIdx)`.
	pub fn set_end_op_idx(&mut self, end_op_idx: i32) {
		self.end_op_idx = end_op_idx;
	}
}

/// Java `public static List<VarInfo> collect(MethodNode mth)`.
pub fn collect(cx: &mut Ctx<'_>, mth: MethodId) -> Vec<VarInfo> {
	let top_parent_class = MethodNode::get_top_parent_class(&*cx.root, mth);
	let code_info: Shared<dyn ICodeInfo> = ClassNode::get_code(cx, top_parent_class);
	let root: &RootNode = &*cx.root;
	let mth_def_pos = root.arenas.methods[mth].get_def_position();
	let code_info = code_info.get_ref();
	let mth_line_end_pos = code_utils::get_line_end_for_pos(&code_info.get_code_str(), mth_def_pos);
	let mut code_visitor = CodeVisitor::new(mth);
	let metadata: Shared<dyn ICodeMetadata> = code_info.get_code_metadata();
	// `searchDown` is generic (`where Self: Sized`); CodeMetadataStorage is the only
	// ICodeMetadata implementor, so dispatch statically on it.
	let storage: Shared<CodeMetadataStorage> = metadata
		.downcast::<CodeMetadataStorage>(metadata_as_any)
		.expect("ClassCastException: ICodeMetadata is not a CodeMetadataStorage");
	storage
		.get_ref()
		.search_down(mth_line_end_pos, |pos: i32, ann: Shared<dyn ICodeAnnotation>| code_visitor.process(root, pos, ann));
	code_visitor.get_vars()
}

/// Java `private static class CodeVisitor`.
struct CodeVisitor {
	mth: MethodId,
	vars: Vec<VarInfo>,
	last_offset: i32,
}

impl CodeVisitor {
	/// Java `public CodeVisitor(MethodNode mth)`.
	fn new(mth: MethodId) -> CodeVisitor {
		CodeVisitor { mth, vars: Vec::new(), last_offset: -1 }
	}

	/// Java `public @Nullable Boolean process(Integer pos, ICodeAnnotation ann)`.
	fn process(&mut self, root: &RootNode, _pos: i32, ann: Shared<dyn ICodeAnnotation>) -> Option<bool> {
		if let Some(offset_ann) = ann.downcast::<InsnCodeOffset>(ann_as_any) {
			self.last_offset = offset_ann.get_ref().get_offset();
		}
		if let Some(decl) = ann.downcast::<NodeDeclareRef>(ann_as_any) {
			let decl_ref: CodeNodeRef = decl.get_ref().get_node().clone();
			if let CodeNodeRef::Var(var_node) = &decl_ref {
				if !MethodNode::java_equals(root, var_node.get_mth(), self.mth) {
					// Stop if we've gone too far and have entered a different method
					if !self.vars.is_empty() {
						let last = self.vars.len() - 1;
						self.vars[last].set_end_op_idx(decl_ref.get_def_position(root).wrapping_sub(1));
					}
					return Some(true);
				}
				if self.last_offset != -1 {
					if !self.vars.is_empty() {
						let last = self.vars.len() - 1;
						self.vars[last].set_end_op_idx(self.last_offset.wrapping_sub(1));
					}
					self.vars.push(VarInfo::new(var_node.clone(), self.last_offset));
				} else {
					let mth_info = MethodNode::get_method_info(root, self.mth);
					// slf4j `{}` of a null String prints "null"
					let name = match var_node.get_name() {
						Some(name) => name.to_string(),
						None => "null".to_string(),
					};
					tracing::warn!(
						"Local variable not present in bytecode, skipping: {}#{}",
						MethodInfo::get_raw_full_id(root, mth_info),
						name
					);
				}
				self.last_offset = -1;
			}
		}
		None
	}

	/// Java `public List<VarInfo> getVars()`.
	fn get_vars(self) -> Vec<VarInfo> {
		self.vars
	}
}

/// `Shared::downcast` witness for `Shared<dyn ICodeMetadata>` (never called).
fn metadata_as_any<'a>(_: &'a (dyn ICodeMetadata + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast never calls as_any")
}

/// `Shared::downcast` witness for `Shared<dyn ICodeAnnotation>` (never called).
fn ann_as_any<'a>(_: &'a (dyn ICodeAnnotation + 'static)) -> &'a dyn Any {
	unreachable!("Shared::downcast never calls as_any")
}
