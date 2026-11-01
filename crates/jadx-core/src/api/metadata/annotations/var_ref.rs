// Ported from jadx-core/src/main/java/jadx/api/metadata/annotations/VarRef.java

use crate::api::metadata::annotations::var_node::VarNodeRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::MethodId;
use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::{JStr, JStrBuilder};

/// Java `public abstract class VarRef implements ICodeAnnotation`.
///
/// Variable reference by position of VarNode in code metadata. Because on creation position not
/// yet known, VarRef created using VarNode as a source of ref pos during serialization. On metadata
/// deserialization created with ref pos directly.
///
/// Value scope with identity equality (TYPES.tsv). Abstract base with two subclasses: one struct
/// with `kind: VarRefKind` (PORTING.md rule 2/5). The base has no fields of its own; `getRefPos()`
/// is abstract and dispatches on the kind. Stored as an annotation it is a
/// `Shared<dyn ICodeAnnotation>` (PORTING.md rule 9), which the callers build.
pub struct VarRef {
	pub(crate) kind: VarRefKind,
}

/// The subclasses of `VarRef`: `FixedVarRef` and `RelatedVarRef`.
pub enum VarRefKind {
	FixedVarRef(FixedVarRef),
	RelatedVarRef(RelatedVarRef),
}

impl VarRef {
	/// Java `public static VarRef fromPos(int refPos)`.
	pub fn from_pos(ref_pos: i32) -> VarRef {
		if ref_pos == 0 {
			crate::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Zero refPos");
		}
		FixedVarRef::new(ref_pos)
	}

	/// Java `public static VarRef fromVarNode(VarNode varNode)`.
	pub fn from_var_node(var_node: VarNodeRef) -> VarRef {
		RelatedVarRef::new(var_node)
	}

	/// Java `public abstract int getRefPos()`, dispatched to the subclass.
	pub fn get_ref_pos(&self) -> i32 {
		match &self.kind {
			VarRefKind::FixedVarRef(r) => r.get_ref_pos(),
			VarRefKind::RelatedVarRef(r) => r.get_ref_pos(),
		}
	}

	/// Java `toString()` (inherited by `FixedVarRef`; `RelatedVarRef` overrides it):
	/// `"VarRef{" + getRefPos() + '}'`. Takes `root` because the related override renders the
	/// method (`MethodNode.toString`).
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		if let VarRefKind::RelatedVarRef(r) = &self.kind {
			return r.to_jstring(root);
		}
		let mut sb = JStrBuilder::new();
		sb.append_str("VarRef{");
		sb.append_str(&self.get_ref_pos().to_string());
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl ICodeAnnotation for VarRef {
	/// Java `getAnnType()`.
	fn get_ann_type(&self) -> AnnType {
		AnnType::VAR_REF
	}

	/// Java `getClass().getName()` for the concrete subclass (nested class binary name).
	fn java_class_name(&self) -> &'static str {
		match &self.kind {
			VarRefKind::FixedVarRef(_) => "jadx.api.metadata.annotations.VarRef$FixedVarRef",
			VarRefKind::RelatedVarRef(_) => "jadx.api.metadata.annotations.VarRef$RelatedVarRef",
		}
	}
}

impl JavaToString for VarRef {
	/// `"" + obj` on a `VarRef` → `toString()`.
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(&*cx.root)
	}
}

/// Java `public static final class FixedVarRef extends VarRef`.
pub struct FixedVarRef {
	ref_pos: i32,
}

impl FixedVarRef {
	/// Java `public FixedVarRef(int refPos)`: the subclass constructor returns the base (PORTING.md
	/// rule 5).
	pub fn new(ref_pos: i32) -> VarRef {
		VarRef { kind: VarRefKind::FixedVarRef(FixedVarRef { ref_pos }) }
	}

	/// Java `getRefPos()`.
	pub fn get_ref_pos(&self) -> i32 {
		self.ref_pos
	}
}

/// Java `public static final class RelatedVarRef extends VarRef`.
pub struct RelatedVarRef {
	var_node: VarNodeRef,
}

impl RelatedVarRef {
	/// Java `public RelatedVarRef(VarNode varNode)`: the subclass constructor returns the base
	/// (PORTING.md rule 5). `VarNode` is a detached shared handle, so the reference aliases the
	/// node and `getRefPos()` reads its current `defPos` (OWNERSHIP.tsv `RelatedVarRef.varNode`).
	pub fn new(var_node: VarNodeRef) -> VarRef {
		VarRef { kind: VarRefKind::RelatedVarRef(RelatedVarRef { var_node }) }
	}

	/// Java `getRefPos()`: `varNode.getDefPosition()`.
	pub fn get_ref_pos(&self) -> i32 {
		self.var_node.get_def_position()
	}

	/// Java `toString()`: `"VarRef{" + varNode + ", name=" + varNode.getName() + ", mth="
	/// + varNode.getMth() + '}'`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("VarRef{");
		// `"" + varNode` → VarNode.toString(): "VarNode{r" + reg + 'v' + ssa + '}'
		sb.append(&CodeNodeRef::Var(self.var_node.clone()).to_jstring(root));
		sb.append_str(", name=");
		// `"" + varNode.getName()`: a nullable String, so null prints as "null"
		match self.var_node.get_name() {
			Some(name) => {
				sb.append(&name);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(", mth=");
		// `"" + varNode.getMth()` → MethodNode.toString()
		let mth: MethodId = self.var_node.get_mth();
		sb.append(&CodeNodeRef::Method(mth).to_jstring(root));
		sb.append_char('}' as u16);
		sb.build()
	}
}
