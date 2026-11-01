// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IMethodDetails.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;

use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::clsp::simple_method_details::SimpleMethodDetails;
use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::methods::mutable_method_details::MutableMethodDetails;
use crate::core::utils::utils::{list_to_string_iterable, not_empty_collection};
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClspMethodId, MethodId, MethodInfoId};
use crate::java::{JStr, JStrBuilder};

/// Java `public interface IMethodDetails extends IJadxAttribute`.
///
/// TYPES.tsv: kind `interface`, Rust type `MethodDetails`, `ref-enum`, equality `identity|java`,
/// implementors `ClspMethod`, `SimpleMethodDetails`, `MethodNode`, `MutableMethodDetails`. The
/// implementor set is closed, so the interface value is the enum `MethodDetails` (PORTING.md
/// "interface as closed sum"), not a trait. This is the same shape as `IContainer` / `Container`.
///
/// The enum holds the four implementors' handles (OWNERSHIP.tsv `MethodOverrideAttr.overrideList`:
/// `enum Mth(MethodId)|Clsp(ClspMethodId)|Simple|Mutable, not AttrId`):
/// - `Mth`: `MethodNode`, a root-scope arena object addressed by `MethodId`.
/// - `Clsp`: `ClspMethod`, a root-scope arena object addressed by `ClspMethodId`.
/// - `Simple` / `Mutable`: attribute objects, held as `AttrRef` handles (TYPES.tsv `attr`).
///
/// The `IJadxAttribute` supertrait is not expressed on the enum. `getAttrType` and `toAttrString`
/// are the interface's defaults, so they are free functions here (`get_attr_type`,
/// `to_attr_string`). Each attribute implementor (`SimpleMethodDetails`, `MutableMethodDetails`,
/// `MethodNode`) calls them from its own `IJadxAttribute` impl.
///
/// The seven abstract members are free functions taking `root` (or `cx` for `to_attr_string`) and
/// `this: &MethodDetails`. Each one matches on the variant and delegates to the implementor's own
/// function, so every override body exists in exactly one place. `&MethodDetails` is taken by
/// reference because the attribute variants are not `Copy`.
#[derive(Clone)]
pub enum MethodDetails {
    /// Java `MethodNode` (root arena, `MethodId`).
    Mth(MethodId),
    /// Java `ClspMethod` (root arena, `ClspMethodId`).
    Clsp(ClspMethodId),
    /// Java `SimpleMethodDetails` (attribute, `AttrRef<SimpleMethodDetails>`).
    Simple(AttrRef<SimpleMethodDetails>),
    /// Java `MutableMethodDetails` (attribute, `AttrRef<MutableMethodDetails>`).
    Mutable(AttrRef<MutableMethodDetails>),
}

/// Java `MethodInfo getMethodInfo()` (line 5).
///
/// Returns the `MethodInfoId`: `MethodInfo` is a root-scope object (TYPES.tsv `root`).
pub fn get_method_info(root: &RootNode, this: &MethodDetails) -> MethodInfoId {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_method_info(root, *id),
        MethodDetails::Clsp(id) => ClspMethod::get_method_info(root, *id),
        MethodDetails::Simple(attr) => attr.get().get_method_info(),
        MethodDetails::Mutable(attr) => attr.get().get_method_info(),
    }
}

/// Java `ArgType getReturnType()` (line 7).
///
/// `ArgType` is an `Arc` handle, so the result is an owned clone of the stored type.
pub fn get_return_type(root: &RootNode, this: &MethodDetails) -> ArgType {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_return_type(root, *id),
        MethodDetails::Clsp(id) => ClspMethod::get_return_type(root, *id),
        MethodDetails::Simple(attr) => attr.get().get_return_type(root),
        MethodDetails::Mutable(attr) => attr.get().get_return_type(),
    }
}

/// Java `List<ArgType> getArgTypes()` (line 9).
///
/// Returns an owned `Vec<ArgType>` snapshot, not a `&[ArgType]`. `MutableMethodDetails` keeps its
/// list inside a `Shared` mutex, so no borrow can outlive the guard. Java's
/// `MutableMethodDetails.getArgTypes()` returns an `unmodifiableList`, and its setter replaces the
/// field rather than mutating the list, so the snapshot is observably the same as Java's live list.
pub fn get_arg_types(root: &RootNode, this: &MethodDetails) -> Vec<ArgType> {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_arg_types(root, *id),
        MethodDetails::Clsp(id) => ClspMethod::get_arg_types(root, *id),
        MethodDetails::Simple(attr) => attr.get().get_arg_types(root),
        MethodDetails::Mutable(attr) => attr.get().get_arg_types(),
    }
}

/// Java `List<ArgType> getTypeParameters()` (line 11). Owned snapshot, as for `get_arg_types`.
pub fn get_type_parameters(root: &RootNode, this: &MethodDetails) -> Vec<ArgType> {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_type_parameters(root, *id),
        MethodDetails::Clsp(id) => ClspMethod::get_type_parameters(root, *id),
        MethodDetails::Simple(attr) => attr.get().get_type_parameters(),
        MethodDetails::Mutable(attr) => attr.get().get_type_parameters(),
    }
}

/// Java `List<ArgType> getThrows()` (line 13). Owned snapshot, as for `get_arg_types`.
pub fn get_throws(root: &RootNode, this: &MethodDetails) -> Vec<ArgType> {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_throws(root, *id),
        MethodDetails::Clsp(id) => ClspMethod::get_throws(root, *id),
        MethodDetails::Simple(attr) => attr.get().get_throws(),
        MethodDetails::Mutable(attr) => attr.get().get_throws(),
    }
}

/// Java `boolean isVarArg()` (line 15).
pub fn is_var_arg(root: &RootNode, this: &MethodDetails) -> bool {
    match this {
        MethodDetails::Mth(id) => MethodNode::is_var_arg(root, *id),
        MethodDetails::Clsp(id) => ClspMethod::is_var_arg(root, *id),
        MethodDetails::Simple(attr) => attr.get().is_var_arg(),
        MethodDetails::Mutable(attr) => attr.get().is_var_arg(),
    }
}

/// Java `int getRawAccessFlags()` (line 17).
pub fn get_raw_access_flags(root: &RootNode, this: &MethodDetails) -> i32 {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_raw_access_flags(root, *id),
        MethodDetails::Clsp(id) => ClspMethod::get_raw_access_flags(root, *id),
        MethodDetails::Simple(attr) => attr.get().get_raw_access_flags(),
        MethodDetails::Mutable(attr) => attr.get().get_raw_access_flags(),
    }
}

/// Java `default AType<IMethodDetails> getAttrType()` (line 19): `return AType.METHOD_DETAILS;`.
///
/// The Java default does not read `this`, so it takes no receiver. Every implementor inherits it
/// unless it overrides it, and the implementors' `IJadxAttribute::get_attr_type` impls delegate here.
pub fn get_attr_type() -> AttrTypeKey {
    *a_type::METHOD_DETAILS
}

/// Java `default String toAttrString()` (line 23), reading the members through `this`.
///
/// Takes `cx` because `Utils.listToString` of `ArgType` elements goes through
/// `JavaToString::java_to_string(cx)` (`ir/context.rs`). The reads come from `cx.root`.
/// Implementors whose Java `toAttrString()` appends a suffix call this and append their own text.
/// The Java getter order is kept: type parameters, arg types, return type, varargs, throws.
pub fn to_attr_string(cx: &Ctx<'_>, this: &MethodDetails) -> JStr {
    let root: &RootNode = &*cx.root;
    let type_parameters = get_type_parameters(root, this);
    let arg_types = get_arg_types(root, this);
    let return_type = get_return_type(root, this);
    let var_arg = is_var_arg(root, this);
    let throws = get_throws(root, this);
    to_attr_string_text(cx, &type_parameters, &arg_types, &return_type, var_arg, &throws)
}

/// The text of the Java default `toAttrString()` body, over the values its getters return.
///
/// Split out of `to_attr_string` because `SimpleMethodDetails` and `MutableMethodDetails` have no
/// `MethodDetails` handle to pass (their `Attr` method receives only `&self`). Those implementors
/// read their own getters and call this with the values. Logic and literals match Java
/// `IMethodDetails.toAttrString()`.
pub fn to_attr_string_text(
    cx: &Ctx<'_>,
    type_parameters: &[ArgType],
    arg_types: &[ArgType],
    return_type: &ArgType,
    var_arg: bool,
    throws: &[ArgType],
) -> JStr {
    let mut sb = JStrBuilder::new();
    sb.append_str("MD:");
    if not_empty_collection(Some(type_parameters)) {
        sb.append_char('<' as u16);
        sb.append(&list_to_string_iterable(cx, type_parameters));
        sb.append_str(">:");
    }
    sb.append_char('(' as u16);
    sb.append(&list_to_string_iterable(cx, arg_types));
    sb.append_str("):");
    sb.append(&return_type.to_jstring());
    if var_arg {
        sb.append_str(" VARARG");
    }
    if not_empty_collection(Some(throws)) {
        sb.append_str(" throws ");
        sb.append(&list_to_string_iterable(cx, throws));
    }
    sb.build()
}
