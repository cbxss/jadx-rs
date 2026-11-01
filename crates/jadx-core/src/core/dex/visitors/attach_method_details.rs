// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/AttachMethodDetails.java

use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::nodes::i_method_details::MethodDetails;
use crate::core::dex::nodes::insn_node::InsnNodeKind;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::method_utils::MethodUtils;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, ClassId, InsnId, MethodId};
use crate::java::{JResult, JStr};

/// Java annotation on the class:
/// `@JadxVisitor(name = "Attach Method Details", desc = "Attach method details for invoke
/// instructions", runBefore = {BlockSplitter.class, MethodInvokeVisitor.class})`.
/// `runBefore` has no Rust representation yet (see `JadxVisitor::run_before`), so it is omitted.
pub fn jadx_visitor() -> JadxVisitor {
	JadxVisitor::new(
		JStr::from("Attach Method Details"),
		JStr::from("Attach method details for invoke instructions"),
	)
}

/// Java `public class AttachMethodDetails extends AbstractVisitor`.
///
/// Field `private MethodUtils methodUtils;` (OWNERSHIP.tsv: `Option<MethodUtils>`, default null):
/// set by `init`, read by `visit`. `None` until `init` runs.
pub struct AttachMethodDetails {
	method_utils: Option<MethodUtils>,
}

impl AttachMethodDetails {
	/// Java implicit public no-argument constructor: `methodUtils` stays null until `init`.
	pub fn new() -> AttachMethodDetails {
		AttachMethodDetails { method_utils: None }
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `private void attachMethodDetails(BaseInvokeNode insn)`.
	/// `insn` is the body-scope invoke insn (`InsnId`); `cx` carries the current method, as the
	/// caller set it with `for_mth`.
	fn attach_method_details(&self, cx: &mut Ctx<'_>, insn: InsnId) {
		// Java: methodUtils.getMethodDetails(insn.getCallMth())
		let call_mth = BaseInvokeNode::get_call_mth(&*cx, insn);
		let method_details: Option<MethodDetails> = self
			.method_utils
			.as_ref()
			.expect("NPE: AttachMethodDetails.methodUtils is null (init not called)")
			.get_method_details_method_info(&mut *cx.root, call_mth);
		// Java: if (methodDetails != null) insn.addAttr(methodDetails);
		if let Some(method_details) = method_details {
			// IMethodDetails extends IJadxAttribute, so addAttr takes it as an AttrRef<dyn Attr>.
			// The attribute implementors SimpleMethodDetails / MutableMethodDetails are attribute
			// handles; the root arena implementors MethodNode / ClspMethod are not.
			let attr: AttrRef<dyn Attr> = match method_details {
				MethodDetails::Simple(attr) => attr.upcast(|a| a as _),
				MethodDetails::Mutable(attr) => attr.upcast(|a| a as _),
				MethodDetails::Mth(_) | MethodDetails::Clsp(_) => todo!(
					"AttachMethodDetails.java:44: insn.addAttr(IMethodDetails) for a MethodNode / ClspMethod \
					 (root arena node, not AttrRef<dyn Attr>); AttributeStorage holds only AttrRef handles, \
					 so MethodDetails::Mth/Clsp cannot be stored as an IJadxAttribute (same gap as InlineMethods.java:57)"
				),
			};
			cx.body_mut().insns[insn].add_attr_i_jadx_attribute(attr);
		}
	}
}

crate::java_object!(AttachMethodDetails, "jadx.core.dex.visitors.AttachMethodDetails");

impl Default for AttachMethodDetails {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for AttachMethodDetails {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("AttachMethodDetails")
	}

	/// Java `@Override public void init(RootNode root)`: `methodUtils = root.getMethodUtils();`.
	/// `MethodUtils` only carries the `RootNode` back-reference, which every method takes as a
	/// parameter, so the stored value is an owned copy of the root's instance.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		self.method_utils = Some(root.get_method_utils().clone());
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		let mut mcx = cx.for_mth(mth);
		// JAVA: for (InsnNode insn : mth.getInstructions()) — the attributes added below do not
		// change the instruction array, so iterating a snapshot of it is equivalent.
		let insns: Vec<Option<InsnId>> = MethodNode::get_instructions(&mcx, mth)
			.expect("NPE: mth.getInstructions()")
			.to_vec();
		for insn in insns {
			// Java: insn instanceof BaseInvokeNode (a null element is not an instance)
			let Some(insn) = insn else {
				continue;
			};
			let is_base_invoke = matches!(
				mcx.body().insns[insn].kind,
				InsnNodeKind::InvokeNode(_)
					| InsnNodeKind::ConstructorInsn(_)
					| InsnNodeKind::InvokeCustomNode(_)
					| InsnNodeKind::InvokeCustomRawNode(_)
					| InsnNodeKind::InvokePolymorphicNode(_)
			);
			if is_base_invoke {
				self.attach_method_details(&mut mcx, insn);
			}
		}
		Ok(())
	}
}
