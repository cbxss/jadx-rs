// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/rename/UserRenames.java

use crate::api::data::i_code_rename::ICodeRename;
use crate::api::data::i_java_node_ref::RefType;
use crate::api::data::i_rename_node::IRenameNode;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::string_utils;
use crate::ir::ids::ClassId;
use crate::ir::Shared;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::list::JList;
use crate::java::util::HashMap;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(UserRenames.class);` -> `tracing`

// Java `public class UserRenames`: only static members, ported as free functions.

/// Java `public static void apply(RootNode root)`.
pub fn apply(root: &mut RootNode) {
	let code_data = root.get_args().get_code_data();
	let code_data = match code_data {
		Some(code_data) if !code_data.get().get_renames().is_empty() => code_data,
		_ => return,
	};
	// Snapshot of the rename handles (same element objects as the code-data list); the guard is not
	// held across calls that mutate root.
	let all_renames: Vec<Shared<dyn ICodeRename>> = code_data.get().get_renames().to_vec();
	// InfoStorage infoStorage = root.getInfoStorage(); re-fetched from root on each use below.

	// .filter(r -> r.getCodeRef() == null && r.getNodeRef().getType() != IJavaNodeRef.RefType.PKG)
	// .collect(Collectors.groupingBy(r -> r.getNodeRef().getDeclaringClass()))
	let mut grouped: HashMap<JStr, JList<Shared<dyn ICodeRename>>> = HashMap::new();
	for r in &all_renames {
		let key = {
			let rg = r.get();
			// null != PKG is true in Java, so a null type passes the filter.
			if !(rg.get_code_ref().is_none() && rg.get_node_ref().get_type() != Some(RefType::PKG)) {
				continue;
			}
			rg.get_node_ref()
				.get_declaring_class()
				.expect("NPE: element cannot be mapped to a null key")
		};
		grouped.compute_if_absent(key, |_| JList::new()).add(r.clone());
	}

	// .forEach((clsRawName, renames) -> { ... })
	for (cls_raw_name, renames) in grouped.iter() {
		let cls_info = root.get_info_storage().get_cls(&arg_type::object(cls_raw_name));
		if let Some(cls_info) = cls_info {
			let cls = root.resolve_class_class_info(cls_info);
			if let Some(cls) = cls {
				for rename in renames.iter() {
					apply_rename(root, cls, rename);
				}
				continue; // Java: `return;` from the lambda
			}
		}
		tracing::warn!("Class info with reference '{}' not found", cls_raw_name);
	}
	apply_pkg_renames(root, &all_renames);
}

/// Java `private static void applyRename(ClassNode cls, ICodeRename rename)`.
fn apply_rename(root: &mut RootNode, cls: ClassId, rename: &Shared<dyn ICodeRename>) {
	// IJavaNodeRef nodeRef = rename.getNodeRef(); values read up front, guard released before calls.
	let (ref_type, short_id, node_ref_str, new_name, code_ref_is_null) = {
		let rg = rename.get();
		let node_ref = rg.get_node_ref();
		(
			node_ref.get_type(),
			node_ref.get_short_id(),
			node_ref.to_jstring(),
			rg.get_new_name(),
			rg.get_code_ref().is_none(),
		)
	};
	// switch (nodeRef.getType()): switch on a null enum throws NPE.
	match ref_type.expect("NPE: switch on null IJavaNodeRef.RefType") {
		RefType::CLASS => {
			ClassNode::rename(root, cls, new_name.expect("NPE: ICodeRename.getNewName() is null"));
		}

		RefType::FIELD => {
			// searchFieldByShortId(null): `shortId.equals(null)` is false for every field -> null.
			let field_node = match &short_id {
				Some(short_id) => ClassNode::search_field_by_short_id(root, cls, short_id),
				None => None,
			};
			match field_node {
				None => {
					let field_name = string_utils::get_prefix(
						short_id.as_ref().expect("NPE: StringUtils.getPrefix(null, \":\")"),
						&JStr::from(":"),
					);
					// cls.getFields().stream().filter(..).map(..).collect(Collectors.joining())
					let fields: Vec<_> = ClassNode::get_fields(root, cls).to_vec();
					let mut field_sign = JStrBuilder::new();
					for f in fields {
						let f_info = FieldNode::get_field_info(root, f);
						// FieldInfo.getName().equals(fieldName): false when fieldName is null.
						let matches = match &field_name {
							Some(field_name) => FieldInfo::get_name(root, f_info) == *field_name,
							None => false,
						};
						if matches {
							field_sign.append(&FieldInfo::get_short_id(root, f_info));
						}
					}
					let field_sign = field_sign.build();
					tracing::warn!(
						"Field reference not found: {}. Fields with same name: {}",
						node_ref_str,
						field_sign
					);
				}
				Some(field_node) => {
					// JAVA: fieldNode.rename(null) stores a null alias (no throw; PORTING.md 28 h)
					FieldNode::rename(root, field_node, new_name);
				}
			}
		}

		RefType::METHOD => {
			// searchMethodByShortId(null): `shortId.equals(null)` is false for every method -> null.
			let mth = match &short_id {
				Some(short_id) => ClassNode::search_method_by_short_id(root, cls, short_id),
				None => None,
			};
			match mth {
				None => {
					tracing::warn!("Method reference not found: {}", node_ref_str);
				}
				Some(mth) => {
					// IJavaCodeRef codeRef = rename.getCodeRef();
					if code_ref_is_null {
						// JAVA: mth.rename(null) stores a null alias (no throw; PORTING.md 28 h)
						MethodNode::rename(root, mth, new_name);
					}
				}
			}
		}

		// Java switch has no PKG case: falls through doing nothing.
		RefType::PKG => {}
	}
}

/// Java `private static void applyPkgRenames(RootNode root, List<ICodeRename> renames)`.
fn apply_pkg_renames(root: &mut RootNode, renames: &[Shared<dyn ICodeRename>]) {
	for pkg_rename in renames {
		let (is_pkg, pkg_full_name, new_name) = {
			let rg = pkg_rename.get();
			let node_ref = rg.get_node_ref();
			(node_ref.get_type() == Some(RefType::PKG), node_ref.get_declaring_class(), rg.get_new_name())
		};
		// .filter(r -> r.getNodeRef().getType() == IJavaNodeRef.RefType.PKG)
		if !is_pkg {
			continue;
		}
		// root.resolvePackage(pkgFullName): pkgMap.get(null) on a java HashMap returns null.
		let pkg_node = match &pkg_full_name {
			Some(name) => root.resolve_package_string(name),
			None => None,
		};
		match pkg_node {
			None => {
				let name_str = match &pkg_full_name {
					Some(name) => name.clone(),
					None => JStr::from("null"),
				};
				tracing::warn!("Package for rename not found: {}", name_str);
			}
			Some(pkg_node) => {
				<PackageNode as IRenameNode>::rename_string(
					root,
					pkg_node,
					new_name.expect("NPE: ICodeRename.getNewName() is null"),
				);
			}
		}
	}
}
