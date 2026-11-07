// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/RegisterArg.java

use std::sync::{Arc, LazyLock};

use crate::core::dex::attributes::a_flag::AFlag;
#[allow(unused_imports)]
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::named::Named;
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::ssa_var::{SSAVar, SSAVarKey};
use crate::core::dex::instructions::args::typed::Typed;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::{Ctx, MethodBody};
use crate::ir::insn_tree::ForeignSsaVar;
use crate::ir::{ArgId, InsnId, MethodId, SsaVarId};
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
    // JAVA: the `sVar` of a stored insn's register materialized in another body (no ID there, so
    // `s_var` is `None`) is in `MethodBody::s_var_view` (PORTING.md 25 L3: kept out of the arg),
    // read only by `toString()` (see `ForeignSsaVar`).
}

const _: () = assert!(std::mem::size_of::<RegisterArg>() == 12);

impl crate::ir::insn_tree::DetachedCopy for RegisterArg {
    fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
        // The `ForeignSsaVar` of the copy is set by `InsnTree::copy_out` / `copy_into`.
        let s_var = self.s_var.and_then(|id| m.ssa_var(id));
        RegisterArg { reg_num: self.reg_num, s_var }
    }
}

impl RegisterArg {
    pub fn new(cx: &mut Ctx<'_>, rn: i32, type_: Option<ArgType>) -> ArgId {
        // Java implicit super() chain: InsnArg() -> Typed() (type = null, empty AttrNode),
        // parentInsn = null.
        let mut arg = InsnArg {
            typed: Typed::new(),
            parent_insn: None,
            kind: InsnArgKind::RegisterArg(RegisterArg {
                reg_num: rn,
                s_var: None,
            }),
        };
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
        Self::get_type_in(cx.body(), this)
    }

    /// `getType()` over a body the caller already borrowed.
    #[inline]
    pub(crate) fn get_type_in(body: &MethodBody, this: ArgId) -> ArgType {
        if let Some(s_var) = Self::data_in(body, this).s_var {
            return SSAVar::type_info_in(body, s_var).get_type().clone();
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
        let typed = &cx.body().args[this].typed;
        if typed.attr_node.contains_a_flag(AFlag::IMMUTABLE_TYPE) {
            return typed.type_.clone();
        }
        None
    }

    pub fn is_type_immutable(cx: &Ctx<'_>, this: ArgId) -> bool {
        Self::is_type_immutable_in(cx.body(), this)
    }

    /// `isTypeImmutable()` over a body the caller already borrowed.
    #[inline]
    pub(crate) fn is_type_immutable_in(body: &MethodBody, this: ArgId) -> bool {
        if let Some(s_var) = Self::data_in(body, this).s_var {
            return SSAVar::is_type_immutable_in(body, s_var);
        }
        body.args[this].typed.attr_node.contains_a_flag(AFlag::IMMUTABLE_TYPE)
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
        cx.body().args[this].typed.attr_node.contains_a_flag(AFlag::SUPER)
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
            InsnArgKind::RegisterArg(_) => <RegisterArg as Named>::get_name(cx, arg),
            InsnArgKind::NamedArg(_) => <NamedArg as Named>::get_name(cx, arg),
            // Checked by the `instanceof Named` test above.
            _ => unreachable!(),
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
        let body = cx.body();
        let s_var = Self::data_in(body, this).s_var?;
        SSAVar::get_assign_insn_in(body, s_var)
    }

    pub fn equal_register_and_type(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        let body = cx.body();
        Self::data_in(body, this).reg_num == Self::data_in(body, arg).reg_num && {
            let type_ = body.args[this].typed.type_.as_ref().expect("NPE: RegisterArg.type is null");
            let other_type = body.args[arg].typed.type_.as_ref();
            other_type.is_some_and(|other_type| type_ == other_type)
        }
    }

    pub fn same_reg_and_s_var(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        if this == arg {
            return true;
        }
        let body = cx.body();
        let other = match &body.args[arg].kind {
            InsnArgKind::RegisterArg(other) => other,
            _ => return false,
        };
        Self::same_reg_and_s_var_data(body, Self::data_in(body, this), other)
    }

    pub fn same_reg(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        let body = cx.body();
        match &body.args[arg].kind {
            InsnArgKind::RegisterArg(other) => Self::data_in(body, this).reg_num == other.reg_num,
            _ => false,
        }
    }

    pub fn same_type(cx: &Ctx<'_>, this: ArgId, arg: ArgId) -> bool {
        let type_ = Self::get_type(cx, this);
        // A null arg type is equals(null), which is false.
        InsnArg::get_type(cx, arg).is_some_and(|other_type| type_ == other_type)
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
        Self::java_equals_in(cx.body(), this, obj)
    }

    /// `java_equals` over a body the caller already borrowed.
    #[inline]
    pub(crate) fn java_equals_in(body: &MethodBody, this: ArgId, obj: ArgId) -> bool {
        if this == obj {
            return true;
        }
        let other = match &body.args[obj].kind {
            InsnArgKind::RegisterArg(other) => other,
            _ => return false,
        };
        Self::same_reg_and_s_var_data(body, Self::data_in(body, this), other)
    }

    /// Shared tail of `equals` / `sameRegAndSVar`: `regNum == other.regNum &&
    /// Objects.equals(sVar, other.sVar)`.
    #[inline]
    fn same_reg_and_s_var_data(body: &MethodBody, a: &RegisterArg, b: &RegisterArg) -> bool {
        a.reg_num == b.reg_num
            && match (a.s_var, b.s_var) {
                (Some(x), Some(y)) => SSAVar::java_equals_in(body, x, y),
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
        } else if let Some(view) = cx.body().s_var_view(this) {
            // JAVA: `sVar` of a copy materialized in another body (see `ForeignSsaVar`).
            sb.append_char('v' as u16);
            sb.append_str(&view.version.to_string());
        }
        sb.build()
    }

    /// Java `sVar.getName()` (`codeVar.getName()`) for a `sVar` of another body (`s_var_view`): the
    /// CodeVar lives in its unit, which is the current one or parked in the root.
    fn foreign_name(cx: &Ctx<'_>, view: &ForeignSsaVar) -> Option<JStr> {
        let (unit, code_var) = view.code_var?;
        if unit == cx.unit.id {
            return CodeVar::get_name(cx, code_var);
        }
        match cx.root.peek_unit(unit) {
            Some(u) => CodeVar::get_name_in(u, code_var),
            None => panic!("RegisterArg.toString: unit of a foreign SSAVar is checked out: {:?}", unit),
        }
    }

    pub fn to_jstring(cx: &Ctx<'_>, this: ArgId) -> JStr {
        let mut sb = JStrBuilder::new();
        sb.append_str("(r");
        sb.append_str(&Self::data(cx, this).reg_num.to_string());
        // JAVA: `sVar` of a copy materialized in another body is read through `s_var_view`.
        let view: Option<&ForeignSsaVar> = match Self::data(cx, this).s_var {
            Some(_) => None,
            None => cx.body().s_var_view(this).map(|v| &**v),
        };
        if let Some(s_var) = Self::data(cx, this).s_var {
            sb.append_char('v' as u16);
            sb.append_str(&SSAVar::get_version(cx, s_var).to_string());
        } else if let Some(view) = view {
            sb.append_char('v' as u16);
            sb.append_str(&view.version.to_string());
        }
        let name: Option<JStr> = match view {
            // Java getName(): the isSuper/isThis checks come first.
            Some(view) if !Self::is_super(cx, this) && !InsnArg::is_this(cx, this) => Self::foreign_name(cx, view),
            _ => Self::get_name(cx, this),
        };
        if let Some(name) = &name {
            sb.append_str(" '");
            sb.append(name);
            sb.append_char('\'' as u16);
        }
        let type_ = if Self::data(cx, this).s_var.is_some() {
            Some(Self::get_type(cx, this))
        } else {
            view.map(|view| view.type_.clone())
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
    #[inline]
    fn data<'a>(cx: &'a Ctx<'_>, this: ArgId) -> &'a RegisterArg {
        Self::data_in(cx.body(), this)
    }

    #[inline]
    fn data_in(body: &MethodBody, this: ArgId) -> &RegisterArg {
        match &body.args[this].kind {
            InsnArgKind::RegisterArg(register) => register,
            _ => panic!("ClassCastException: InsnArg is not RegisterArg"),
        }
    }

    #[inline]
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
/// Keep the representative ArgId separately (BodyRef<ArgId> outside its body). Java
/// `HashSet<RegisterArg>.add` keeps the first-inserted instance for an equal key, and callers
/// read that instance (e.g. ExtractFieldInit calls `reg.isThis()`), so map key -> first-inserted
/// ArgId with insert-if-absent (`LinkedHashMap<RegisterArgKey, ArgId>` / `HashMap`).
/// A snapshot: regNum and SSAVar's regNum/version are final, but setSVar/resetSSAVar can
/// change Java equality later. Use only where the arg's sVar is not reassigned while keyed.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegisterArgKey {
    reg_num: i32,
    s_var: Option<SSAVarKey>,
}

impl RegisterArgKey {
    /// Fields read by Java `RegisterArg.equals` (regNum, `Objects.equals(sVar, ..)`) and
    /// `hashCode` (regNum).
    pub fn of(cx: &Ctx<'_>, arg: ArgId) -> Self {
        let data = RegisterArg::data(cx, arg);
        Self {
            reg_num: data.reg_num,
            s_var: data.s_var.map(|s_var| SSAVarKey::of(cx, s_var)),
        }
    }
}

impl JavaHash for RegisterArgKey {
    fn java_hash(&self) -> i32 {
        self.reg_num
    }
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for RegisterArg {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.s_var.trace(m);
		// Its `MethodBody::s_var_view`: display data only; its CodeVar is in a unit whose
		// CodeVar is a sweep root of its unit (`Unit.escaped_code_vars`).
	}
}

impl RegisterArg {
    /// PORTING.md 25 L1: `sVar` without a body (an `InsnTree` register).
    pub(crate) fn s_var_raw(&self) -> Option<SsaVarId> {
        self.s_var
    }
}
