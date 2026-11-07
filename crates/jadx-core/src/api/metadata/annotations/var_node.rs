// Ported from jadx-core/src/main/java/jadx/api/metadata/annotations/VarNode.java

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use crate::api::metadata::annotations::var_ref::VarRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BodyRef, CodeVarId, MethodId, Shared, SsaVarId};
use crate::java::{JStr, JStrBuilder};

/// Java `VarNode` reference (TYPES.tsv: detached, `VarNodeRef = Arc<VarNodeData>`). Cloning the
/// `Arc` copies the Java reference; `Arc::ptr_eq` is Java `==`. `name` and `defPos` are mutated
/// after sharing (CodeVar cache, `RelatedVarRef`, metadata), so they are interior-mutable.
pub type VarNodeRef = Arc<VarNodeData>;

/// Java `public class VarNode implements ICodeNodeRef`.
///
/// Variable info
pub struct VarNodeData {
	mth: MethodId,
	reg: i32,
	ssa: i32,
	// JAVA: nullable. `VarNode(mth, ssaVar)` stores `codeVar.getType()`, which is null until type
	// inference sets it (CodeVar.java:11): a method whose type inference threw still gets VarNodes
	// in simple-mode codegen (PORTING.md 28 h).
	type_: Option<ArgType>,
	name: Mutex<Option<JStr>>,
	def_pos: AtomicI32,
	// JAVA: `private final VarRef varRef = VarRef.fromVarNode(this)`. Storing it here would make a
	// strong `Arc` cycle (`RelatedVarRef` holds a strong `VarNodeRef`) that never gets freed, so
	// `get_var_ref` builds the same `RelatedVarRef(this)` each time it is called. Nothing in Java
	// compares two `VarRef`s with `==` (the only caller is `InsnGen` via `getRef` →
	// `attachAnnotation`), so the output is the same.
}

/// Java `@Nullable public static VarNode get(MethodNode mth, RegisterArg reg)`.
pub fn get_method_node_register_arg(cx: &mut Ctx<'_>, mth: MethodId, reg: ArgId) -> Option<VarNodeRef> {
	let ssa_var = RegisterArg::get_s_var(cx, reg);
	let Some(ssa_var) = ssa_var else {
		return None;
	};
	get_method_node_ssa_var(cx, mth, ssa_var)
}

/// Java `@Nullable public static VarNode get(MethodNode mth, CodeVar codeVar)`.
///
/// `codeVar.getAnySsaVar()` can belong to another method body of the unit (CodeVar is shared
/// across bodies), so the SSA var is read in a context for its own body.
pub fn get_method_node_code_var(cx: &mut Ctx<'_>, mth: MethodId, code_var: CodeVarId) -> Option<VarNodeRef> {
	let any_ssa_var: BodyRef<SsaVarId> = CodeVar::get_any_ssa_var(cx, code_var);
	// JAVA: the SSAVar object reference is always valid; a BodyRef must still match its body
	assert!(cx.body_of(any_ssa_var.mth).epoch == any_ssa_var.epoch, "stale BodyRef<SsaVarId> in CodeVar.ssaVars");
	let mut ssa_cx = cx.for_mth(any_ssa_var.mth);
	get_method_node_ssa_var(&mut ssa_cx, mth, any_ssa_var.id)
}

/// Java `@Nullable public static VarNode get(MethodNode mth, SSAVar ssaVar)`.
/// `ssa_var` lives in the body of `cx.mth`.
pub fn get_method_node_ssa_var(cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) -> Option<VarNodeRef> {
	let code_var = SSAVar::get_code_var(cx, ssa_var);
	if CodeVar::is_this(cx, code_var) {
		return None;
	}
	let cached_var_node = CodeVar::get_cached_var_node(cx, code_var);
	if let Some(cached_var_node) = cached_var_node {
		return Some(cached_var_node);
	}
	let new_var_node = VarNodeData::new_method_node_ssa_var(cx, mth, ssa_var);
	CodeVar::set_cached_var_node(cx, code_var, Some(new_var_node.clone()));
	Some(new_var_node)
}

/// Java `@Nullable public static ICodeAnnotation getRef(MethodNode mth, RegisterArg reg)`.
pub fn get_ref(cx: &mut Ctx<'_>, mth: MethodId, reg: ArgId) -> Option<Shared<dyn ICodeAnnotation>> {
	let var_node = get_method_node_register_arg(cx, mth, reg);
	let Some(var_node) = var_node else {
		return None;
	};
	Some(Shared::new(VarNodeData::get_var_ref(&var_node)).upcast(|a| a as _))
}

impl VarNodeData {
	/// Java `protected VarNode(MethodNode mth, SSAVar ssaVar)`. `ssa_var` lives in the body of
	/// `cx.mth`.
	pub(crate) fn new_method_node_ssa_var(cx: &Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) -> VarNodeRef {
		let reg_num = SSAVar::get_reg_num(cx, ssa_var);
		let version = SSAVar::get_version(cx, ssa_var);
		let code_var = SSAVar::get_code_var(cx, ssa_var);
		// JAVA: CodeVar.type is null until type inference sets it; stored as is (no throw here)
		let type_ = CodeVar::get_type(cx, code_var);
		let name = CodeVar::get_name(cx, code_var);
		Self::new_method_node_int_int_arg_type_string(mth, reg_num, version, type_, name)
	}

	/// Java `public VarNode(MethodNode mth, int reg, int ssa, ArgType type, String name)`.
	/// `type_` and `name` are nullable (Java passes `codeVar.getType()` / `codeVar.getName()`,
	/// which can be null).
	pub fn new_method_node_int_int_arg_type_string(
		mth: MethodId,
		reg: i32,
		ssa: i32,
		type_: Option<ArgType>,
		name: Option<JStr>,
	) -> VarNodeRef {
		Arc::new(VarNodeData {
			mth,
			reg,
			ssa,
			type_,
			name: Mutex::new(name),
			def_pos: AtomicI32::new(0),
		})
	}

	/// Java `public MethodNode getMth()`.
	pub fn get_mth(&self) -> MethodId {
		self.mth
	}

	/// Java `public int getReg()`.
	pub fn get_reg(&self) -> i32 {
		self.reg
	}

	/// Java `public int getSsa()`.
	pub fn get_ssa(&self) -> i32 {
		self.ssa
	}

	/// Java `public ArgType getType()` (nullable, see the field).
	pub fn get_type(&self) -> Option<ArgType> {
		self.type_.clone()
	}

	/// Java `@Nullable public String getName()`.
	pub fn get_name(&self) -> Option<JStr> {
		self.name.lock().unwrap_or_else(|e| e.into_inner()).clone()
	}

	/// Java `public void setName(String name)`. Nullable: `JavaVariable.removeAlias` passes null.
	pub fn set_name(&self, name: Option<JStr>) {
		*self.name.lock().unwrap_or_else(|e| e.into_inner()) = name;
	}

	/// Java `public VarRef getVarRef()`: `VarRef.fromVarNode(this)` (see the note on the
	/// struct about the `varRef` field).
	pub fn get_var_ref(this: &VarNodeRef) -> VarRef {
		VarRef::from_var_node(this.clone())
	}

	/// Java `getDefPosition()` (ICodeNodeRef).
	pub fn get_def_position(&self) -> i32 {
		self.def_pos.load(Ordering::Relaxed)
	}

	/// Java `setDefPosition(int pos)` (ICodeNodeRef).
	pub fn set_def_position(&self, pos: i32) {
		self.def_pos.store(pos, Ordering::Relaxed);
	}

	// Java `getAnnType()`: in `impl ICodeAnnotation for VarNodeData` below.

	/// Java `hashCode()`.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		let h = 31_i32.wrapping_mul(self.get_reg()).wrapping_add(self.get_ssa());
		31_i32.wrapping_mul(h).wrapping_add(MethodNode::java_hash(root, self.mth))
	}

	/// Java `equals(Object o)`. Callers compare with another `VarNode`; a different
	/// `ICodeNodeRef` implementor is the `instanceof` failure handled in `CodeNodeRef::java_equals`.
	pub fn java_equals(&self, root: &RootNode, o: &VarNodeData) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		let other = o;
		self.get_reg() == other.get_reg()
			&& self.get_ssa() == other.get_ssa()
			&& MethodNode::java_equals(root, self.get_mth(), other.get_mth())
	}

	/// Java `toString()`: `"VarNode{r" + reg + 'v' + ssa + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("VarNode{r");
		sb.append_str(&self.reg.to_string());
		sb.append_char('v' as u16);
		sb.append_str(&self.ssa.to_string());
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl ICodeAnnotation for VarNodeData {
	/// Java `getAnnType()`.
	fn get_ann_type(&self) -> AnnType {
		AnnType::VAR
	}

	/// Java `getClass().getName()`.
	fn java_class_name(&self) -> &'static str {
		"jadx.api.metadata.annotations.VarNode"
	}
}

crate::java_to_string_no_cx!(VarNodeData);
