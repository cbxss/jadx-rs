// Ported from jadx-core/src/main/java/jadx/api/impl/passes/DecompilePassWrapper.java

use crate::api::impl_::passes::i_pass_wrapper_visitor::IPassWrapperVisitor;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::types::jadx_decompile_pass::JadxDecompilePass;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor::to_jstring;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, Shared};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::{JStr, JStrBuilder};

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(DecompilePassWrapper.class);`
// slf4j logging is `tracing` in Rust (PORTING.md: `log.error(...)` → `tracing::error!`).

/// Java `public class DecompilePassWrapper extends AbstractVisitor implements IPassWrapperVisitor`.
///
/// The `final JadxDecompilePass decompilePass` field is `Shared<dyn JadxDecompilePass>`: the
/// pass is an identity interface with open implementors (TYPES.tsv: empty Rust column), and the
/// same object is shared with `JadxDecompiler`'s custom pass list (PORTING.md: `Shared<dyn I>`).
///
/// `AbstractVisitor` is the superclass: it has no fields, and its inherited members are spelled
/// out in the `IDexTreeVisitor` impl below (`toString()` is `getName()`, through
/// `abstract_visitor::to_jstring`).
pub struct DecompilePassWrapper {
	decompile_pass: Shared<dyn JadxDecompilePass>,
}

crate::java_object!(DecompilePassWrapper, "jadx.api.impl.passes.DecompilePassWrapper");

impl DecompilePassWrapper {
	/// Java `public DecompilePassWrapper(JadxDecompilePass decompilePass)`.
	pub fn new(decompile_pass: Shared<dyn JadxDecompilePass>) -> DecompilePassWrapper {
		DecompilePassWrapper { decompile_pass }
	}
}

impl IPassWrapperVisitor for DecompilePassWrapper {
	/// Java `public JadxPass getPass() { return decompilePass; }`.
	///
	/// The trait returns `&dyn JadxPass`, but `decompile_pass` is a `Shared` handle whose object
	/// sits behind a `Mutex` guard, so a plain reference to it cannot outlive the guard.
	fn get_pass(&self) -> &dyn JadxPass {
		todo!(
			"DecompilePassWrapper.java:25: getPass() must return the Shared handle (decompilePass is \
			 Shared<dyn JadxDecompilePass>); IPassWrapperVisitor::get_pass(&self) -> &dyn JadxPass cannot \
			 borrow through the Mutex guard"
		)
	}
}

impl IDexTreeVisitor for DecompilePassWrapper {
	/// Java `public String getName() { return decompilePass.getInfo().getName(); }`.
	fn get_name(&self) -> JStr {
		let info = self.decompile_pass.get().get_info();
		let name = info.get().get_name();
		name
	}

	/// Java `public void init(RootNode root) throws JadxException`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		match java_try(|| {
			self.decompile_pass.get().init(root);
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				let name = to_jstring(&*self);
				tracing::error!("Error in decompile pass init: {}: {}", name, e);
			}
			// Java: not caught by the multi-catch (an Error other than StackOverflowError): propagates.
			Err(e) => throw(e),
		}
		Ok(())
	}

	/// Java `public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		match java_try(|| Ok(self.decompile_pass.get().visit_class_node(cx, cls))) {
			Ok(r) => Ok(r),
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				// JAVA: cls.addError("Error in decompile pass: " + this, e);
				let mut msg = JStrBuilder::new();
				msg.append_str("Error in decompile pass: ");
				msg.append(&to_jstring(&*self));
				ClassNode::add_error(cx.root, cls, msg.build(), e);
				Ok(false)
			}
			// Java: not caught by the multi-catch (an Error other than StackOverflowError): propagates.
			Err(e) => throw(e),
		}
	}

	/// Java `public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		match java_try(|| {
			self.decompile_pass.get().visit_method_node(cx, mth);
			Ok(())
		}) {
			Ok(()) => Ok(()),
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				// JAVA: mth.addError("Error in decompile pass: " + this, e);
				let mut msg = JStrBuilder::new();
				msg.append_str("Error in decompile pass: ");
				msg.append(&to_jstring(&*self));
				MethodNode::add_error(cx.root, mth, msg.build(), e);
				Ok(())
			}
			// Java: not caught by the multi-catch (an Error other than StackOverflowError): propagates.
			Err(e) => throw(e),
		}
	}
}
