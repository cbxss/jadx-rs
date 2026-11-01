// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/SSAVar.java

use std::borrow::Cow;
use std::cmp::Ordering;

use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::nodes::reg_debug_info_attr::RegDebugInfoAttr;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::typeinference::type_info::TypeInfo;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::string_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BodyRef, CodeVarId, InsnId, MethodId, SsaVarId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::util::HashSet;
use crate::java::{ArrayListItr, JList, JStr, JStrBuilder, JavaHash};

// Java LOG is represented by the tracing call at its original use site.
const SSA_VAR_COMPARATOR: fn(&Ctx<'_>, SsaVarId, SsaVarId) -> Ordering = |cx, a, b| {
    SSAVar::get_reg_num(cx, a)
        .cmp(&SSAVar::get_reg_num(cx, b))
        .then_with(|| SSAVar::get_version(cx, a).cmp(&SSAVar::get_version(cx, b)))
};

pub struct SSAVar {
    reg_num: i32,
    version: i32,

    assign: ArgId,
    use_list: JList<ArgId>,
    used_in_phi: Option<JList<InsnId>>,

    pub(crate) type_info: TypeInfo,

    // Set in InitCodeVariables pass.
    code_var: Option<CodeVarId>,
}

impl SSAVar {
    pub fn new(cx: &mut Ctx<'_>, reg_num: i32, v: i32, assign: ArgId) -> SsaVarId {
        let type_info = TypeInfo::new();
        let this = cx.body_mut().ssa_vars.alloc(Self {
            reg_num,
            version: v,
            assign,
            use_list: JList::with_capacity(2),
            used_in_phi: None,
            type_info,
            code_var: None,
        });
        RegisterArg::set_s_var(cx, assign, this);
        this
    }

    pub fn get_reg_num(cx: &Ctx<'_>, this: SsaVarId) -> i32 {
        cx.body().ssa_vars[this].reg_num
    }

    pub fn get_version(cx: &Ctx<'_>, this: SsaVarId) -> i32 {
        cx.body().ssa_vars[this].version
    }

    pub fn get_assign(cx: &Ctx<'_>, this: SsaVarId) -> ArgId {
        cx.body().ssa_vars[this].assign
    }

    pub fn get_assign_insn(cx: &Ctx<'_>, this: SsaVarId) -> Option<InsnId> {
        let assign = cx.body().ssa_vars[this].assign;
        InsnArg::get_parent_insn(cx, assign)
    }

    pub fn set_assign(cx: &mut Ctx<'_>, this: SsaVarId, assign: ArgId) {
        let old_assign = cx.body().ssa_vars[this].assign;
        // JAVA: oldAssign == null unreachable — OWNERSHIP.tsv SSAVar.assign non-null.
        if false {
            cx.body_mut().ssa_vars[this].assign = assign;
        } else if old_assign != assign {
            RegisterArg::reset_ssa_var(cx, old_assign);
            cx.body_mut().ssa_vars[this].assign = assign;
        }
    }

    pub fn get_use_list<'a>(cx: &'a Ctx<'_>, this: SsaVarId) -> &'a JList<ArgId> {
        &cx.body().ssa_vars[this].use_list
    }

    pub fn get_use_count(cx: &Ctx<'_>, this: SsaVarId) -> i32 {
        cx.body().ssa_vars[this].use_list.len() as i32
    }

    pub fn get_immutable_type(cx: &Ctx<'_>, this: SsaVarId) -> Option<ArgType> {
        if Self::is_type_immutable(cx, this) {
            let assign = cx.body().ssa_vars[this].assign;
            return RegisterArg::get_init_type(cx, assign);
        }
        None
    }

    pub fn is_type_immutable(cx: &Ctx<'_>, this: SsaVarId) -> bool {
        let assign = cx.body().ssa_vars[this].assign;
        cx.body().args[assign]
            .typed
            .attr_node
            .contains_a_flag(Some(AFlag::IMMUTABLE_TYPE))
    }

    pub fn mark_as_immutable(cx: &mut Ctx<'_>, this: SsaVarId, type_: ArgType) {
        let assign = cx.body().ssa_vars[this].assign;
        cx.body_mut().args[assign]
            .typed
            .attr_node
            .add_a_flag(AFlag::IMMUTABLE_TYPE);
        let assign = cx.body().ssa_vars[this].assign;
        let init_type = RegisterArg::get_init_type(cx, assign);
        if !init_type.as_ref().expect("NPE: initType").eq(&type_) {
            let assign = cx.body().ssa_vars[this].assign;
            RegisterArg::force_set_init_type(cx, assign, Some(type_.clone()));
            if consts::DEBUG_TYPE_INFERENCE {
                tracing::debug!(
                    "Update immutable type at var {} assign with type: {} previous type: {}",
                    Self::to_short_string(cx, this),
                    type_.to_jstring(),
                    init_type.expect("NPE: initType").to_jstring()
                );
            }
        }
    }

    pub fn set_type(cx: &mut Ctx<'_>, this: SsaVarId, type_: ArgType) {
        let im_type = Self::get_immutable_type(cx, this);
        if let Some(im_type) = im_type {
            if im_type != type_ {
                let mut message = JStrBuilder::new();
                message.append_str("Can't change immutable type ");
                message.append(&im_type.to_jstring());
                message.append_str(" to ");
                message.append(&type_.to_jstring());
                message.append_str(" for ");
                message.append(&Self::to_jstring(cx, this));
                throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
            }
        }
        Self::update_type(cx, this, type_);
    }

    pub fn force_set_type(cx: &mut Ctx<'_>, this: SsaVarId, type_: ArgType) {
        Self::update_type(cx, this, type_);
    }

    fn update_type(cx: &mut Ctx<'_>, this: SsaVarId, type_: ArgType) {
        cx.body_mut().ssa_vars[this].type_info.set_type(type_.clone());
        if let Some(code_var) = cx.body().ssa_vars[this].code_var {
            CodeVar::set_type(cx, code_var, Some(type_));
        }
    }

    pub fn use_(cx: &mut Ctx<'_>, this: SsaVarId, arg: ArgId) {
        if RegisterArg::get_s_var(cx, arg).is_some() {
            let old_s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
            Self::remove_use(cx, old_s_var, arg);
        }
        RegisterArg::set_s_var(cx, arg, this);
        cx.body_mut().ssa_vars[this].use_list.add(arg);
    }

    pub fn remove_use(cx: &mut Ctx<'_>, this: SsaVarId, arg: ArgId) {
        cx.body_mut().ssa_vars[this]
            .use_list
            .remove_if(|register_arg| *register_arg == arg);
    }

    pub fn add_used_in_phi(cx: &mut Ctx<'_>, this: SsaVarId, phi_insn: InsnId) {
        if cx.body().ssa_vars[this].used_in_phi.is_none() {
            cx.body_mut().ssa_vars[this].used_in_phi = Some(JList::with_capacity(1));
        }
        cx.body_mut().ssa_vars[this]
            .used_in_phi
            .as_mut()
            .expect("NPE: usedInPhi")
            .add(phi_insn);
    }

    pub fn remove_used_in_phi(cx: &mut Ctx<'_>, this: SsaVarId, phi_insn: InsnId) {
        if cx.body().ssa_vars[this].used_in_phi.is_some() {
            cx.body_mut().ssa_vars[this]
                .used_in_phi
                .as_mut()
                .expect("NPE: usedInPhi")
                .remove_if(|insn| *insn == phi_insn);
            if cx.body().ssa_vars[this]
                .used_in_phi
                .as_ref()
                .expect("NPE: usedInPhi")
                .is_empty()
            {
                cx.body_mut().ssa_vars[this].used_in_phi = None;
            }
        }
    }

    pub fn update_used_in_phi_list(cx: &mut Ctx<'_>, this: SsaVarId) {
        cx.body_mut().ssa_vars[this].used_in_phi = None;
        let mut it = ArrayListItr::new(&cx.body().ssa_vars[this].use_list);
        while it.has_next(&cx.body().ssa_vars[this].use_list) {
            let reg = it.next(&cx.body().ssa_vars[this].use_list);
            let parent_insn = InsnArg::get_parent_insn(cx, reg);
            if let Some(parent_insn) = parent_insn {
                if InsnNode::get_type(cx, parent_insn) == InsnType::PHI {
                    let phi_insn: InsnId = {
                        let _ = parent_insn;
                        // BLOCKED: InsnType::PHI alone is not a checked PhiInsn cast
                        // (InsnNode.java:35-40 permits base nodes with that type).
                        // InsnNode/PhiInsn ports have not established the kind variant.
                        todo!("SSAVar.java:163: needs InsnNode subclass-kind check accepting PhiInsn with the same InsnId and rejecting other subclasses with ClassCastException")
                    };
                    Self::add_used_in_phi(cx, this, phi_insn);
                }
            }
        }
    }

    pub fn get_only_one_use_in_phi(cx: &Ctx<'_>, this: SsaVarId) -> Option<InsnId> {
        if let Some(used_in_phi) = &cx.body().ssa_vars[this].used_in_phi {
            if used_in_phi.len() == 1 {
                return Some(used_in_phi[0]);
            }
        }
        None
    }

    pub fn get_used_in_phi<'a>(cx: &'a Ctx<'_>, this: SsaVarId) -> &'a [InsnId] {
        match &cx.body().ssa_vars[this].used_in_phi {
            None => &[],
            Some(used_in_phi) => used_in_phi,
        }
    }

    /// Concat assign PHI insn and usedInPhi.
    ///
    /// BLOCKED: Cow is only a provisional return type, not Java's list/view contract.
    /// Java returns immutable empty/singleton lists, a fresh mutable concatenation,
    /// or the live used_in_phi list. JList has no immutable variants, and Cow::to_mut
    /// clones a borrowed list instead of mutating its owner; those branches stay TODO.
    pub fn get_phi_list<'a>(cx: &'a Ctx<'_>, this: SsaVarId) -> Cow<'a, JList<InsnId>> {
        let assign = Self::get_assign(cx, this);
        let assign_insn = InsnArg::get_parent_insn(cx, assign);
        if let Some(assign_insn) = assign_insn {
            if InsnNode::get_type(cx, assign_insn) == InsnType::PHI {
                let assign_phi: InsnId = {
                    let _ = assign_insn;
                    // BLOCKED by the same missing subclass-kind contract as line 163.
                    todo!("SSAVar.java:189: needs InsnNode subclass-kind check accepting PhiInsn with the same InsnId and rejecting other subclasses with ClassCastException")
                };
                if cx.body().ssa_vars[this].used_in_phi.is_none() {
                    todo!("SSAVar.java:191: needs crate::java::list immutable singletonList contract; a mutable JList is not equivalent");
                }
                let count = cx.body().ssa_vars[this]
                    .used_in_phi
                    .as_ref()
                    .expect("NPE: usedInPhi")
                    .len() as i32;
                let mut list = JList::with_capacity(1i32.wrapping_add(count) as usize);
                list.add(assign_phi);
                list.add_all(
                    cx.body().ssa_vars[this]
                        .used_in_phi
                        .as_ref()
                        .expect("NPE: usedInPhi")
                        .iter()
                        .copied(),
                );
                return Cow::Owned(list);
            }
        }
        if cx.body().ssa_vars[this].used_in_phi.is_none() {
            todo!("SSAVar.java:199: needs crate::java::list immutable emptyList contract; a mutable JList is not equivalent");
        }
        todo!("SSAVar.java:201: needs crate::java::list live returned-list mutation contract; Cow::to_mut detaches from usedInPhi")
    }

    pub fn is_assign_in_phi(cx: &Ctx<'_>, this: SsaVarId) -> bool {
        let assign_insn = Self::get_assign_insn(cx, this);
        assign_insn.is_some_and(|assign_insn| InsnNode::get_type(cx, assign_insn) == InsnType::PHI)
    }

    pub fn is_used_in_phi(cx: &Ctx<'_>, this: SsaVarId) -> bool {
        cx.body().ssa_vars[this]
            .used_in_phi
            .as_ref()
            .is_some_and(|used_in_phi| !used_in_phi.is_empty())
    }

    pub fn set_name(cx: &mut Ctx<'_>, this: SsaVarId, name: Option<JStr>) {
        if let Some(name) = name {
            if cx.body().ssa_vars[this].code_var.is_none() {
                let mut message = JStrBuilder::new();
                message.append_str("CodeVar not initialized for name set in SSAVar: ");
                message.append(&Self::to_jstring(cx, this));
                throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
            }
            let code_var = cx.body().ssa_vars[this].code_var.expect("NPE: codeVar");
            CodeVar::set_name(cx, code_var, Some(name));
        }
    }

    pub fn get_name(cx: &Ctx<'_>, this: SsaVarId) -> Option<JStr> {
        if cx.body().ssa_vars[this].code_var.is_none() {
            return None;
        }
        let code_var = cx.body().ssa_vars[this].code_var.expect("NPE: codeVar");
        CodeVar::get_name(cx, code_var)
    }

    pub fn get_type_info<'a>(cx: &'a Ctx<'_>, this: SsaVarId) -> &'a TypeInfo {
        &cx.body().ssa_vars[this].type_info
    }

    pub fn get_code_var(cx: &Ctx<'_>, this: SsaVarId) -> CodeVarId {
        if cx.body().ssa_vars[this].code_var.is_none() {
            let mut message = JStrBuilder::new();
            message.append_str("Code variable not set in ");
            message.append(&Self::to_jstring(cx, this));
            throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
        }
        cx.body().ssa_vars[this].code_var.expect("NPE: codeVar")
    }

    pub fn set_code_var(cx: &mut Ctx<'_>, this: SsaVarId, code_var: CodeVarId) {
        cx.body_mut().ssa_vars[this].code_var = Some(code_var);
        let ssa_var = BodyRef {
            mth: cx.mth.expect("NPE: no current method"),
            epoch: cx.body().epoch,
            id: this,
        };
        CodeVar::add_ssa_var(cx, code_var, ssa_var);
        let im_type = Self::get_immutable_type(cx, this);
        if let Some(im_type) = im_type {
            CodeVar::set_type(cx, code_var, Some(im_type));
        }
    }

    pub fn reset_type_and_code_var(cx: &mut Ctx<'_>, this: SsaVarId) {
        if !Self::is_type_immutable(cx, this) {
            Self::update_type(cx, this, arg_type::UNKNOWN.clone());
        }
        // BLOCKED: TypeInfo.java:24-25 returns its original bounds set. Its Rust
        // port is not present, so a mutable accessor cannot be assumed. Clear that
        // set for immutable vars too, after update_type and before clearing code_var.
        todo!("SSAVar.java:254: needs TypeInfo mutable bounds live-view accessor to clear the existing set, not a clone or a replacement TypeInfo");
        cx.body_mut().ssa_vars[this].code_var = None;
    }

    pub fn is_code_var_set(cx: &Ctx<'_>, this: SsaVarId) -> bool {
        cx.body().ssa_vars[this].code_var.is_some()
    }

    pub fn get_detailed_var_info(cx: &Ctx<'_>, this: SsaVarId, mth: MethodId) -> JStr {
        let mut types: HashSet<ArgType> = HashSet::new();
        let mut names: HashSet<JStr> = HashSet::new();

        let count = cx.body().ssa_vars[this].use_list.len() as i32;
        let mut use_args = JList::with_capacity(1i32.wrapping_add(count) as usize);
        use_args.add(cx.body().ssa_vars[this].assign);
        use_args.add_all(cx.body().ssa_vars[this].use_list.iter().copied());

        let has_local_vars_debug_info: bool = {
            let _ = (mth, &a_type::LOCAL_VARS_DEBUG_INFO);
            // BLOCKED: Ctx exposes root, but the RootNode/MethodNode ports and
            // their root-arena access path are not present. Query the supplied mth,
            // not cx.mth or body_of(mth); attributes belong to the root-owned node.
            todo!("SSAVar.java:270: needs root-owned MethodNode access for supplied mth and its LOCAL_VARS_DEBUG_INFO contains check, preserving both diagnostic branches")
        };
        if has_local_vars_debug_info {
            names = HashSet::new();
            for &arg in use_args.iter() {
                let debug_info_attr = cx.body().args[arg]
                    .typed
                    .attr_node
                    .get::<RegDebugInfoAttr>(Some(&a_type::REG_DEBUG_INFO));
                if let Some(debug_info_attr) = debug_info_attr {
                    let name = debug_info_attr.get().get_name();
                    names.add(name);
                    let type_ = debug_info_attr.get().get_reg_type();
                    types.add(type_);
                }
            }
        }

        for &arg in use_args.iter() {
            let init_type = RegisterArg::get_init_type(cx, arg).expect("NPE: initType");
            if init_type.is_type_known() {
                types.add(init_type);
            }
            let type_ = RegisterArg::get_type(cx, arg);
            if type_.is_type_known() {
                types.add(type_);
            }
        }
        let mut sb = JStrBuilder::new();
        sb.append_char('r' as u16);
        sb.append_str(&cx.body().ssa_vars[this].reg_num.to_string());
        sb.append_char('v' as u16);
        sb.append_str(&cx.body().ssa_vars[this].version.to_string());
        if !names.is_empty() {
            let mut ordered_names: JList<JStr> = names.iter().cloned().collect::<Vec<_>>().into();
            ordered_names.sort_by(JStr::java_cmp);
            let mut joined = JStrBuilder::new();
            joined.append_str("[");
            for (index, name) in ordered_names.iter().enumerate() {
                if index != 0 {
                    joined.append_str(", ");
                }
                joined.append(name);
            }
            joined.append_str("]");
            sb.append_str(", names: ");
            sb.append(&joined.build());
        }
        if !types.is_empty() {
            let mut ordered_types: JList<JStr> = types
                .iter()
                .map(|type_| type_.to_jstring())
                .collect::<Vec<_>>()
                .into();
            ordered_types.sort_by(JStr::java_cmp);
            let mut joined = JStrBuilder::new();
            joined.append_str("[");
            for (index, type_) in ordered_types.iter().enumerate() {
                if index != 0 {
                    joined.append_str(", ");
                }
                joined.append(type_);
            }
            joined.append_str("]");
            sb.append_str(", types: ");
            sb.append(&joined.build());
        }
        sb.build()
    }

    /// The enclosing object dispatcher rejects null and non-SSAVar objects.
    pub fn java_equals(cx: &Ctx<'_>, this: SsaVarId, o: SsaVarId) -> bool {
        if this == o {
            return true;
        }
        cx.body().ssa_vars[this].reg_num == cx.body().ssa_vars[o].reg_num
            && cx.body().ssa_vars[this].version == cx.body().ssa_vars[o].version
    }

    pub fn hash_code(cx: &Ctx<'_>, this: SsaVarId) -> i32 {
        31i32
            .wrapping_mul(cx.body().ssa_vars[this].reg_num)
            .wrapping_add(cx.body().ssa_vars[this].version)
    }

    pub fn compare_to(cx: &Ctx<'_>, this: SsaVarId, o: SsaVarId) -> Ordering {
        SSA_VAR_COMPARATOR(cx, this, o)
    }

    pub fn to_short_string(cx: &Ctx<'_>, this: SsaVarId) -> JStr {
        let mut sb = JStrBuilder::new();
        sb.append_str("r");
        sb.append_str(&cx.body().ssa_vars[this].reg_num.to_string());
        sb.append_char('v' as u16);
        sb.append_str(&cx.body().ssa_vars[this].version.to_string());
        sb.build()
    }

    pub fn to_jstring(cx: &Ctx<'_>, this: SsaVarId) -> JStr {
        let mut sb = JStrBuilder::new();
        sb.append(&Self::to_short_string(cx, this));
        let name = Self::get_name(cx, this);
        if string_utils::not_empty(name.as_ref()) {
            sb.append_str(" '");
            let name = Self::get_name(cx, this);
            match name {
                Some(name) => { sb.append(&name); }
                None => { sb.append_str("null"); }
            }
            sb.append_str("' ");
        }
        sb.append_char(' ' as u16);
        let type_ = cx.body().ssa_vars[this].type_info.get_type();
        sb.append(&type_.to_jstring());
        sb.build()
    }
}

/// Stable Java equals/hashCode/compareTo fields, for collections of SSAVars.
/// regNum and version are final, so this key remains valid while stored.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SSAVarKey {
    reg_num: i32,
    version: i32,
}

impl SSAVarKey {
    pub fn of(cx: &Ctx<'_>, ssa_var: SsaVarId) -> Self {
        Self {
            reg_num: SSAVar::get_reg_num(cx, ssa_var),
            version: SSAVar::get_version(cx, ssa_var),
        }
    }
}

impl JavaHash for SSAVarKey {
    fn java_hash(&self) -> i32 {
        31i32.wrapping_mul(self.reg_num).wrapping_add(self.version)
    }
}
