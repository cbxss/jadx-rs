// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/AType.java

//! Attribute types enumeration, using identity keys for attribute storage.
//!
//! `TYPES.tsv` maps `AType<T>` and `IJadxAttrType<T>` to `AttrTypeKey`.
//! Each static retains a distinct key; cloning a key preserves its identity.
//! The Java type arguments are recorded below because the mapped key is erased.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::{
    self, AttrTypeKey,
};

// class, method, field, insn
/// `AType<AttrList<CodeComment>>`
pub static CODE_COMMENTS: LazyLock<AttrTypeKey> = LazyLock::new(new);

// class, method, field
/// `AType<RenameReasonAttr>`
pub static RENAME_REASON: LazyLock<AttrTypeKey> = LazyLock::new(new);

// class, method
/// `AType<AttrList<JadxError>>`: code failed to decompile
pub static JADX_ERROR: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<JadxCommentsAttr>`: additional info about decompilation
pub static JADX_COMMENTS: LazyLock<AttrTypeKey> = LazyLock::new(new);

// class
/// `AType<EnumClassAttr>`
pub static ENUM_CLASS: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<EnumMapAttr>`
pub static ENUM_MAP: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<ClassTypeVarsAttr>`
pub static CLASS_TYPE_VARS: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<AnonymousClassAttr>`
pub static ANONYMOUS_CLASS: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<InlinedAttr>`
pub static INLINED: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<DecompileModeOverrideAttr>`
pub static DECOMPILE_MODE_OVERRIDE: LazyLock<AttrTypeKey> = LazyLock::new(new);

// field
/// `AType<FieldInitInsnAttr>`
pub static FIELD_INIT_INSN: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<FieldReplaceAttr>`
pub static FIELD_REPLACE: LazyLock<AttrTypeKey> = LazyLock::new(new);

// method
/// `AType<LocalVarsDebugInfoAttr>`
pub static LOCAL_VARS_DEBUG_INFO: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<MethodInlineAttr>`
pub static METHOD_INLINE: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<MethodReplaceAttr>`
pub static METHOD_REPLACE: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<MethodBridgeAttr>`
pub static BRIDGED_BY: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<SkipMethodArgsAttr>`
pub static SKIP_MTH_ARGS: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<MethodOverrideAttr>`
pub static METHOD_OVERRIDE: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<MethodTypeVarsAttr>`
pub static METHOD_TYPE_VARS: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<AttrList<TryCatchBlockAttr>>`
pub static TRY_BLOCKS_LIST: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<CodeFeaturesAttr>`
pub static METHOD_CODE_FEATURES: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<MethodThrowsAttr>`
pub static METHOD_THROWS: LazyLock<AttrTypeKey> = LazyLock::new(new);

// region
/// `AType<DeclareVariablesAttr>`
pub static DECLARE_VARIABLES: LazyLock<AttrTypeKey> = LazyLock::new(new);

// block
/// `AType<PhiListAttr>`
pub static PHI_LIST: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<ForceReturnAttr>`
pub static FORCE_RETURN: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<AttrList<LoopInfo>>`
pub static LOOP: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<AttrList<EdgeInsnAttr>>`
pub static EDGE_INSN: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<AttrList<SpecialEdgeAttr>>`
pub static SPECIAL_EDGE: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<TmpEdgeAttr>`
pub static TMP_EDGE: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<TryCatchBlockAttr>`
pub static TRY_BLOCK: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<ExcSplitCrossAttr>`
pub static EXC_SPLIT_CROSS: LazyLock<AttrTypeKey> = LazyLock::new(new);

// block or insn
/// `AType<ExcHandlerAttr>`
pub static EXC_HANDLER: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<CatchAttr>`
pub static EXC_CATCH: LazyLock<AttrTypeKey> = LazyLock::new(new);

// instruction
/// `AType<LoopLabelAttr>`
pub static LOOP_LABEL: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<AttrList<JumpInfo>>`
pub static JUMP: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<IMethodDetails>`
pub static METHOD_DETAILS: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<GenericInfoAttr>`
pub static GENERIC_INFO: LazyLock<AttrTypeKey> = LazyLock::new(new);
/// `AType<RegionRefAttr>`
pub static REGION_REF: LazyLock<AttrTypeKey> = LazyLock::new(new);

// register
/// `AType<RegDebugInfoAttr>`
pub static REG_DEBUG_INFO: LazyLock<AttrTypeKey> = LazyLock::new(new);

/// Java's implicit public no-argument constructor, mapped to a fresh identity key.
pub fn new() -> AttrTypeKey {
    i_jadx_attr_type::create()
}
