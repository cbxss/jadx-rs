// Ported from jadx-core/src/main/java/jadx/api/usage/IUsageInfoCache.java

// NOTE (guide gap): `crate::java` has no `io` module yet (`java.io.Closeable`). This file uses
// `crate::java::io::Closeable` with the same shape the sibling `ICodeCache` uses (`fn close(&mut
// self) -> JResult<()>`). Phase 4 reports the missing module.
use crate::core::dex::nodes::root_node::RootNode;
use crate::api::usage::i_usage_info_data::IUsageInfoData;
use crate::ir::Shared;
use crate::java::io::Closeable;

/// Java `public interface IUsageInfoCache extends Closeable`.
///
/// Interface with open implementors (`EmptyUsageInfoCache`, `InMemoryUsageInfoCache`), so it is a
/// `trait` (PORTING.md: interface with open impls -> `trait`). TYPES.tsv: scope `value`, equality
/// `identity` and an empty Rust column, so every holder is `Shared<dyn IUsageInfoData>` for the
/// data handed in and out (PORTING.md rule 9).
///
/// `Closeable` is a supertrait, mirroring Java's `extends Closeable`. The inherited
/// `close() throws IOException` is declared by `Closeable`, not here, so it is not repeated.
///
/// `root` is a root-scope object that only the cache reads (`hashCode()` identity), so it is
/// passed as `&RootNode`. `set` stores the data, so it takes `&mut self` and an owned handle.
pub trait IUsageInfoCache: Closeable {
	/// Java `@Nullable IUsageInfoData get(RootNode root)`.
	fn get(&self, root: &RootNode) -> Option<Shared<dyn IUsageInfoData>>;

	/// Java `void set(RootNode root, IUsageInfoData data)`.
	fn set(&mut self, root: &RootNode, data: Shared<dyn IUsageInfoData>);
}
