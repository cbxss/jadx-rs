// Ported from jadx-core/src/main/java/jadx/api/impl/passes/PreparePassWrapper.java

use crate::api::impl_::passes::i_pass_wrapper_visitor::IPassWrapperVisitor;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::types::jadx_prepare_pass::JadxPreparePass;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor::to_jstring;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, Shared};
use crate::java::exceptions::{java_try, JResult, EXCEPTION};
use crate::java::object::JavaObject;
use crate::java::JStr;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(PreparePassWrapper.class);`
// slf4j logging is `tracing` in Rust (PORTING.md: `log.error(...)` → `tracing::error!`).

/// Java `public class PreparePassWrapper extends AbstractVisitor implements IPassWrapperVisitor`.
///
/// The `final JadxPreparePass preparePass` field is `Shared<dyn JadxPreparePass>`: the pass is an
/// identity interface with open implementors (TYPES.tsv: empty Rust column), and the same object
/// is shared with `JadxDecompiler`'s custom pass list (PORTING.md: `Shared<dyn I>`).
///
/// `AbstractVisitor` is the superclass: it has no fields, and its inherited members are spelled
/// out in the `IDexTreeVisitor` impl below (`toString()` is `getName()`, through
/// `abstract_visitor::to_jstring`).
pub struct PreparePassWrapper {
	prepare_pass: Shared<dyn JadxPreparePass>,
}

impl PreparePassWrapper {
	/// Java `public PreparePassWrapper(JadxPreparePass preparePass)`.
	pub fn new(prepare_pass: Shared<dyn JadxPreparePass>) -> PreparePassWrapper {
		PreparePassWrapper { prepare_pass }
	}
}

/// `getClass()`: the Java binary name of `PreparePassWrapper`.
impl JavaObject for PreparePassWrapper {
	fn java_class_name(&self) -> &'static str {
		"jadx.api.impl.passes.PreparePassWrapper"
	}
}

impl IPassWrapperVisitor for PreparePassWrapper {
	/// Java `public JadxPass getPass() { return preparePass; }`.
	///
	/// The trait returns `&dyn JadxPass`, but `prepare_pass` is a `Shared` handle whose object
	/// sits behind a `Mutex` guard, so a plain reference to it cannot outlive the guard.
	fn get_pass(&self) -> &dyn JadxPass {
		todo!(
			"PreparePassWrapper.java:22: getPass() must return the Shared handle (preparePass is \
			 Shared<dyn JadxPreparePass>); IPassWrapperVisitor::get_pass(&self) -> &dyn JadxPass cannot \
			 borrow through the Mutex guard"
		)
	}
}

impl IDexTreeVisitor for PreparePassWrapper {
	/// Java `public String getName() { return preparePass.getInfo().getName(); }`.
	fn get_name(&self) -> JStr {
		let info = self.prepare_pass.get().get_info();
		let name = info.get().get_name();
		name
	}

	/// Java `public void init(RootNode root) throws JadxException`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		match java_try(|| {
			self.prepare_pass.get().init(root);
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let name = to_jstring(&*self);
				tracing::error!("Error in prepare pass init: {}: {}", name, e);
			}
			// Java: `catch (Exception e)` does not catch Errors: they propagate.
			Err(e) => return e.rethrow(),
		}
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}
