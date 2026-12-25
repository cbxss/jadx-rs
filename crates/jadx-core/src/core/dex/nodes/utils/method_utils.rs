// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/utils/MethodUtils.java

//! Java `public class MethodUtils`.
//!
//! TYPES.tsv: scope `value`, equality `identity`. Its only field `root` is the `RootNode`
//! back-reference (OWNERSHIP.tsv `MethodUtils.root`: `/*&RootNode param*/`), so the struct has no
//! fields and every method takes `root` (or `cx` when it reads a method body) as a parameter.
//! Methods reaching `RootNode.resolveMethod` / `resolveClass(ArgType)` take `&mut` because those
//! intern `ClassInfo` (Java `ClassInfo.fromType` cache) and so take `&mut RootNode`.

use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_graph::ClspGraph;
use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_bridge_attr::MethodBridgeAttr;
use crate::core::dex::attributes::nodes::method_override_attr::MethodOverrideAttr;
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils::get_one_collection;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, ClassId, ClassInfoId, ClspClassId, ClspMethodId, InsnId, MethodId, MethodInfoId};
use crate::java::JList;

/// Java `public class MethodUtils`. The `root` field is passed to each method instead.
#[derive(Clone, Default)]
pub struct MethodUtils {}

impl MethodUtils {
	/// Java `public MethodUtils(RootNode rootNode)`: `this.root = rootNode;`.
	/// The root back-reference is a parameter of every method, so nothing is stored.
	pub fn new(_root_node: &RootNode) -> MethodUtils {
		MethodUtils {}
	}

	/// Java `@Nullable public IMethodDetails getMethodDetails(BaseInvokeNode invokeNode)`.
	pub fn get_method_details_base_invoke_node(&self, cx: &mut Ctx<'_>, invoke_node: InsnId) -> Option<MethodDetails> {
		// Java: IMethodDetails methodDetails = invokeNode.get(AType.METHOD_DETAILS);
		let method_details: Option<MethodDetails> = {
			cx.body().insns[invoke_node]
				.get::<i_method_details::MethodDetailsAttr>(&a_type::METHOD_DETAILS)
				.map(|a| a.get_ref().0.clone())
		};
		if let Some(method_details) = method_details {
			return Some(method_details);
		}
		let call_mth: MethodInfoId = BaseInvokeNode::get_call_mth(cx, invoke_node);
		self.get_method_details_method_info(&mut *cx.root, call_mth)
	}

	/// Java `@Nullable public IMethodDetails getMethodDetails(MethodInfo callMth)`.
	pub fn get_method_details_method_info(&self, root: &mut RootNode, call_mth: MethodInfoId) -> Option<MethodDetails> {
		let mth_node: Option<MethodId> = root.resolve_method(call_mth);
		if let Some(mth_node) = mth_node {
			return Some(MethodDetails::Mth(mth_node));
		}
		ClspGraph::get_method_details(root, call_mth)
	}

	/// Java `@Nullable public MethodNode resolveMethod(BaseInvokeNode invokeNode)`.
	pub fn resolve_method(&self, cx: &mut Ctx<'_>, invoke_node: InsnId) -> Option<MethodId> {
		let method_details: Option<MethodDetails> = self.get_method_details_base_invoke_node(cx, invoke_node);
		// Java: if (methodDetails instanceof MethodNode) return (MethodNode) methodDetails;
		if let Some(MethodDetails::Mth(mth)) = method_details {
			return Some(mth);
		}
		None
	}

	/// Java `public boolean isSkipArg(BaseInvokeNode invokeNode, InsnArg arg)`.
	pub fn is_skip_arg(&self, cx: &mut Ctx<'_>, invoke_node: InsnId, arg: ArgId) -> bool {
		let mth: Option<MethodId> = self.resolve_method(cx, invoke_node);
		let mth = match mth {
			None => return false,
			Some(mth) => mth,
		};
		let skip_args_attr: Option<AttrRef<SkipMethodArgsAttr>> =
			cx.root.arenas.methods[mth].get::<SkipMethodArgsAttr>(&a_type::SKIP_MTH_ARGS);
		let skip_args_attr = match skip_args_attr {
			None => return false,
			Some(attr) => attr,
		};
		let arg_index: i32 = InsnNode::get_arg_index(cx, invoke_node, arg);
		skip_args_attr.get().is_skip_int(arg_index)
	}

	/// Java `public boolean isMethodArgsOverloaded(ArgType startCls, MethodInfo mthInfo)`.
	///
	/// Search methods with same name and args count in class hierarchy starting from {@code startCls}
	/// Beware {@code startCls} can be different from {@code mthInfo.getDeclClass()}
	pub fn is_method_args_overloaded(&self, root: &mut RootNode, start_cls: &ArgType, mth_info: MethodInfoId) -> bool {
		self.process_method_args_overloaded(root, Some(start_cls), mth_info, None)
	}

	/// Java `public List<IMethodDetails> collectOverloadedMethods(ArgType startCls, MethodInfo mthInfo)`.
	/// `startCls` can be null (MethodInvokeVisitor passes a `@Nullable` call class).
	pub fn collect_overloaded_methods(
		&self,
		root: &mut RootNode,
		start_cls: Option<&ArgType>,
		mth_info: MethodInfoId,
	) -> JList<MethodDetails> {
		let mut list: JList<MethodDetails> = JList::new();
		self.process_method_args_overloaded(root, start_cls, mth_info, Some(&mut list));
		list
	}

	/// Java `@Nullable public ArgType getMethodGenericReturnType(BaseInvokeNode invokeNode)`.
	pub fn get_method_generic_return_type(&self, cx: &mut Ctx<'_>, invoke_node: InsnId) -> Option<ArgType> {
		let method_details: Option<MethodDetails> = self.get_method_details_base_invoke_node(cx, invoke_node);
		if let Some(method_details) = method_details {
			let return_type: ArgType = i_method_details::get_return_type(&*cx.root, &method_details);
			// JAVA: returnType != null unreachable — IMethodDetails.getReturnType returns a non-null ArgType here
			if return_type.contains_generic() {
				return Some(return_type);
			}
		}
		None
	}

	/// Java `private boolean processMethodArgsOverloaded(ArgType startCls, MethodInfo mthInfo,
	/// @Nullable List<IMethodDetails> collectedMths)`.
	fn process_method_args_overloaded(
		&self,
		root: &mut RootNode,
		start_cls: Option<&ArgType>,
		mth_info: MethodInfoId,
		mut collected_mths: Option<&mut JList<MethodDetails>>,
	) -> bool {
		let start_cls: &ArgType = match start_cls {
			Some(start_cls) if start_cls.is_object() => start_cls,
			_ => return false,
		};
		let is_mth_constructor: bool = MethodInfo::is_constructor(root, mth_info) || MethodInfo::is_class_init(root, mth_info);
		let class_node: Option<ClassId> = root.resolve_class_arg_type(start_cls);
		if let Some(class_node) = class_node {
			// the loop body only reads `root`: iterate the live list (24f C1)
			let root_ref: &RootNode = root;
			for &mth in ClassNode::get_methods(root_ref, class_node) {
				if MethodInfo::is_overloaded_by(root_ref, mth_info, MethodNode::get_method_info(root_ref, mth)) {
					match collected_mths.as_deref_mut() {
						None => return true,
						Some(collected) => collected.add(MethodDetails::Mth(mth)),
					}
				}
			}
			if !is_mth_constructor {
				let super_class: Option<ArgType> = ClassNode::get_super_class(root, class_node);
				if self.process_method_args_overloaded(root, super_class.as_ref(), mth_info, collected_mths.as_deref_mut()) {
					if collected_mths.is_none() {
						return true;
					}
				}
				let interfaces: Vec<ArgType> = ClassNode::get_interfaces(root, class_node).to_vec();
				for parent_interface in interfaces.iter() {
					if self.process_method_args_overloaded(root, Some(parent_interface), mth_info, collected_mths.as_deref_mut()) {
						if collected_mths.is_none() {
							return true;
						}
					}
				}
			}
		} else {
			let cls_details: Option<ClspClassId> = root.get_clsp().get_cls_details(start_cls);
			let cls_details = match cls_details {
				// class info not available
				None => return false,
				Some(cls_details) => cls_details,
			};
			ClspClass::load_methods(root, cls_details);
			// the loop body only reads `root`: iterate the map's values directly, in the same order
			// (24f C1); only methods with the same name can be overloads
			let root_ref: &RootNode = root;
			let named: &[ClspMethodId] = match MethodInfo::get_name_nullable(root_ref, mth_info) {
				Some(name) => ClspClass::methods_named(root_ref, cls_details, name),
				None => &[],
			};
			for &clsp_mth in named {
				if MethodInfo::is_overloaded_by(root_ref, mth_info, ClspMethod::get_method_info(root_ref, clsp_mth)) {
					match collected_mths.as_deref_mut() {
						None => return true,
						Some(collected) => collected.add(MethodDetails::Clsp(clsp_mth)),
					}
				}
			}
			if !is_mth_constructor {
				// Java iterates `clsDetails.getParents()` (an array); a null array would NPE.
				let parents: Vec<ArgType> = ClspClass::get_parents(root, cls_details)
					.expect("NPE: ClspClass.parents")
					.to_vec();
				for parent in parents.iter() {
					if self.process_method_args_overloaded(root, Some(parent), mth_info, collected_mths.as_deref_mut()) {
						if collected_mths.is_none() {
							return true;
						}
					}
				}
			}
		}
		false
	}

	/// Java `@Nullable public IMethodDetails getOverrideBaseMth(MethodNode mth)`.
	pub fn get_override_base_mth(&self, root: &RootNode, mth: MethodId) -> Option<MethodDetails> {
		let override_attr: Option<AttrRef<MethodOverrideAttr>> =
			root.arenas.methods[mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
		let override_attr = match override_attr {
			None => return None,
			Some(attr) => attr,
		};
		// Java: Utils.getOne(overrideAttr.getBaseMethods()) (Collection overload).
		let base_methods: Vec<MethodDetails> = override_attr.get().get_base_methods().iter().map(|k| k.details().clone()).collect();
		get_one_collection(Some(base_methods))
	}

	/// Java `public ClassInfo getMethodOriginDeclClass(MethodNode mth)`.
	pub fn get_method_origin_decl_class(&self, root: &RootNode, mth: MethodId) -> ClassInfoId {
		let base_mth: Option<MethodDetails> = self.get_override_base_mth(root, mth);
		if let Some(base_mth) = base_mth {
			return MethodInfo::get_decl_class(root, i_method_details::get_method_info(root, &base_mth));
		}
		let bridge_attr: Option<AttrRef<MethodBridgeAttr>> =
			root.arenas.methods[mth].get::<MethodBridgeAttr>(&a_type::BRIDGED_BY);
		if let Some(bridge_attr) = bridge_attr {
			let bridge_mth: MethodId = bridge_attr.get().get_bridge_mth();
			return self.get_method_origin_decl_class(root, bridge_mth);
		}
		MethodInfo::get_decl_class(root, MethodNode::get_method_info(root, mth))
	}
}
