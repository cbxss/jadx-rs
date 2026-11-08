// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IMethodDetails.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::clsp::simple_method_details::SimpleMethodDetails;
use crate::core::dex::attributes::a_type;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::methods::mutable_method_details::MutableMethodDetails;
use crate::core::utils::utils::{list_to_string_iterable_function, not_empty_collection};
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::{AttrRef, ClspMethodId, MethodId, MethodInfoId};
use crate::java::object::JavaObject;
use crate::java::{JStr, JStrBuilder, JavaHash};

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

/// Java `IMethodDetails.equals(Object)` as used by `Set<IMethodDetails>` (HASH_KEY_IDENTITY_JAVA).
///
/// Each implementor keeps its own Java `equals`:
/// - `MethodNode.equals` compares `mthInfo`; `ClspMethod.equals` compares `methodInfo`. There is one
///   `MethodNode` / `ClspMethod` per `MethodInfo` (and `MethodInfo` objects are interned), so ID
///   equality gives the same answer. `java_equals` below is the full root-reading form.
/// - `SimpleMethodDetails` / `MutableMethodDetails` do not override `equals`: identity.
/// - Different implementor classes are never equal (`getClass()` / `instanceof` checks).
impl PartialEq for MethodDetails {
    fn eq(&self, other: &MethodDetails) -> bool {
        match (self, other) {
            (MethodDetails::Mth(a), MethodDetails::Mth(b)) => a == b,
            (MethodDetails::Clsp(a), MethodDetails::Clsp(b)) => a == b,
            (MethodDetails::Simple(a), MethodDetails::Simple(b)) => a.ptr_eq(b),
            (MethodDetails::Mutable(a), MethodDetails::Mutable(b)) => a.ptr_eq(b),
            _ => false,
        }
    }
}

impl Eq for MethodDetails {}

/// Java `IMethodDetails.hashCode()`, dispatched to the implementor.
///
/// - `MethodNode.hashCode()` / `ClspMethod.hashCode()` are `mthInfo.hashCode()` /
///   `methodInfo.hashCode()`: the `MethodInfo.hash` field set by its constructor
///   (`calcHashCode()`), read here through the root exactly as Java does. Deterministic.
/// - `SimpleMethodDetails` / `MutableMethodDetails` do not override `hashCode`: the JVM identity
///   hash, which is run-dependent in Java; a per-variant constant stands in (no address hashing,
///   DIVERGENCES.md "identity hash"). Neither kind is ever put in a `HashSet<IMethodDetails>` today
///   (`MethodOverrideAttr.baseMethods` holds only `MethodNode` / `ClspMethod` entries).
pub fn hash_code(root: &RootNode, this: &MethodDetails) -> i32 {
    match this {
        MethodDetails::Mth(id) => MethodInfo::java_hash(root, MethodNode::get_method_info(root, *id)),
        MethodDetails::Clsp(id) => MethodInfo::java_hash(root, ClspMethod::get_method_info(root, *id)),
        MethodDetails::Simple(_) => 1,
        MethodDetails::Mutable(_) => 2,
    }
}

/// An element of a Java `HashSet<IMethodDetails>` (`MethodOverrideAttr.baseMethods`): the details
/// and the Java `hashCode()` of them (PORTING.md "Identity and equality": an `XKey` value struct
/// holding the fields Java's `equals`/`hashCode` read). Java's `hashCode()` reads
/// `MethodInfo.hash`, a final field, so the value never changes while the element is in the set;
/// `HashMap.Node.hash` keeps it per entry in Java too. `new` reads it with the root when the
/// element is created, before it is added (`hash_code`). `equals` is `MethodDetails`' own.
#[derive(Clone)]
pub struct MethodDetailsKey {
    details: MethodDetails,
    hash: i32,
}

impl MethodDetailsKey {
    pub fn new(root: &RootNode, details: MethodDetails) -> MethodDetailsKey {
        let hash = hash_code(root, &details);
        MethodDetailsKey { details, hash }
    }

    pub fn details(&self) -> &MethodDetails {
        &self.details
    }
}

impl PartialEq for MethodDetailsKey {
    fn eq(&self, other: &MethodDetailsKey) -> bool {
        self.details == other.details
    }
}

impl Eq for MethodDetailsKey {}

impl JavaHash for MethodDetailsKey {
    fn java_hash(&self) -> i32 {
        self.hash
    }
}

/// Java `String.valueOf(IMethodDetails)`: the implementor's own `toString()`.
impl JavaToString for MethodDetails {
    fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
        match self {
            MethodDetails::Mth(id) => MethodNode::to_jstring(&*cx.root, *id),
            MethodDetails::Clsp(id) => ClspMethod::to_jstring(cx, *id),
            MethodDetails::Simple(attr) => attr.get().to_jstring(&*cx.root),
            MethodDetails::Mutable(attr) => attr.get().to_jstring(),
        }
    }
}

/// Java `a.equals(b)` on two `IMethodDetails`, dispatched to the implementor's `equals`, reading
/// root data (`MethodInfo.equals`) exactly as Java does.
pub fn java_equals(root: &RootNode, a: &MethodDetails, b: &MethodDetails) -> bool {
    match (a, b) {
        // MethodNode.equals
        (MethodDetails::Mth(x), MethodDetails::Mth(y)) => MethodNode::java_equals(root, *x, *y),
        // ClspMethod.equals (ClspMethod.java:81): `this == o` or `methodInfo.equals(o.methodInfo)`
        (MethodDetails::Clsp(x), MethodDetails::Clsp(y)) => {
            x == y
                || MethodInfo::java_equals(
                    root,
                    ClspMethod::get_method_info(root, *x),
                    Some(ClspMethod::get_method_info(root, *y)),
                )
        }
        // Object.equals: identity
        (MethodDetails::Simple(x), MethodDetails::Simple(y)) => x.ptr_eq(y),
        (MethodDetails::Mutable(x), MethodDetails::Mutable(y)) => x.ptr_eq(y),
        // JAVA: getClass() != obj.getClass() / !(o instanceof ClspMethod)
        _ => false,
    }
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
        MethodDetails::Mth(id) => MethodNode::get_arg_types(root, *id).to_vec(),
        MethodDetails::Clsp(id) => ClspMethod::get_arg_types(root, *id).to_vec(),
        MethodDetails::Simple(attr) => attr.get().get_arg_types(root).to_vec(),
        MethodDetails::Mutable(attr) => attr.get().get_arg_types(),
    }
}

/// Java `List<ArgType> getTypeParameters()` (line 11). Owned snapshot, as for `get_arg_types`.
pub fn get_type_parameters(root: &RootNode, this: &MethodDetails) -> Vec<ArgType> {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_type_parameters(root, *id).to_vec(),
        MethodDetails::Clsp(id) => ClspMethod::get_type_parameters(root, *id).to_vec(),
        MethodDetails::Simple(attr) => attr.get().get_type_parameters().to_vec(),
        MethodDetails::Mutable(attr) => attr.get().get_type_parameters(),
    }
}

/// Java `List<ArgType> getThrows()` (line 13). Owned snapshot, as for `get_arg_types`.
pub fn get_throws(root: &RootNode, this: &MethodDetails) -> Vec<ArgType> {
    match this {
        MethodDetails::Mth(id) => MethodNode::get_throws(root, *id).into_items(),
        MethodDetails::Clsp(id) => ClspMethod::get_throws(root, *id).to_vec(),
        MethodDetails::Simple(attr) => attr.get().get_throws().to_vec(),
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
    // JAVA: `Utils.listToString(list)` calls each element's `toString()`; `ArgType.toString()`
    // reads no context, so its own `to_jstring()` is used (the `listToString(iterable, function)`
    // overload with the same text).
    let _ = cx;
    let arg_str = |t: &ArgType| t.to_jstring();
    let mut sb = JStrBuilder::new();
    sb.append_str("MD:");
    if not_empty_collection(Some(type_parameters)) {
        sb.append_char('<' as u16);
        sb.append(&list_to_string_iterable_function(type_parameters, arg_str));
        sb.append_str(">:");
    }
    sb.append_char('(' as u16);
    sb.append(&list_to_string_iterable_function(arg_types, arg_str));
    sb.append_str("):");
    sb.append(&return_type.to_jstring());
    if var_arg {
        sb.append_str(" VARARG");
    }
    if not_empty_collection(Some(throws)) {
        sb.append_str(" throws ");
        sb.append(&list_to_string_iterable_function(throws, arg_str));
    }
    sb.build()
}

/// Each implementor's own Java `toAttrString()` override, dispatched on the variant.
///
/// All four implementors override it as `IMethodDetails.super.toAttrString() + " (x)"`
/// (`MethodNode` " (m)", `ClspMethod` " (c)", `SimpleMethodDetails` " (s)",
/// `MutableMethodDetails` " (mut)"); each body lives in the implementor's file.
pub fn implementor_to_attr_string(cx: &Ctx<'_>, this: &MethodDetails) -> JStr {
	match this {
		MethodDetails::Mth(id) => MethodNode::to_attr_string(cx, *id),
		MethodDetails::Clsp(id) => ClspMethod::to_attr_string_cx(cx, *id),
		MethodDetails::Simple(attr) => Attr::to_attr_string_cx(&*attr.get_ref(), cx),
		MethodDetails::Mutable(attr) => Attr::to_attr_string_cx(&*attr.get_ref(), cx),
	}
}

/// PORTING 17g: an `IMethodDetails` value stored as an attribute (`AType.METHOD_DETAILS`).
///
/// Java stores the implementor object itself in the attribute storage. `MethodNode` and
/// `ClspMethod` are arena nodes, so the ref-enum is wrapped in this attribute object instead, and
/// every `METHOD_DETAILS` attribute is a `MethodDetailsAttr` (readers use
/// `n.get::<MethodDetailsAttr>(&a_type::METHOD_DETAILS).map(|a| a.get_ref().0.clone())`).
pub struct MethodDetailsAttr(pub MethodDetails);

impl MethodDetails {
	/// Java `n.addAttr(md)`: the attribute object for `add_attr_i_jadx_attribute` (PORTING 17g).
	///
	/// Java's attribute value is the implementor object itself. A `MethodNode` / `ClspMethod` is
	/// one object per method, so every insn that gets it holds the same object: its handle is the
	/// root column `method_details_attr` / `clsp_method_details_attr` (PORTING.md 26 B4), created
	/// the first time the method is added. `SimpleMethodDetails` / `MutableMethodDetails` values
	/// are new objects per creation in Java and are wrapped per call here.
	pub fn into_attr(self, root: &mut RootNode) -> AttrRef<dyn Attr> {
		let attr: AttrRef<MethodDetailsAttr> = match self {
			MethodDetails::Mth(id) => root
				.arenas
				.method_details_attr
				.get_or_insert_with(id, || AttrRef::new(MethodDetailsAttr(MethodDetails::Mth(id))))
				.clone(),
			MethodDetails::Clsp(id) => root
				.arenas
				.clsp_method_details_attr
				.get_or_insert_with(id, || AttrRef::new(MethodDetailsAttr(MethodDetails::Clsp(id))))
				.clone(),
			other => AttrRef::new(MethodDetailsAttr(other)),
		};
		attr.upcast(|a| a as _)
	}
}

/// `getClass().getName()` of the stored implementor object.
impl JavaObject for MethodDetailsAttr {
	fn java_class_name(&self) -> &'static str {
		match &self.0 {
			MethodDetails::Mth(_) => "jadx.core.dex.nodes.MethodNode",
			MethodDetails::Clsp(_) => "jadx.core.clsp.ClspMethod",
			MethodDetails::Simple(_) => "jadx.core.clsp.SimpleMethodDetails",
			MethodDetails::Mutable(_) => "jadx.core.dex.visitors.methods.MutableMethodDetails",
		}
	}
}

impl IJadxAttribute for MethodDetailsAttr {
	/// Java `IMethodDetails.getAttrType()` default (no implementor overrides it).
	fn get_attr_type(&self) -> AttrTypeKey {
		get_attr_type()
	}

	// JAVA: toAttrString() needs root data for MethodNode / ClspMethod / SimpleMethodDetails, so
	// it lives in `impl Attr` below (PORTING 17a).
}

/// Core attribute view (`ir/context.rs` `Attr`): the implementor's `toAttrString()`.
impl Attr for MethodDetailsAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		implementor_to_attr_string(cx, &self.0)
	}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::jadx_args::JadxArgs;
    use crate::core::dex::info::{class_info, method_info};
    use crate::core::dex::instructions::args::arg_type;
    use crate::java::JList;
    use crate::java::util::HashSet;

    /// `ClspMethod.hashCode()` / `MethodNode.hashCode()` are `MethodInfo.hashCode()`:
    /// `shortId.hashCode() + 31 * declClass.hashCode()`, so a `HashSet<IMethodDetails>` iterates
    /// in Java's order (DIVERGENCES.md "IMethodDetails hash").
    #[test]
    #[allow(deprecated)]
    fn method_details_key_hash_is_method_info_hash() {
        let mut root = RootNode::new_jadx_args(JadxArgs::new());
        let cls = class_info::from_name(&mut root, &JStr::from("a.b.C"));
        let mi = method_info::from_details(&mut root, cls, JStr::from("run"), JList::new(), arg_type::VOID.clone());
        let clsp = root.arenas.clsp_methods.alloc(ClspMethod::new(mi, Vec::new(), arg_type::VOID.clone(), Vec::new(), Vec::new(), 0));
        let expected = JStr::from("run()V")
            .java_hash()
            .wrapping_add(31i32.wrapping_mul(crate::core::dex::info::class_info::ClassInfo::java_hash(&root, cls)));
        assert_eq!(MethodInfo::java_hash(&root, mi), expected);
        let key = MethodDetailsKey::new(&root, MethodDetails::Clsp(clsp));
        assert_eq!(key.java_hash(), expected);
        assert!(key == MethodDetailsKey::new(&root, MethodDetails::Clsp(clsp)));
    }

    /// Java `HashMap` iteration order of keys added in `added` order to a table of `cap` buckets
    /// (no resize, no treeify): bucket `(h ^ (h >>> 16)) & (cap - 1)` ascending, then insertion order.
    fn java_order(added: &[(MethodDetails, i32)], cap: i32) -> Vec<MethodDetails> {
        let mut v: Vec<(i32, usize, MethodDetails)> = added
            .iter()
            .enumerate()
            .map(|(i, (d, h))| ((h ^ ((*h as u32) >> 16) as i32) & (cap - 1), i, d.clone()))
            .collect();
        v.sort_by_key(|(b, i, _)| (*b, *i));
        v.into_iter().map(|(_, _, d)| d).collect()
    }

    /// A multi-element `baseMethods` (`HashSet<IMethodDetails>`), also after `Utils.mergeSets`,
    /// iterates in Java's order for the elements' `MethodInfo` hashes; that order is what
    /// `MethodOverrideAttr.toString()` prints.
    #[test]
    #[allow(deprecated)]
    fn method_details_key_set_iterates_in_java_order() {
        let mut root = RootNode::new_jadx_args(JadxArgs::new());
        let cls = class_info::from_name(&mut root, &JStr::from("a.b.C"));
        let other_cls = class_info::from_name(&mut root, &JStr::from("x.Y"));
        let mut keys: Vec<(MethodDetails, i32)> = Vec::new();
        for (i, name) in ["run", "onCreate", "get", "set", "toString", "a"].iter().enumerate() {
            let c = if i % 2 == 0 { cls } else { other_cls };
            let mi = method_info::from_details(&mut root, c, JStr::from(*name), JList::new(), arg_type::VOID.clone());
            let clsp =
                root.arenas.clsp_methods.alloc(ClspMethod::new(mi, Vec::new(), arg_type::VOID.clone(), Vec::new(), Vec::new(), 0));
            let d = MethodDetails::Clsp(clsp);
            keys.push((d.clone(), MethodInfo::java_hash(&root, mi)));
        }
        let (first_keys, second_keys) = keys.split_at(4);
        let mut first: HashSet<MethodDetailsKey> = HashSet::new();
        for (d, _) in first_keys {
            first.add(MethodDetailsKey::new(&root, d.clone()));
        }
        let mut second: HashSet<MethodDetailsKey> = HashSet::new();
        for (d, _) in second_keys {
            second.add(MethodDetailsKey::new(&root, d.clone()));
        }
        // `new HashSet<>()`: 16 buckets on first put.
        let first_order = java_order(first_keys, 16);
        let second_order = java_order(second_keys, 16);
        let iter_order = |set: &HashSet<MethodDetailsKey>| set.iter().map(|k| k.details().clone()).collect::<Vec<_>>();
        assert!(iter_order(&first) == first_order);
        assert!(iter_order(&second) == second_order);
        // `mergeSets`: `new HashSet<>(4 + 2)` (8 buckets), addAll(first) then addAll(second).
        let added: Vec<(MethodDetails, i32)> = first_order
            .iter()
            .chain(second_order.iter())
            .map(|d| keys.iter().find(|(k, _)| k == d).unwrap().clone())
            .collect();
        let merged = crate::core::utils::utils::merge_sets(first, second);
        assert!(iter_order(&merged) == java_order(&added, 8));
    }
}
