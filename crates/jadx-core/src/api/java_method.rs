// Ported from jadx-core/src/main/java/jadx/api/JavaMethod.java

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::java_class::JavaClass;
use crate::api::java_node::JavaNode;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::method_override_attr::MethodOverrideAttr;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{try_to_resolve_class_alias_root_node_arg_type, ArgType};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{MethodId, MethodInfoId, Shared};
use crate::java::{JList, JStr};

/// Java `public final class JavaMethod implements JavaNode`.
///
/// TYPES.tsv: value scope, `java` equality. `mth` is a root arena node (`MethodId`), so every
/// member reading it takes `root`. `equals` / `hashCode` / `toString` delegate to `MethodNode`,
/// which reads the root: they are `java_equals`, `java_hash` and `to_jstring` taking `root`.
///
/// `Clone`: `JavaVariable` holds a `JavaMethod` by value (Java shares the reference).
#[derive(Clone)]
pub struct JavaMethod {
	mth: MethodId,
	parent: JavaClass,
}

impl JavaMethod {
	/// Java `JavaMethod(JavaClass cls, MethodNode m)` (package-private).
	pub(crate) fn new(cls: JavaClass, m: MethodId) -> JavaMethod {
		JavaMethod { parent: cls, mth: m }
	}

	// getName / getFullName / getDeclaringClass / getTopParentClass: see
	// `impl JavaNode for JavaMethod` below.

	/// Java `AccessInfo getAccessFlags()` (returns the method's own object; `MethodNode` hands
	/// out a clone of the handle).
	pub fn get_access_flags(&self, root: &RootNode) -> AccessInfo {
		MethodNode::get_access_flags(root, self.mth)
	}

	/// Java `List<ArgType> getArguments()`. `ArgType.tryToResolveClassAlias` may intern a
	/// `ClassInfo`, so it takes `&mut RootNode`; `mth.root()` is `root`.
	pub fn get_arguments(&self, root: &mut RootNode) -> JList<ArgType> {
		let mth_info: MethodInfoId = MethodNode::get_method_info(root, self.mth);
		let info_arg_types: &[ArgType] = MethodInfo::get_arguments_types(root, mth_info);
		if info_arg_types.is_empty() {
			return JList::empty_list();
		}
		// Copy the handles out: the mapping function needs `&mut RootNode`.
		let arguments: Vec<ArgType> = MethodNode::get_arg_types(root, self.mth).to_vec();
		utils::collection_map(&arguments, |type_: &ArgType| try_to_resolve_class_alias_root_node_arg_type(root, type_))
	}

	/// Java `ArgType getReturnType()`.
	pub fn get_return_type(&self, root: &mut RootNode) -> ArgType {
		let ret_type: ArgType = MethodNode::get_return_type(root, self.mth);
		try_to_resolve_class_alias_root_node_arg_type(root, &ret_type)
	}

	// getUseIn: see `impl JavaNode for JavaMethod` below.

	/// Java `List<JavaNode> getUsed()`. `MethodNode.getUsed()` prunes invalid entries
	/// (`removeInvalidMethodsUsed`), so it takes `&mut RootNode`. `convertNodes` caches into the
	/// nodes and returns fresh `JavaNode` objects, so the list owns them (`Box<dyn JavaNode>`).
	pub fn get_used(&self, root: &mut RootNode) -> JList<Box<dyn JavaNode>> {
		// Java passes `Set<MethodNode>` as `Collection<? extends ICodeNodeRef>`, in the set's
		// iteration order.
		let nodes_list: JList<CodeNodeRef> = JList::from(
			MethodNode::get_used(root, self.mth)
				.iter()
				.map(|m| CodeNodeRef::Method(m.id))
				.collect::<Vec<_>>(),
		);
		let decl_cls: &JavaClass = self.get_declaring_class().expect("NPE: JavaMethod.getDeclaringClass");
		let decompiler: Shared<JadxDecompiler> = decl_cls.get_root_decompiler();
		JadxDecompiler::convert_nodes(&decompiler, root, &nodes_list)
	}

	/// Java `List<MethodInfo> getUnresolvedUsed()` (internal list).
	pub fn get_unresolved_used<'a>(&self, root: &'a RootNode) -> &'a [MethodInfoId] {
		MethodNode::get_unresolved_used(root, self.mth)
	}

	/// Java `boolean callsSelf()`.
	pub fn calls_self(&self, root: &RootNode) -> bool {
		MethodNode::calls_self(root, self.mth)
	}

	/// Java `List<JavaMethod> getOverrideRelatedMethods()`. `convertMethodNode` caches into
	/// `MethodNode.javaNode`, so it takes `&mut RootNode`; the list holds `JavaMethod` handles
	/// (Java shares the cached object; `JavaMethod` is a cheap `Clone`).
	pub fn get_override_related_methods(&self, root: &mut RootNode) -> JList<JavaMethod> {
		let ovrd_attr: Option<Shared<MethodOverrideAttr>> =
			root.arenas.methods[self.mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
		let ovrd_attr: Shared<MethodOverrideAttr> = match ovrd_attr {
			None => return JList::empty_list(),
			Some(a) => a,
		};
		let decompiler: Shared<JadxDecompiler> =
			self.get_declaring_class().expect("NPE: JavaMethod.getDeclaringClass").get_root_decompiler();
		// Copy the IDs out so the attribute guard is not held across the conversion calls.
		let related_shared: Shared<Vec<MethodId>> = ovrd_attr.get().get_related_mth_nodes();
		let related: Vec<MethodId> = related_shared.get_ref().iter().copied().collect();
		JList::from(
			related
				.into_iter()
				.map(|m| JadxDecompiler::convert_method_node(&decompiler, root, m))
				.collect::<Vec<_>>(),
		)
	}

	/// Java `boolean isConstructor()`.
	pub fn is_constructor(&self, root: &RootNode) -> bool {
		MethodInfo::is_constructor(root, MethodNode::get_method_info(root, self.mth))
	}

	/// Java `boolean isClassInit()`.
	pub fn is_class_init(&self, root: &RootNode) -> bool {
		MethodInfo::is_class_init(root, MethodNode::get_method_info(root, self.mth))
	}

	// getDefPos: see `impl JavaNode for JavaMethod` below.

	/// Java `String getCodeStr()`. `MethodNode.getCodeStr()` decompiles the top parent class
	/// (`getTopParentClass().getCode()`), so it takes `cx` like the `MethodNode` port.
	pub fn get_code_str(&self, cx: &mut Ctx<'_>) -> JStr {
		MethodNode::get_code_str(cx, self.mth)
	}

	// removeAlias / isOwnCodeAnnotation / getCodeNodeRef: see `impl JavaNode for JavaMethod`
	// below.

	/// Java `@ApiStatus.Internal MethodNode getMethodNode()`. Internal API. Not Stable!
	pub fn get_method_node(&self) -> MethodId {
		self.mth
	}

	/// Java `int hashCode()`.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		MethodNode::java_hash(root, self.mth)
	}

	/// Java `boolean equals(Object o)`. `o instanceof JavaMethod` is the parameter type; no Java
	/// caller passes null or another type.
	pub fn java_equals(&self, root: &RootNode, o: &JavaMethod) -> bool {
		std::ptr::eq(self, o) || MethodNode::java_equals(root, self.mth, o.mth)
	}

	/// Java `String toString()`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		MethodNode::to_jstring(root, self.mth)
	}
}

impl JavaNode for JavaMethod {
	/// Java `ICodeNodeRef getCodeNodeRef()`.
	fn get_code_node_ref(&self) -> CodeNodeRef {
		CodeNodeRef::Method(self.mth)
	}

	/// Java `String getName()`: `mth.getAlias()`. Never null for a method.
	fn get_name(&self, root: &RootNode) -> Option<JStr> {
		Some(MethodNode::get_alias(root, self.mth))
	}

	/// Java `String getFullName()`.
	fn get_full_name(&self, root: &RootNode) -> JStr {
		MethodInfo::get_full_name(root, MethodNode::get_method_info(root, self.mth))
	}

	/// Java `JavaClass getDeclaringClass()`.
	fn get_declaring_class(&self) -> Option<&JavaClass> {
		Some(&self.parent)
	}

	/// Java `JavaClass getTopParentClass()`.
	fn get_top_parent_class(&self, root: &mut RootNode) -> Option<JavaClass> {
		// JAVA: return parent.getTopParentClass();
		Some(self.parent.get_top_parent_class(root))
	}

	/// Java `int getDefPos()`.
	fn get_def_pos(&self, root: &RootNode) -> i32 {
		root.arenas.methods[self.mth].get_def_position()
	}

	/// Java `List<JavaNode> getUseIn()`.
	fn get_use_in(&self, root: &mut RootNode) -> JList<Box<dyn JavaNode>> {
		// JAVA: return getDeclaringClass().getRootDecompiler().convertNodes(mth.getUseIn());
		let decl_cls: &JavaClass = self.get_declaring_class().expect("NPE: JavaMethod.getDeclaringClass");
		// Java passes `List<MethodNode>` as `Collection<? extends ICodeNodeRef>`.
		let nodes_list: JList<CodeNodeRef> =
			JList::from(MethodNode::get_use_in(root, self.mth).iter().map(|m| CodeNodeRef::Method(*m)).collect::<Vec<_>>());
		let decompiler: Shared<JadxDecompiler> = decl_cls.get_root_decompiler();
		JadxDecompiler::convert_nodes(&decompiler, root, &nodes_list)
	}

	/// Java `void removeAlias()`.
	fn remove_alias(&self, root: &mut RootNode) {
		let mth_info = MethodNode::get_method_info(root, self.mth);
		MethodInfo::remove_alias(root, mth_info);
	}

	/// Java `boolean isOwnCodeAnnotation(ICodeAnnotation ann)`.
	fn is_own_code_annotation(&self, root: &RootNode, ann: &Shared<dyn ICodeAnnotation>) -> bool {
		if ann.get().get_ann_type() == AnnType::METHOD {
			// ann.equals(mth): an annotation of type METHOD is an ICodeNodeRef (MethodNode).
			return match ann.downcast::<CodeNodeRef>(|a| a as &dyn std::any::Any) {
				Some(node_ref) => {
					let node_ref = node_ref.get().clone();
					node_ref.java_equals(root, &CodeNodeRef::Method(self.mth))
				}
				// JAVA: a non-MethodNode annotation's equals(mth) is false
				None => false,
			};
		}
		false
	}
}
