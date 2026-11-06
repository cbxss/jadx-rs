// Ported from jadx-core/src/main/java/jadx/api/metadata/ICodeNodeRef.java

use crate::api::metadata::annotations::var_node::VarNodeRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, FieldId, MethodId, PackageId};
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public interface ICodeNodeRef extends ICodeAnnotation`.
///
/// TYPES.tsv `ref-enum` (`CodeNodeRef`): the interface is a closed sum of its implementors
/// (PORTING.md: interface as closed sum -> enum). `NotificationAttrNode` is abstract, so its
/// concrete implementors `ClassNode`, `FieldNode` and `MethodNode` are the variants. Variant
/// shapes follow OWNERSHIP.tsv `NodeDeclareRef.node`: root arena IDs, and `VarNodeRef` for
/// `VarNode` (detached shared handle).
///
/// No `PartialEq` is derived: Java `equals`, `hashCode` and `toString` are per implementor and
/// read the root (`ClassInfo`/`MethodInfo`/`FieldInfo` data), so they are the root-taking
/// `java_equals`, `java_hash` and `to_jstring` below, dispatching to each implementor's logic.
#[derive(Clone)]
pub enum CodeNodeRef {
	/// `ClassNode`
	Class(ClassId),
	/// `MethodNode`
	Method(MethodId),
	/// `FieldNode`
	Field(FieldId),
	/// `PackageNode`
	Pkg(PackageId),
	/// `VarNode`
	Var(VarNodeRef),
}

impl ICodeAnnotation for CodeNodeRef {
	/// Java `ICodeAnnotation.getAnnType()` (inherited by `ICodeNodeRef`). Each implementor returns
	/// one constant: `ClassNode` CLASS, `FieldNode` FIELD, `MethodNode` METHOD, `PackageNode` PKG,
	/// `VarNode` VAR.
	fn get_ann_type(&self) -> AnnType {
		match self {
			CodeNodeRef::Class(_) => AnnType::CLASS,
			CodeNodeRef::Method(_) => AnnType::METHOD,
			CodeNodeRef::Field(_) => AnnType::FIELD,
			CodeNodeRef::Pkg(_) => AnnType::PKG,
			CodeNodeRef::Var(_) => AnnType::VAR,
		}
	}

	/// Java `getClass().getName()` of the implementor.
	fn java_class_name(&self) -> &'static str {
		match self {
			CodeNodeRef::Class(_) => "jadx.core.dex.nodes.ClassNode",
			CodeNodeRef::Method(_) => "jadx.core.dex.nodes.MethodNode",
			CodeNodeRef::Field(_) => "jadx.core.dex.nodes.FieldNode",
			CodeNodeRef::Pkg(_) => "jadx.core.dex.nodes.PackageNode",
			CodeNodeRef::Var(_) => "jadx.api.metadata.annotations.VarNode",
		}
	}
}

impl CodeNodeRef {
	/// Java `int getDefPosition()`. Dispatches to the implementor. `ClassNode`, `FieldNode`,
	/// `MethodNode` and `PackageNode` inherit it from `LineAttrNode.defPosition`; `VarNode`
	/// reads its own `defPos`.
	pub fn get_def_position(&self, root: &RootNode) -> i32 {
		match self {
			CodeNodeRef::Class(id) => root.arenas.classes[*id].get_def_position(),
			CodeNodeRef::Method(id) => root.arenas.methods[*id].get_def_position(),
			CodeNodeRef::Field(id) => root.arenas.fields[*id].get_def_position(),
			CodeNodeRef::Pkg(id) => root.arenas.packages[*id].get_def_position(),
			CodeNodeRef::Var(var) => var.get_def_position(),
		}
	}

	/// Java `void setDefPosition(int pos)`. The receiver is a reference, so the enum itself is
	/// not mutated: the arena object is written through `root`, and `VarNode` is a shared
	/// handle whose `defPos` is mutated in place (TYPES.tsv `VarNode`: shared-mutable).
	pub fn set_def_position(&self, root: &mut RootNode, pos: i32) {
		match self {
			CodeNodeRef::Class(id) => root.arenas.classes[*id].set_def_position(pos),
			CodeNodeRef::Method(id) => root.arenas.methods[*id].set_def_position(pos),
			CodeNodeRef::Field(id) => root.arenas.fields[*id].set_def_position(pos),
			CodeNodeRef::Pkg(id) => root.arenas.packages[*id].set_def_position(pos),
			CodeNodeRef::Var(var) => var.set_def_position(pos),
		}
	}

	/// Java `equals(Object o)` as called through the interface (`ann.equals(cls)`): dispatches to
	/// the implementor's `equals`. An `instanceof` check that fails (different implementor) gives
	/// `false`.
	pub fn java_equals(&self, root: &RootNode, o: &CodeNodeRef) -> bool {
		match (self, o) {
			(CodeNodeRef::Class(a), CodeNodeRef::Class(b)) => {
				// ClassNode.equals: this == o, then clsInfo.equals(other.clsInfo)
				if a == b {
					return true;
				}
				let a_info = root.arenas.classes[*a].cls_info;
				let b_info = root.arenas.classes[*b].cls_info;
				ClassInfo::java_equals(root, a_info, Some(b_info))
			}
			(CodeNodeRef::Method(a), CodeNodeRef::Method(b)) => {
				method_node_java_equals(root, *a, *b)
			}
			(CodeNodeRef::Field(a), CodeNodeRef::Field(b)) => {
				// FieldNode.equals: this == obj, then fieldInfo.equals(other.fieldInfo)
				if a == b {
					return true;
				}
				let a_info = root.arenas.fields[*a].field_info;
				let b_info = root.arenas.fields[*b].field_info;
				FieldInfo::java_equals(root, a_info, b_info)
			}
			(CodeNodeRef::Pkg(a), CodeNodeRef::Pkg(b)) => {
				// PackageNode.equals: this == o, then pkgInfo.equals(other.pkgInfo)
				if a == b {
					return true;
				}
				root.arenas.packages[*a].pkg_info == root.arenas.packages[*b].pkg_info
			}
			(CodeNodeRef::Var(a), CodeNodeRef::Var(b)) => {
				// VarNode.equals: getReg() == && getSsa() == && getMth().equals(other.getMth())
				a.get_reg() == b.get_reg()
					&& a.get_ssa() == b.get_ssa()
					&& method_node_java_equals(root, a.get_mth(), b.get_mth())
			}
			// JAVA: `o instanceof <this implementor>` is false for every other variant
			_ => false,
		}
	}

	/// Java `hashCode()` of the implementor. `ClassNode`, `MethodNode`, `FieldNode` and
	/// `PackageNode` return their info's hash; `VarNode` mixes reg, ssa and the method's hash.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		match self {
			CodeNodeRef::Class(id) => {
				ClassInfo::java_hash(root, root.arenas.classes[*id].cls_info)
			}
			CodeNodeRef::Method(id) => {
				MethodInfo::java_hash(root, root.arenas.methods[*id].mth_info)
			}
			CodeNodeRef::Field(id) => {
				FieldInfo::java_hash(root, root.arenas.fields[*id].field_info)
			}
			CodeNodeRef::Pkg(id) => root.arenas.packages[*id].pkg_info.java_hash(),
			CodeNodeRef::Var(var) => {
				// VarNode.hashCode: h = 31 * getReg() + getSsa(); return 31 * h + mth.hashCode()
				let h = 31_i32.wrapping_mul(var.get_reg()).wrapping_add(var.get_ssa());
				let mth_hash = MethodInfo::java_hash(
					root,
					root.arenas.methods[var.get_mth()].mth_info,
				);
				31_i32.wrapping_mul(h).wrapping_add(mth_hash)
			}
		}
	}

	/// Java `toString()` of the implementor, with Java's exact text (it reaches output).
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		match self {
			// ClassNode.toString: clsInfo.getFullName()
			CodeNodeRef::Class(id) => {
				ClassInfo::get_full_name(root, root.arenas.classes[*id].cls_info)
			}
			CodeNodeRef::Method(id) => {
				// MethodNode.toString: parentClass + "." + mthInfo.getName()
				//   + '(' + Utils.listToString(argTypes) + "):" + retType
				let node = &root.arenas.methods[*id];
				let parent_info = root.arenas.classes[node.parent_class].cls_info;
				let mut sb = JStrBuilder::new();
				sb.append(&ClassInfo::get_full_name(root, parent_info));
				sb.append_str(".");
				sb.append(&MethodInfo::get_name(root, node.mth_info));
				sb.append_char('(' as u16);
				// JAVA: Utils.listToString(argTypes) — ", "-joined Objects.toString of each
				for (i, arg_type) in crate::core::dex::nodes::method_node::MethodNode::get_arg_types(root, *id).iter().enumerate() {
					if i > 0 {
						sb.append_str(", ");
					}
					sb.append(&arg_type.to_jstring());
				}
				sb.append_str("):");
				sb.append(&node.ret_type.to_jstring());
				sb.build()
			}
			CodeNodeRef::Field(id) => {
				// FieldNode.toString: fieldInfo.getDeclClass() + "." + fieldInfo.getName()
				//   + " :" + type
				let node = &root.arenas.fields[*id];
				let decl_class = FieldInfo::get_decl_class(root, node.field_info);
				let mut sb = JStrBuilder::new();
				sb.append(&ClassInfo::to_jstring(root, decl_class));
				sb.append_str(".");
				sb.append(&FieldInfo::get_name(root, node.field_info));
				sb.append_str(" :");
				sb.append(&node.type_.to_jstring());
				sb.build()
			}
			// PackageNode.toString: getPkgInfo().getFullName()
			CodeNodeRef::Pkg(id) => root.arenas.packages[*id].pkg_info.get_full_name(),
			// VarNode.toString: "VarNode{r" + reg + 'v' + ssa + '}'
			CodeNodeRef::Var(var) => {
				let mut sb = JStrBuilder::new();
				sb.append_str("VarNode{r");
				sb.append_str(&var.get_reg().to_string());
				sb.append_char('v' as u16);
				sb.append_str(&var.get_ssa().to_string());
				sb.append_char('}' as u16);
				sb.build()
			}
		}
	}
}

crate::java_to_string_root!(CodeNodeRef);

/// Java `MethodNode.equals(Object obj)`: `this == obj`, then `mthInfo.equals(other.mthInfo)`.
/// Also the `mth.equals(other.mth)` step of `VarNode.equals`.
fn method_node_java_equals(root: &RootNode, a: MethodId, b: MethodId) -> bool {
	if a == b {
		return true;
	}
	let a_info = root.arenas.methods[a].mth_info;
	let b_info = root.arenas.methods[b].mth_info;
	MethodInfo::java_equals(root, a_info, Some(b_info))
}
