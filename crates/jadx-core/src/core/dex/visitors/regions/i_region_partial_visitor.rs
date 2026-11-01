// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/IRegionPartialVisitor.java

use crate::core::dex::nodes::i_container::Container;
use crate::ir::context::Ctx;
use crate::ir::MethodId;

/// Java `public interface IRegionPartialVisitor<R>`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). `R` is the
/// result type of the visit; a `Some(R)` return stops the traversal (`@Nullable R`, so `Option<R>`).
///
/// `IContainer` is a body-scope interface whose Rust type is `Container` (TYPES.tsv, ref-enum). The
/// method reads the containers of the method body, so it takes `cx` first. Implementors keep state,
/// so the method takes `&mut self`.
pub trait IRegionPartialVisitor<R> {
	/// Java `@Nullable R visit(MethodNode mth, IContainer container)`.
	///
	/// Visit all containers in region until stopped. Returns non-null value to stop visiting.
	fn visit(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: Container) -> Option<R>;
}
