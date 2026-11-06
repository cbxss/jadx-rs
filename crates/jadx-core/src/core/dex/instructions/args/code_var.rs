// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/CodeVar.java

use crate::api::metadata::annotations::var_node::VarNodeRef;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::ir::context::{Ctx, Unit};
use crate::ir::{ArgId, BodyRef, CodeVarId, SsaVarId};
use crate::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION};
use crate::java::{JList, JStr, JStrBuilder};

pub struct CodeVar {
    name: Option<JStr>,
    // Before type inference this can be null, and is set only for immutable types.
    type_: Option<ArgType>,
    ssa_vars: JList<BodyRef<SsaVarId>>,

    is_final: bool,
    is_this: bool,
    is_declared: bool,

    // Set and used at codegen stage; cloning the handle preserves Java aliasing.
    cached_var_node: Option<VarNodeRef>,
}

impl CodeVar {
    /// Java's implicit public no-argument constructor.
    pub fn new(cx: &mut Ctx<'_>) -> CodeVarId {
        cx.unit.code_vars.alloc(CodeVar {
            name: None,
            type_: None,
            ssa_vars: JList::empty_list(),
            is_final: false,
            is_this: false,
            is_declared: false,
            cached_var_node: None,
        })
    }
}

pub fn from_mth_arg(cx: &mut Ctx<'_>, mth_arg: ArgId, link_register: bool) -> CodeVarId {
    let var = CodeVar::new(cx);
    let type_ = RegisterArg::get_init_type(cx, mth_arg);
    CodeVar::set_type(cx, var, type_);
    let name = RegisterArg::get_name(cx, mth_arg);
    CodeVar::set_name(cx, var, name);
    let is_this = InsnArg::is_this(cx, mth_arg);
    CodeVar::set_this(cx, var, is_this);
    CodeVar::set_declared(cx, var, true);
    let is_this = InsnArg::is_this(cx, mth_arg);
    CodeVar::set_this(cx, var, is_this);
    if link_register {
        let reg_num = RegisterArg::get_reg_num(cx, mth_arg);
        let ssa_var = SSAVar::new(cx, reg_num, 0, mth_arg);
        let ssa_var = BodyRef {
            mth: cx.mth.expect("NPE: no current method"),
            epoch: cx.body().epoch,
            id: ssa_var,
        };
        let ssa_vars = JList::singleton_list(ssa_var);
        CodeVar::set_ssa_vars(cx, var, ssa_vars);
    }
    var
}

impl CodeVar {
    pub fn get_name(cx: &Ctx<'_>, this: CodeVarId) -> Option<JStr> {
        cx.unit.code_vars[this].name.clone()
    }

    /// `getName()` of a CodeVar of `unit` (a unit other than `cx.unit`, see `RootNode::peek_unit`).
    pub fn get_name_in(unit: &Unit, this: CodeVarId) -> Option<JStr> {
        unit.code_vars[this].name.clone()
    }

    pub fn set_name(cx: &mut Ctx<'_>, this: CodeVarId, name: Option<JStr>) {
        cx.unit.code_vars[this].name = name;
    }

    pub fn get_type(cx: &Ctx<'_>, this: CodeVarId) -> Option<ArgType> {
        cx.unit.code_vars[this].type_.clone()
    }

    pub fn set_type(cx: &mut Ctx<'_>, this: CodeVarId, type_: Option<ArgType>) {
        cx.unit.code_vars[this].type_ = type_;
    }

    pub fn get_ssa_vars<'a>(cx: &'a Ctx<'_>, this: CodeVarId) -> &'a [BodyRef<SsaVarId>] {
        &cx.unit.code_vars[this].ssa_vars
    }

    pub fn add_ssa_var(cx: &mut Ctx<'_>, this: CodeVarId, ssa_var: BodyRef<SsaVarId>) {
        if cx.unit.code_vars[this].ssa_vars.is_empty() {
            cx.unit.code_vars[this].ssa_vars = JList::with_capacity(3);
        }
        // List.contains invokes SSAVar.equals (SSAVar.java:312), not BodyRef/ID equality.
        // SSAVar::java_equals only compares IDs within cx.body(), so the cross-body form is
        // inlined here: identity first, then regNum + version, which compare equal even when
        // the variables belong to different methods.
        assert_eq!(cx.body_of(ssa_var.mth).epoch, ssa_var.epoch, "stale SSA variable body reference");
        let mut contains = false;
        let mut i = 0;
        while i < cx.unit.code_vars[this].ssa_vars.len() {
            let other = cx.unit.code_vars[this].ssa_vars[i];
            assert_eq!(cx.body_of(other.mth).epoch, other.epoch, "stale SSA variable body reference");
            let equal = if ssa_var == other {
                true
            } else {
                let reg_num = SSAVar::get_reg_num(&cx.for_mth(ssa_var.mth), ssa_var.id);
                let other_reg_num = SSAVar::get_reg_num(&cx.for_mth(other.mth), other.id);
                reg_num == other_reg_num && {
                    let version = SSAVar::get_version(&cx.for_mth(ssa_var.mth), ssa_var.id);
                    let other_version = SSAVar::get_version(&cx.for_mth(other.mth), other.id);
                    version == other_version
                }
            };
            if equal {
                contains = true;
                break;
            }
            i += 1;
        }
        if !contains {
            cx.unit.code_vars[this].ssa_vars.add(ssa_var);
        }
    }

    pub fn set_ssa_vars(cx: &mut Ctx<'_>, this: CodeVarId, ssa_vars: JList<BodyRef<SsaVarId>>) {
        cx.unit.code_vars[this].ssa_vars = ssa_vars;
    }

    pub fn get_any_ssa_var(cx: &Ctx<'_>, this: CodeVarId) -> BodyRef<SsaVarId> {
        if cx.unit.code_vars[this].ssa_vars.is_empty() {
            let mut message = JStrBuilder::new();
            message.append_str("CodeVar without SSA variables attached: ");
            message.append(&Self::to_jstring(cx, this));
            throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, message.build()));
        }
        cx.unit.code_vars[this].ssa_vars[0]
    }

    pub fn is_final(cx: &Ctx<'_>, this: CodeVarId) -> bool {
        cx.unit.code_vars[this].is_final
    }

    pub fn set_final(cx: &mut Ctx<'_>, this: CodeVarId, a_final: bool) {
        cx.unit.code_vars[this].is_final = a_final;
    }

    pub fn is_this(cx: &Ctx<'_>, this: CodeVarId) -> bool {
        cx.unit.code_vars[this].is_this
    }

    pub fn set_this(cx: &mut Ctx<'_>, this: CodeVarId, a_this: bool) {
        cx.unit.code_vars[this].is_this = a_this;
    }

    pub fn is_declared(cx: &Ctx<'_>, this: CodeVarId) -> bool {
        cx.unit.code_vars[this].is_declared
    }

    pub fn set_declared(cx: &mut Ctx<'_>, this: CodeVarId, declared: bool) {
        cx.unit.code_vars[this].is_declared = declared;
    }

    pub fn get_cached_var_node(cx: &Ctx<'_>, this: CodeVarId) -> Option<VarNodeRef> {
        cx.unit.code_vars[this].cached_var_node.clone()
    }

    pub fn set_cached_var_node(cx: &mut Ctx<'_>, this: CodeVarId, var_node: Option<VarNodeRef>) {
        cx.unit.code_vars[this].cached_var_node = var_node;
    }

    /// Merge flags with OR operator.
    pub fn merge_flags_from(cx: &mut Ctx<'_>, this: CodeVarId, other: CodeVarId) {
        if Self::is_declared(cx, other) {
            Self::set_declared(cx, this, true);
        }
        if Self::is_this(cx, other) {
            Self::set_this(cx, this, true);
        }
        if Self::is_final(cx, other) {
            Self::set_final(cx, this, true);
        }
    }

    pub fn to_jstring(cx: &Ctx<'_>, this: CodeVarId) -> JStr {
        let mut result = JStrBuilder::new();
        result.append_str(if cx.unit.code_vars[this].is_final { "final " } else { "" });
        let type_ = cx.unit.code_vars[this].type_.clone();
        match type_ {
            Some(type_) => { result.append(&type_.to_jstring()); }
            None => { result.append_str("null"); }
        }
        result.append_char(' ' as u16);
        match &cx.unit.code_vars[this].name {
            Some(name) => { result.append(name); }
            None => { result.append_str("null"); }
        }
        result.build()
    }
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for CodeVar {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.ssa_vars.trace(m);
	}
}
