// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/save/MappingExporter.java
//
// Java `private final RootNode root` is not stored: the constructor reads the root once
// (`RenameMappingsData.getTree(root)`), and `exportMappings` takes the same root as a parameter
// (`&mut RootNode`, needed to check out the class unit for `collectArgNodes` /
// `VariablesUtils.collect`, which touch method bodies and the class code).
//
// `VisitableMappingTree mappingTree = new MemoryMappingTree()` is a plain owned local
// (PORTING.md resolved question 19n). mapping-io calls declare `throws IOException` → `JResult`,
// propagated with `?` inside the Java `try`, whose `catch (Exception e)` is a `java_try`.

use std::path::Path;

use jadx_core::api::data::i_java_node_ref::RefType;
use jadx_core::api::data::impl_::jadx_code_data::JadxCodeData;
use jadx_core::api::data::impl_::jadx_code_ref;
use jadx_core::api::metadata::annotations::var_node::VarNodeRef;
use jadx_core::core::codegen::type_gen;
use jadx_core::core::consts::DEFAULT_PACKAGE_NAME;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::info::field_info::FieldInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::field_node::FieldNode;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::files::file_utils;
use jadx_core::ir::context::Ctx;
use jadx_core::ir::{ClassId, ClassInfoId, FieldId, FieldInfoId, MethodId, MethodInfoId};
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::file::files;
use jadx_java::java::nio::file::JPath;
use jadx_java::java::util::{HashMap, HashSet};
use jadx_java::java::{JList, JResult, JStr, JStrBuilder};

use crate::ext::mapping_io::format::mapping_format::MappingFormat;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer;
use crate::ext::mapping_io::tree::mapping_tree_view::MappingTreeView;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;
use crate::ext::mapping_io::tree::visit_order::VisitOrder;
use crate::ext::mapping_io::tree::visitable_mapping_tree::VisitableMappingTree;
use crate::plugins::mappings::rename_mappings_data::RenameMappingsData;
use crate::plugins::mappings::utils::dalvik_to_java_bytecode_utils;
use crate::plugins::mappings::utils::variables_utils;

/// Java `public class MappingExporter`.
pub struct MappingExporter {
	/// Java `private final @Nullable MappingTreeView loadedMappingTree`.
	loaded_mapping_tree: Option<MappingTreeView>,
}

impl MappingExporter {
	/// Java `public MappingExporter(RootNode root)`.
	pub fn new(root: &RootNode) -> MappingExporter {
		MappingExporter { loaded_mapping_tree: RenameMappingsData::get_tree(root) }
	}

	/// Java `public void exportMappings(Path path, JadxCodeData codeData, MappingFormat mappingFormat)`.
	pub fn export_mappings(&self, root: &mut RootNode, path: &Path, code_data: &JadxCodeData, mapping_format: MappingFormat) {
		let mut mapping_tree: VisitableMappingTree = MemoryMappingTree::new();
		// Map < SrcName >
		let mut mapped_classes: HashSet<JStr> = HashSet::new();
		// Map < DeclClass + ShortId >
		let mut mapped_fields: HashSet<JStr> = HashSet::new();
		let mut mapped_methods: HashSet<JStr> = HashSet::new();
		let mut methods_with_mapped_elements: HashSet<JStr> = HashSet::new();
		// Map < DeclClass + MethodShortId + CodeRef, NewName >
		// (value: `ICodeRename.getNewName()`, nullable)
		let mut mapped_method_args_and_vars: HashMap<JStr, Option<JStr>> = HashMap::new();
		// Map < DeclClass [+ ShortId] [+ CodeRef], Comment >
		let mut comments: HashMap<JStr, JStr> = HashMap::new();

		// We have to do this so we know for sure which elements are *manually* renamed
		for code_rename in code_data.get_renames().iter() {
			let code_rename = code_rename.get_ref();
			let node_ref = code_rename.get_node_ref();
			let ref_type: RefType = node_ref.get_type().expect("NPE: getNodeRef().getType() is null");
			if ref_type == RefType::CLASS {
				// JAVA: `mappedClasses.add(getDeclaringClass())` may add null; every lookup below
				// uses a non-null raw class name, so a null entry can never match.
				if let Some(decl_class) = node_ref.get_declaring_class() {
					mapped_classes.add(decl_class);
				}
			} else if ref_type == RefType::FIELD {
				// String `+` of nullable parts: "null" for null
				let mut sb = JStrBuilder::new();
				sb.append_nullable(node_ref.get_declaring_class().as_ref());
				sb.append_nullable(node_ref.get_short_id().as_ref());
				mapped_fields.add(sb.build());
			} else if ref_type == RefType::METHOD {
				match code_rename.get_code_ref() {
					None => {
						let mut sb = JStrBuilder::new();
						sb.append_nullable(node_ref.get_declaring_class().as_ref());
						sb.append_nullable(node_ref.get_short_id().as_ref());
						mapped_methods.add(sb.build());
					}
					Some(code_ref) => {
						let mut sb = JStrBuilder::new();
						sb.append_nullable(node_ref.get_declaring_class().as_ref());
						sb.append_nullable(node_ref.get_short_id().as_ref());
						methods_with_mapped_elements.add(sb.build());
						let mut sb = JStrBuilder::new();
						sb.append_nullable(node_ref.get_declaring_class().as_ref());
						sb.append_nullable(node_ref.get_short_id().as_ref());
						sb.append(&code_ref.to_jstring());
						mapped_method_args_and_vars.insert(sb.build(), code_rename.get_new_name());
					}
				}
			}
		}
		for code_comment in code_data.get_comments().iter() {
			let code_comment = code_comment.get_ref();
			let node_ref = code_comment.get_node_ref();
			let mut sb = JStrBuilder::new();
			sb.append_nullable(node_ref.get_declaring_class().as_ref());
			if let Some(short_id) = node_ref.get_short_id() {
				sb.append(&short_id);
			}
			if let Some(code_ref) = code_comment.get_code_ref() {
				sb.append(&code_ref.to_jstring());
			}
			comments.insert(sb.build(), code_comment.get_comment());
			if code_comment.get_code_ref().is_some() {
				let mut sb = JStrBuilder::new();
				sb.append_nullable(node_ref.get_declaring_class().as_ref());
				sb.append_nullable(node_ref.get_short_id().as_ref());
				methods_with_mapped_elements.add(sb.build());
			}
		}

		let r: JResult<()> = java_try(|| {
			let src_namespace: JStr = NS_SOURCE_FALLBACK.clone();
			let dst_namespace: JStr = NS_TARGET_FALLBACK.clone();

			// Copy mappings from potentially imported mappings file
			// JAVA: `loadedMappingTree.getDstNamespaces() != null` is always true — mapping-io
			// 0.8.0 never returns null there (PORTING.md 19n `get_dst_namespaces`).
			if let Some(loaded_mapping_tree) = &self.loaded_mapping_tree {
				let _dst_namespaces: JList<JStr> = loaded_mapping_tree.get_dst_namespaces();
				loaded_mapping_tree.accept_mapping_visitor(&mut mapping_tree)?;
			}

			mapping_tree.visit_header()?;
			mapping_tree.visit_namespaces(&src_namespace, &[dst_namespace.clone()])?;
			mapping_tree.visit_content()?;

			let dot = JStr::from(".");
			let slash = JStr::from("/");
			let classes: Vec<ClassId> = root.get_classes().to_vec();
			for cls in classes {
				let class_info: ClassInfoId = ClassNode::get_class_info(root, cls);
				let class_path: JStr = ClassInfo::make_raw_full_name(root, class_info).replace(&dot, &slash);
				let raw_class_name: JStr = ClassInfo::get_raw_name(root, class_info).clone();

				if ClassInfo::has_alias(root, class_info)
					&& ClassInfo::get_alias_short_name(root, class_info) != ClassInfo::get_short_name(root, class_info)
					&& mapped_classes.contains(&raw_class_name)
				{
					mapping_tree.visit_class(&class_path)?;
					let mut alias: JStr = ClassInfo::make_alias_raw_full_name(root, class_info).replace(&dot, &slash);

					let default_package_name = JStr::from(DEFAULT_PACKAGE_NAME);
					if alias.starts_with(&default_package_name) {
						alias = alias.substring_from((default_package_name.len_utf16() as i32).wrapping_add(1));
					}
					mapping_tree.visit_dst_name(MappedElementKind::Class, 0, &alias)?;
				}
				if comments.contains_key(&raw_class_name) {
					mapping_tree.visit_class(&class_path)?;
					mapping_tree.visit_comment(
						MappedElementKind::Class,
						comments.get(&raw_class_name).expect("NPE: comments.get(rawClassName)"),
					)?;
				}

				let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
				for fld in fields {
					let field_info: FieldInfoId = FieldNode::get_field_info(root, fld);
					let fld_key: JStr = raw_class_name.concat(&FieldInfo::get_short_id(root, field_info));
					if FieldInfo::has_alias(root, field_info) && mapped_fields.contains(&fld_key) {
						self.visit_field(
							&mut mapping_tree,
							&class_path,
							&FieldInfo::get_name(root, field_info),
							&type_gen::signature(&FieldInfo::get_type(root, field_info)),
						)?;
						mapping_tree.visit_dst_name(MappedElementKind::Field, 0, &FieldInfo::get_alias(root, field_info))?;
					}
					if comments.contains_key(&fld_key) {
						self.visit_field(
							&mut mapping_tree,
							&class_path,
							&FieldInfo::get_name(root, field_info),
							&type_gen::signature(&FieldInfo::get_type(root, field_info)),
						)?;
						mapping_tree.visit_comment(
							MappedElementKind::Field,
							comments.get(&fld_key).expect("NPE: comments.get(fieldKey)"),
						)?;
					}
				}

				let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
				for mth in methods {
					let method_info: MethodInfoId = MethodNode::get_method_info(root, mth);
					let method_name: JStr = MethodInfo::get_name(root, method_info);
					let method_short_id: JStr = MethodInfo::get_short_id(root, method_info).clone();
					let method_desc: JStr = method_short_id.substring_from(method_name.len_utf16() as i32);
					let mth_key: JStr = raw_class_name.concat(&method_short_id);
					if MethodInfo::has_alias(root, method_info) && mapped_methods.contains(&mth_key) {
						self.visit_method(&mut mapping_tree, &class_path, &method_name, &method_desc)?;
						mapping_tree.visit_dst_name(MappedElementKind::Method, 0, &MethodInfo::get_alias(root, method_info))?;
					}
					if comments.contains_key(&mth_key) {
						self.visit_method(&mut mapping_tree, &class_path, &method_name, &method_desc)?;
						mapping_tree.visit_comment(
							MappedElementKind::Method,
							comments.get(&mth_key).expect("NPE: comments.get(methodKey)"),
						)?;
					}

					if !methods_with_mapped_elements.contains(&mth_key) {
						continue;
					}
					// `collectArgNodes` and `VariablesUtils.collect` touch the method body and the
					// class code: run them with the class unit checked out.
					root.with_class_unit(cls, |cx: &mut Ctx<'_>| -> JResult<()> {
						// Method args
						let mut lvt_index: i32 = if MethodNode::get_access_flags(&*cx.root, mth).is_static() { 0 } else { 1 };
						let args: JList<VarNodeRef> = MethodNode::collect_arg_nodes(cx, mth);
						for arg in args.iter() {
							let mut lv_index: Option<i32> =
								dalvik_to_java_bytecode_utils::get_method_arg_lv_index_var_node(cx, arg);
							if lv_index.is_none() {
								lv_index = Some(-1);
							}
							let key: JStr =
								mth_key.concat(&jadx_code_ref::for_var_int_int(arg.get_reg(), arg.get_ssa()).to_jstring());
							if mapped_method_args_and_vars.contains_key(&key) {
								let arg_position: i32 = index_of(&*cx.root, &args, arg);
								self.visit_method_arg(
									&mut mapping_tree,
									&class_path,
									&method_name,
									&method_desc,
									arg_position,
									lv_index.expect("NPE: unboxing lvIndex"),
								)?;
								match mapped_method_args_and_vars.get(&key).expect("NPE: mappedMethodArgsAndVars.get(key)") {
									Some(new_name) => {
										mapping_tree.visit_dst_name(MappedElementKind::MethodArg, 0, new_name)?;
									}
									None => todo!(
										"MappingExporter.java:172: visitDstName with a null new name needs MappingVisitor::visit_dst_name(Option<&JStr>)"
									),
								}
								mapped_method_args_and_vars.remove(&key);
							}
							lvt_index = lvt_index.wrapping_add(1);
							// Not checking for comments since method args can't have any
						}
						// Method vars
						for info in variables_utils::collect(cx, mth) {
							let var: &VarNodeRef = info.get_var();
							let start_op_idx: i32 = info.get_start_op_idx();
							let end_op_idx: i32 = info.get_end_op_idx();
							let lv_index: i32 = dalvik_to_java_bytecode_utils::get_method_var_lv_index_var_node(cx, var);
							let mut key: JStr =
								mth_key.concat(&jadx_code_ref::for_var_int_int(var.get_reg(), var.get_ssa()).to_jstring());
							if mapped_method_args_and_vars.contains_key(&key) {
								self.visit_method_var(
									&mut mapping_tree,
									&class_path,
									&method_name,
									&method_desc,
									lvt_index,
									lv_index,
									start_op_idx,
									end_op_idx,
								)?;
								match mapped_method_args_and_vars.get(&key).expect("NPE: mappedMethodArgsAndVars.get(key)") {
									Some(new_name) => {
										mapping_tree.visit_dst_name(MappedElementKind::MethodVar, 0, new_name)?;
									}
									None => todo!(
										"MappingExporter.java:188: visitDstName with a null new name needs MappingVisitor::visit_dst_name(Option<&JStr>)"
									),
								}
							}
							key = mth_key.concat(&jadx_code_ref::for_insn(start_op_idx).to_jstring());
							if comments.contains_key(&key) {
								self.visit_method_var(
									&mut mapping_tree,
									&class_path,
									&method_name,
									&method_desc,
									lvt_index,
									lv_index,
									start_op_idx,
									end_op_idx,
								)?;
								mapping_tree.visit_comment(
									MappedElementKind::MethodVar,
									comments.get(&key).expect("NPE: comments.get(key)"),
								)?;
							}
							lvt_index = lvt_index.wrapping_add(1);
						}
						Ok(())
					})?;
				}
			}
			// write file as late as possible because a mapping collection can fail with exception
			if mapping_format.has_single_file() {
				file_utils::delete_file_if_exists(path)?;
				file_utils::make_dirs_for_file_path(path);
				files::create_file(path)?;
			} else {
				file_utils::make_dirs_path(Some(path));
			}
			// Write file
			// JAVA: `MappingWriter.create` returning null makes `accept(null, ..)` throw an NPE
			let mut writer = mapping_writer::create_path_mapping_format(path, mapping_format)?
				.expect("NPE: MappingWriter.create(path, mappingFormat) returned null");
			mapping_tree.accept_mapping_visitor_visit_order(&mut *writer, &VisitOrder::create_by_name())?;
			mapping_tree.visit_end()?;
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				// JAVA: LOG.error("Failed to save deobfuscation map file '{}'", path.toAbsolutePath(), e);
				tracing::error!(
					error = %e,
					"Failed to save deobfuscation map file '{}'",
					path.to_absolute_path().to_jstring()
				);
			}
			// JAVA: non-Exception Throwables (Errors) are not caught.
			Err(e) => throw(e),
		}
	}

	/// Java `private void visitField(VisitableMappingTree tree, String classPath, String srcName, String srcDesc) throws IOException`.
	fn visit_field(&self, tree: &mut VisitableMappingTree, class_path: &JStr, src_name: &JStr, src_desc: &JStr) -> JResult<()> {
		tree.visit_class(class_path)?;
		tree.visit_field(src_name, Some(src_desc))?;
		Ok(())
	}

	/// Java `private void visitMethod(VisitableMappingTree tree, String classPath, String srcName, String srcDesc) throws IOException`.
	fn visit_method(&self, tree: &mut VisitableMappingTree, class_path: &JStr, src_name: &JStr, src_desc: &JStr) -> JResult<()> {
		tree.visit_class(class_path)?;
		tree.visit_method(src_name, Some(src_desc))?;
		Ok(())
	}

	/// Java `private void visitMethodArg(VisitableMappingTree tree, String classPath, String methodSrcName,
	/// String methodSrcDesc, int argPosition, int lvIndex) throws IOException`.
	fn visit_method_arg(
		&self,
		tree: &mut VisitableMappingTree,
		class_path: &JStr,
		method_src_name: &JStr,
		method_src_desc: &JStr,
		arg_position: i32,
		lv_index: i32,
	) -> JResult<()> {
		self.visit_method(tree, class_path, method_src_name, method_src_desc)?;
		tree.visit_method_arg(arg_position, lv_index, None)?;
		Ok(())
	}

	/// Java `private void visitMethodVar(VisitableMappingTree tree, String classPath, String methodSrcName,
	/// String methodSrcDesc, int lvtIndex, int lvIndex, int startOpIdx, int endOpIdx) throws IOException`.
	#[allow(clippy::too_many_arguments)]
	fn visit_method_var(
		&self,
		tree: &mut VisitableMappingTree,
		class_path: &JStr,
		method_src_name: &JStr,
		method_src_desc: &JStr,
		lvt_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
	) -> JResult<()> {
		self.visit_method(tree, class_path, method_src_name, method_src_desc)?;
		tree.visit_method_var(lvt_index, lv_index, start_op_idx, end_op_idx, None)?;
		Ok(())
	}
}

/// Java `args.indexOf(arg)` (`List.indexOf`: first index `i` with `arg.equals(args.get(i))`,
/// `VarNode.equals`), else -1.
fn index_of(root: &RootNode, args: &[VarNodeRef], arg: &VarNodeRef) -> i32 {
	for (i, a) in args.iter().enumerate() {
		if arg.java_equals(root, a) {
			return i as i32;
		}
	}
	-1
}
