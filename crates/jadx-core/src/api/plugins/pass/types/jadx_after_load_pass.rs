// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/types/JadxAfterLoadPass.java

use std::sync::LazyLock;

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::java::JStr;

/// Java `public interface JadxAfterLoadPass extends JadxPass`: `JadxPassType TYPE = new JadxPassType("AfterLoadPass")`.
/// Java interface constant -> module-level static (a trait cannot hold a `LazyLock` associated
/// const). Implementors: `SimpleAfterLoadPass`, plugin passes.
pub static TYPE: LazyLock<JadxPassType> =
	LazyLock::new(|| JadxPassType::new(JStr::from("AfterLoadPass")));

/// Java `public interface JadxAfterLoadPass extends JadxPass`.
///
/// Open interface (plugin and `SimpleAfterLoadPass` implementors), so it is a `trait` with the
/// supertrait `JadxPass`. Java's `default JadxPassType getPassType() { return TYPE; }` is not
/// ported as a default: Rust has no default for a supertrait method inside a sub-trait, so every
/// implementor returns `TYPE` explicitly from `get_pass_type` (see `JadxPass::get_pass_type`).
pub trait JadxAfterLoadPass: JadxPass {
	/// Java `void init(JadxDecompiler decompiler)`: abstract, no checked exceptions.
	/// Called by `JadxDecompiler` with `this` (`jadx_decompiler.rs`, the `afterLoad` pass loop).
	fn init(&self, decompiler: &JadxDecompiler);
}
