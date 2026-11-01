// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/RegisterArg.java

use std::sync::LazyLock;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::named::Named;
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::ssa_var::{SSAVar, SSAVarKey};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BodyRef, InsnId, MethodId, SsaVarId, UnitId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JStr, JStrBuilder, JavaHash};

pub static THIS_ARG_NAME: LazyLock<JStr> = LazyLock::new(|| JStr::from("this"));
pub static SUPER_ARG_NAME: LazyLock<JStr> = LazyLock::new(|| JStr::from("super"));

/// Subclass fields of the body-scoped `InsnArgKind::RegisterArg` arena object.
/// The inherited `Typed` and `AttrNode` fields belong to the enclosing `InsnArg`.
pub struct RegisterArg {
    // Java: protected final int regNum.
    reg_num: i32,
    // Not null after the SSATransform pass.
    s_var: Option<SsaVarId>,
}

impl RegisterArg {
    pub fn new(cx: &mut Ctx<'_>, rn: i32, type_: Option<ArgType>) -> ArgId {
        let mut arg = InsnArg::new(InsnArgKind::RegisterArg(RegisterArg {
            reg_num: rn,
            s_var: None,
        }));
        // Initial type, not changing, can be unknown. OWNERSHIP.tsv Typed.type is nullable.
        arg.typed.type_ = type_;
        cx.body_mut().args.alloc(arg)
    }

    pub fn get_reg_num(cx: &Ctx<'_>, this: ArgId) -> i32 {
        Self::data(cx, this).reg_num
    }

    pub fn is_register(_cx: &Ctx<'_>, _this: ArgId) -> bool {
        true
    }

    pub fn get_init_type(cx: &Ctx<'_>, this: ArgId) -> Option<ArgType> {
        cx.body().args[this].typed.type_.clone()
    }

    pub fn get_type(cx: &Ctx<'_>, this: ArgId) -> ArgType {
        if let Some(s_var) = Self::data(cx, this).s_var {
            return SSAVar::get_type_info(cx, s_var).get_type();
        }
        arg_type::UNKNOWN.clone()
    }

    pub fn set_type(cx: &mut Ctx<'_>, this: ArgId, new_type: ArgType) {
        let s_var = Self::data(cx, this).s_var;
        if s_var.is_none() {
            let mut message = JStrBuilder::new();
            message.append_str("Can't change type for register without SSA variable: ");
            message.append(&Self::to_jstring(cx, this));
            throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
        }
        SSAVar::set_type(cx, s_var.expect("NPE: RegisterArg.sVar is null"), new_type);
    }

    pub fn force_set_init_type(cx: &mut Ctx<'_>, this: ArgId, type_: Option<ArgType>) {
        cx.body_mut().args[this].typed.type_ = type_;
    }

    pub fn get_immutable_type(cx: &Ctx<'_>, this: ArgId) -> Option<ArgType> {
        if let Some(s_var) = Self::data(cx, this).s_var {
            return SSAVar::get_immutable_type(cx, s_var);
        }
        if cx.body().args[this].typed.attr_node.contains_a_flag(Some(AFlag::IMMUTABLE_TYPE)) {
            return cx.body().args[this].typed.type_.clone();
        }
        None
    }

    pub fn is_type_immutable(cx: &Ctx<'_>, this: ArgId) -> bool {
        if let Some(s_var) = Self::data(cx, this).s_var {
            return SSAVar::is_type_immutable(cx, s_var);
        }
        cx.body().args[this].typed.attr_node.contains_a_flag(Some(AFlag::IMMUTABLE_TYPE))
    }

    pub fn get_s_var(cx: &Ctx<'_>, this: ArgId) -> Option<SsaVarId> {
        Self::data(cx, this).s_var
    }

    pub(crate) fn set_s_var(cx: &mut Ctx<'_>, this: ArgId, s_var: SsaVarId) {
        Self::data_mut(cx, this).s_var = Some(s_var);
    }

    pub fn reset_ssa_var(cx: &mut Ctx<'_>, this: ArgId) {
        Self::data_mut(cx, this).s_var = None;
    }

    pub fn get_name(cx: &Ctx<'_>, this: ArgId) -> Option<JStr> {
        if Self::is_super(cx, this) {
            return Some(SUPER_ARG_NAME.clone());
        }
        if InsnArg::is_this(cx, this) {
            return Some(THIS_ARG_NAME.clone());
        }
        let s_var = Self::data(cx, this).s_var;
        if s_var.is_none() {
            return None;
        }
        SSAVar::get_name(cx, s_var.expect("NPE: RegisterArg.sVar is null"))
    }

    fn is_super(cx: &Ctx<'_>, this: ArgId) -> bool {
        cx.body().args[this].typed.attr_node.contains_a_flag(Some(AFlag::SUPER))
    }

    pub fn set_name(cx: &mut Ctx<'_>, this: ArgId, name: Option<JStr>) {
        let s_var = Self::data(cx, this).s_var;
        if s_var.is_some() && name.is_some() {
            SSAVar::set_name(cx, s_var.expect("NPE: RegisterArg.sVar is null"), name);
        }
    }

    pub fn set_name_if_unknown(cx: &mut Ctx<'_>, this: ArgId, name: Option<JStr>) {
        if Self::get_name(cx, this).is_none() {
            Self::set_name(cx, this, name);
        }
    }

    pub fn is_name_equals(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        let n = Self::get_name(cx, this);
        if n.is_none()
            || !matches!(
                &cx.body().args[arg].kind,
                InsnArgKind::RegisterArg(_) | InsnArgKind::NamedArg(_)
            )
        {
            return false;
        }
        let other_name = match &cx.body().args[arg].kind {
            InsnArgKind::RegisterArg(_) => Self::get_name(cx, arg),
            InsnArgKind::NamedArg(_) => Some(NamedArg::get_name(cx, arg)),
            _ => unreachable!("ClassCastException: InsnArg does not implement Named"),
        };
        n == other_name
    }

    pub fn duplicate(cx: &mut Ctx<'_>, this: ArgId) -> ArgId {
        let reg_num = Self::get_reg_num(cx, this);
        let init_type = Self::get_init_type(cx, this);
        let s_var = Self::data(cx, this).s_var;
        Self::duplicate_int_arg_type_ssa_var(cx, this, reg_num, init_type, s_var)
    }

    pub fn duplicate_arg_type(cx: &mut Ctx<'_>, this: ArgId, init_type: Option<ArgType>) -> ArgId {
        let reg_num = Self::get_reg_num(cx, this);
        let s_var = Self::data(cx, this).s_var;
        Self::duplicate_int_arg_type_ssa_var(cx, this, reg_num, init_type, s_var)
    }

    pub fn duplicate_with_new_ssa_var(cx: &mut Ctx<'_>, this: ArgId, mth: MethodId) -> ArgId {
        let reg_num = Self::data(cx, this).reg_num;
        let init_type = Self::get_init_type(cx, this);
        let duplicate = Self::duplicate_int_arg_type_ssa_var(cx, this, reg_num, init_type, None);
        MethodNode::make_new_s_var_register_arg(cx, mth, duplicate);
        duplicate
    }

    pub fn duplicate_int_ssa_var(
        cx: &mut Ctx<'_>,
        this: ArgId,
        reg_num: i32,
        s_var: Option<SsaVarId>,
    ) -> ArgId {
        let init_type = Self::get_init_type(cx, this);
        Self::duplicate_int_arg_type_ssa_var(cx, this, reg_num, init_type, s_var)
    }

    pub fn duplicate_int_arg_type_ssa_var(
        cx: &mut Ctx<'_>,
        this: ArgId,
        reg_num: i32,
        init_type: Option<ArgType>,
        s_var: Option<SsaVarId>,
    ) -> ArgId {
        let dup = Self::new(cx, reg_num, init_type);
        if let Some(s_var) = s_var {
            // Only 'set' here, 'assign' or 'use' will bind later.
            Self::set_s_var(cx, dup, s_var);
        }
        InsnArg::copy_common_params(cx, this, dup)
    }

    pub fn get_assign_insn(cx: &Ctx<'_>, this: ArgId) -> Option<InsnId> {
        let s_var = Self::data(cx, this).s_var;
        if s_var.is_none() {
            return None;
        }
        let assign = SSAVar::get_assign(cx, s_var.expect("NPE: RegisterArg.sVar is null"));
        InsnArg::get_parent_insn(cx, assign)
    }

    pub fn equal_register_and_type(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        Self::data(cx, this).reg_num == Self::data(cx, arg).reg_num && {
            let type_ = cx.body().args[this].typed.type_.clone().expect("NPE: RegisterArg.type is null");
            let other_type = cx.body().args[arg].typed.type_.clone();
            other_type.is_some_and(|other_type| type_ == other_type)
        }
    }

    pub fn same_reg_and_s_var(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        if this == arg {
            return true;
        }
        if !InsnArg::is_register(cx, arg) {
            return false;
        }
        Self::data(cx, this).reg_num == Self::get_reg_num(cx, arg)
            && match (Self::data(cx, this).s_var, Self::get_s_var(cx, arg)) {
                (Some(a), Some(b)) => a == b || SSAVar::java_equals(cx, a, b),
                (None, None) => true,
                _ => false,
            }
    }

    pub fn same_reg(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        if !InsnArg::is_register(cx, arg) {
            return false;
        }
        Self::data(cx, this).reg_num == Self::get_reg_num(cx, arg)
    }

    /// `this` belongs to the current body; `arg_unit` owns `arg.mth`.
    pub fn same_type(
        cx: &mut Ctx<'_>,
        this: ArgId,
        arg_unit: UnitId,
        arg: BodyRef<ArgId>,
    ) -> bool {
        // Java reads this.getType() before arg.getType(), including across methods/units.
        let type_ = Self::get_type(cx, this);
        let other_type = if cx.unit.id == arg_unit {
            assert_eq!(cx.body_of(arg.mth).epoch, arg.epoch, "stale argument body reference");
            InsnArg::get_type(&cx.for_mth(arg.mth), arg.id)
        } else {
            cx.with_unit(arg_unit, |other_cx| {
                assert_eq!(other_cx.body_of(arg.mth).epoch, arg.epoch, "stale argument body reference");
                InsnArg::get_type(&other_cx.for_mth(arg.mth), arg.id)
            })
        };
        other_type.is_some_and(|other_type| type_ == other_type)
    }

    pub fn same_code_var(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        let s_var = Self::get_s_var(cx, this).expect("NPE: RegisterArg.sVar is null");
        let code_var = SSAVar::get_code_var(cx, s_var);
        let other_s_var = Self::get_s_var(cx, arg).expect("NPE: RegisterArg.sVar is null");
        let other_code_var = SSAVar::get_code_var(cx, other_s_var);
        code_var == other_code_var
    }

    pub fn is_linked_to_other_ssa_vars(cx: &Ctx<'_>, this: ArgId) -> bool {
        let s_var = Self::get_s_var(cx, this).expect("NPE: RegisterArg.sVar is null");
        let code_var = SSAVar::get_code_var(cx, s_var);
        CodeVar::get_ssa_vars(cx, code_var).len() > 1
    }

    pub fn hash_code(cx: &Ctx<'_>, this: ArgId) -> i32 {
        Self::data(cx, this).reg_num
    }

    /// `obj` is another argument arena object; non-argument/null object cases are rejected
    /// by the enclosing argument equality dispatch before reaching this typed entry point.
    pub fn java_equals(cx: &Ctx<'_>, this: ArgId, obj: ArgId) -> bool {
        if this == obj {
            return true;
        }
        if !matches!(&cx.body().args[obj].kind, InsnArgKind::RegisterArg(_)) {
            return false;
        }
        Self::data(cx, this).reg_num == Self::data(cx, obj).reg_num
            && match (Self::data(cx, this).s_var, Self::get_s_var(cx, obj)) {
                (Some(a), Some(b)) => a == b || SSAVar::java_equals(cx, a, b),
                (None, None) => true,
                _ => false,
            }
    }

    pub fn to_short_string(cx: &Ctx<'_>, this: ArgId) -> JStr {
        let mut sb = JStrBuilder::new();
        sb.append_str("r");
        sb.append_str(&Self::data(cx, this).reg_num.to_string());
        if let Some(s_var) = Self::data(cx, this).s_var {
            sb.append_char('v' as u16);
            sb.append_str(&SSAVar::get_version(cx, s_var).to_string());
        }
        sb.build()
    }

    pub fn to_jstring(cx: &Ctx<'_>, this: ArgId) -> JStr {
        let mut sb = JStrBuilder::new();
        sb.append_str("(r");
        sb.append_str(&Self::data(cx, this).reg_num.to_string());
        if let Some(s_var) = Self::data(cx, this).s_var {
            sb.append_char('v' as u16);
            sb.append_str(&SSAVar::get_version(cx, s_var).to_string());
        }
        if Self::get_name(cx, this).is_some() {
            sb.append_str(" '");
            match Self::get_name(cx, this) {
                Some(name) => { sb.append(&name); }
                None => { sb.append_str("null"); }
            }
            sb.append_char('\'' as u16);
        }
        let type_ = if Self::data(cx, this).s_var.is_some() {
            Some(Self::get_type(cx, this))
        } else {
            None
        };
        if let Some(type_) = &type_ {
            sb.append_char(' ' as u16);
            sb.append(&type_.to_jstring());
        }
        let init_type = Self::get_init_type(cx, this);
        if match &type_ {
            None => true,
            Some(type_) => {
                !init_type.as_ref().is_some_and(|init_type| type_ == init_type)
                    && !type_.is_type_known()
            }
        } {
            sb.append_str(" I:");
            match &init_type {
                Some(init_type) => { sb.append(&init_type.to_jstring()); }
                None => { sb.append_str("null"); }
            }
        }
        if !cx.body().args[this].typed.attr_node.is_attr_storage_empty() {
            sb.append_char(' ' as u16);
            sb.append(&cx.body().args[this].typed.attr_node.get_attributes_string(cx));
        }
        sb.append_char(')' as u16);
        sb.build()
    }
}

impl RegisterArg {
    fn data<'a>(cx: &'a Ctx<'_>, this: ArgId) -> &'a RegisterArg {
        match &cx.body().args[this].kind {
            InsnArgKind::RegisterArg(register) => register,
            _ => panic!("ClassCastException: InsnArg is not RegisterArg"),
        }
    }

    fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: ArgId) -> &'a mut RegisterArg {
        match &mut cx.body_mut().args[this].kind {
            InsnArgKind::RegisterArg(register) => register,
            _ => panic!("ClassCastException: InsnArg is not RegisterArg"),
        }
    }
}

impl Named for RegisterArg {
    fn get_name(cx: &Ctx<'_>, this: ArgId) -> Option<JStr> {
        RegisterArg::get_name(cx, this)
    }

    fn set_name(cx: &mut Ctx<'_>, this: ArgId, name: Option<JStr>) {
        RegisterArg::set_name(cx, this, name);
    }
}

/// Java RegisterArg.equals/hashCode fields, distinct from ArgId object identity.
/// Keep the representative ArgId separately (BodyRef<ArgId> outside its body).
/// Construction needs a keyed-lifetime guarantee: setSVar/resetSSAVar can change
/// equality even though regNum and SSAVar's regNum/version are final.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RegisterArgKey {
    reg_num: i32,
    s_var: Option<SSAVarKey>,
}

impl RegisterArgKey {
    pub fn of(_cx: &Ctx<'_>, _arg: ArgId) -> Self {
        todo!("RegisterArg.java:213-215: needs crate::java::util context-aware collection equality or a guaranteed no-setSVar/resetSSAVar keyed lifetime; cannot snapshot mutable sVar equality")
    }
}

impl JavaHash for RegisterArgKey {
    fn java_hash(&self) -> i32 {
        self.reg_num
    }
}
