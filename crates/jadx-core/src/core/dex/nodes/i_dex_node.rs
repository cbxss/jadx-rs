// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IDexNode.java

use crate::api::data::i_rename_node::IRenameNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::java::jstr::JStr;

/// Java `public interface IDexNode extends IRenameNode`.
///
/// Interface with open implementors (`PackageNode`, `ClassNode`, `FieldNode`, `MethodNode`; the
/// abstract `NotificationAttrNode` has no own ID and gets its implementation through the
/// subclasses) -> `trait`. The `extends IRenameNode` clause is the supertrait bound.
///
/// TYPES.tsv: scope `value`, equality `identity|java`. All implementors are root-scope arena nodes
/// addressed by ID, so the members follow the `IPackageUpdate` convention. `Self` is the implementor's
/// arena struct (`ClassNode`, `MethodNode`, `FieldNode`, `PackageNode`), so callers that hold only an
/// ID write `<ClassNode as IDexNode>::type_name(root, id)`. `type Id` is that struct's identity type
/// (`ClassId`, `MethodId`, `FieldId`, `PackageId`), and each member is an associated function taking
/// `root` plus `this: Self::Id`. A `&self` method could not reach the `RootNode` that `root()` returns,
/// because the node structs hold no reference to it. `rename_string` (from `IRenameNode`) uses the same
/// convention, so every rename call site goes through `<Struct as IRenameNode>::rename_string(root,
/// id, ..)` and never needs the struct itself.
///
/// Open point (guide gap, not decided here): Java passes "some IDexNode" as a value (`ErrorsCounter.
/// formatMsg(IDexNode, String)`, `TypeGen.literalToString(.., IDexNode, ..)`, the
/// `AnyRenameCondition` `BiPredicate<String, IDexNode>`). This trait has an associated type and no
/// `self` receiver, so it is not dyn-compatible and has no value type of its own. Callers that are
/// generic over the implementor (`N: IDexNode` with `(root, N::Id)`) work today. Callers that store or
/// pass a value of unknown implementor need a decision in the guide (a closed enum over the four
/// `Id`s, for example).
///
/// The identity type is the supertrait's `IRenameNode::Id` (one `Id` per implementor). Declaring a
/// second `type Id` here would make `Self::Id` ambiguous, so `impl IDexNode for X` blocks must not
/// repeat `type Id`; it is set once in `impl IRenameNode for X`.
pub trait IDexNode: IRenameNode {
	/// Java `String typeName()` (`"class"`, `"method"`, `"field"`, `"package"`).
	fn type_name(root: &RootNode, this: Self::Id) -> JStr;

	/// Java `RootNode root()`. The node belongs to the single `RootNode` the caller holds, so the
	/// implementation returns that same root (`ClassNode.root` / `PackageNode.root` in Java, which are
	/// not stored in the Rust struct). This is an identity function: it returns its `root` argument,
	/// so a caller that holds only an ID must already hold the root. Java call sites such as
	/// `node.root().getErrorsCounter()` become `root.errors_counter` (or the `root` parameter) where
	/// the caller has the root.
	fn root<'a>(root: &'a RootNode, this: Self::Id) -> &'a RootNode;

	/// Java `String getInputFileName()`. `ClassNode.inputFileName` is null until set (OWNERSHIP.tsv
	/// `ClassNode.inputFileName` -> `Option<JStr>`), so `ClassNode` returns `None` in that case.
	/// `FieldNode`/`MethodNode` return their parent class's value, so they forward the same `Option`.
	/// `PackageNode` returns the empty string, never null: its implementation must return
	/// `Some(JStr::from(""))`, not `None`. A caller that concatenates the result (Java `"" + null`
	/// renders as `"null"`) must render `None` as the text `null`.
	fn get_input_file_name(root: &RootNode, this: Self::Id) -> Option<JStr>;

	/// Java `toString()` of the implementor's dynamic type, which Java callers reach by concatenating
	/// an `IDexNode` (`ErrorsCounter.formatMsg`: `msg + " in " + node.typeName() + ": " + node + ...`).
	/// Each implementor's Java text: `ClassNode` -> `clsInfo.getFullName()`; `MethodNode` ->
	/// `parentClass + "." + name + "(" + listToString(argTypes) + "):" + retType`; `FieldNode` ->
	/// `declClass + "." + name + " :" + type`; `PackageNode` -> `pkgInfo.getFullName()`. Takes `root`
	/// (plus the ID) because the text is read from root data (`ClassInfo`, `MethodInfo`, `FieldInfo`,
	/// `PackageInfo`), not from `&self`.
	fn to_jstring(root: &RootNode, this: Self::Id) -> JStr;
}
