// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/types/JadxPreparePass.java

use std::sync::LazyLock;

use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::java::JStr;

/// Java `JadxPassType TYPE = new JadxPassType("PreparePass")` (interface constant).
///
/// A `LazyLock` static, not an associated const: `JadxPassType::new` takes a `JStr`, and
/// `JStr::from(&str)` is not `const`. Java initializes it when the interface is first used; the
/// lazy init has the same observable value.
pub static TYPE: LazyLock<JadxPassType> =
	LazyLock::new(|| JadxPassType::new(JStr::from("PreparePass")));

/// Java `public interface JadxPreparePass extends JadxPass`.
///
/// Interface with open implementors (the plugin prepare passes, `PreparePassWrapper`'s borrowed
/// pass), so it is a `trait` (PORTING.md: interface with open impls). It has a supertrait, so it
/// inherits `get_info` and `get_pass_type` from `JadxPass`.
///
/// Java's `getPassType()` default (returns `TYPE`) cannot be written here: a Rust trait default
/// cannot override its supertrait's method. Every implementor must return `TYPE` explicitly from
/// `JadxPass::get_pass_type`, as `JadxPass` documents. A missed one would misroute the pass.
///
/// `init` takes `&mut self` because a Java implementation may mutate its own state while it
/// prepares the root. It takes `root: &mut RootNode` because `RootNode` is the root-scope object
/// the pass changes (root-scope calling convention, PORTING.md).
pub trait JadxPreparePass: JadxPass {
	/// Java `void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode);
}
