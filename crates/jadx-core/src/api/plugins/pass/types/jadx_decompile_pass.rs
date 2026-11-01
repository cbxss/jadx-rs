// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/types/JadxDecompilePass.java

use std::sync::LazyLock;

use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::JStr;

/// Java `JadxPassType TYPE = new JadxPassType("DecompilePass")` (interface constant).
///
/// A `LazyLock` static, not an associated const: `JadxPassType::new` takes a `JStr`, and
/// `JStr::from(&str)` is not `const` (same as `JadxPreparePass::TYPE`).
pub static TYPE: LazyLock<JadxPassType> =
	LazyLock::new(|| JadxPassType::new(JStr::from("DecompilePass")));

/// Java `public interface JadxDecompilePass extends JadxPass`.
///
/// Interface with open implementors (plugin decompile passes, `DecompilePassWrapper`'s borrowed
/// pass), so it is a `trait` (PORTING.md: interface with open impls). It has a supertrait, so it
/// inherits `get_info` and `get_pass_type` from `JadxPass`.
///
/// Java's `getPassType()` default (returns `TYPE`) cannot be written here: a Rust trait default
/// cannot override its supertrait's method. Every implementor must return `TYPE` explicitly from
/// `JadxPass::get_pass_type`, as `JadxPass` documents. A missed one would misroute the pass.
///
/// `init` takes `root: &mut RootNode`: it runs once before any unit is processed, and the
/// root-scope calling convention applies (same as `JadxPreparePass::init`).
///
/// `visit_class_node` / `visit_method_node` take `cx: &mut Ctx` because a decompile pass visits
/// classes and methods inside a unit, and a method visit reads or changes that method's body
/// (PORTING.md: any method that touches a body or unit takes `cx`). Both take `&self`
/// (PORTING.md 18a): Java re-enters the same pass object while one of its visits is still on the
/// stack (`forceProcess`, `processMethodUntilVisitor`), so a visit never needs exclusive access.
/// Plugin state written during a visit or from a listener lives in interior cells scoped like the
/// Java field (`AtomicBool`/`AtomicI32`/... with `Relaxed`, or `Shared<T>`; no `Cell`/`RefCell`),
/// and no guard on it is held across a call that can process a class or method (PORTING.md 18c).
/// Java declares no checked exceptions on these methods, so none are returned as `JResult`.
pub trait JadxDecompilePass: JadxPass {
	/// Java `void init(RootNode root)`: abstract, no checked exceptions.
	fn init(&mut self, root: &mut RootNode);

	/// Java `boolean visit(ClassNode cls)`: visit class.
	///
	/// Returns `false` to disable child methods and inner classes traversal (Java javadoc).
	/// OVERLOADS.tsv: `visit_class_node`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> bool;

	/// Java `void visit(MethodNode mth)`: visit method.
	/// OVERLOADS.tsv: `visit_method_node`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId);
}
