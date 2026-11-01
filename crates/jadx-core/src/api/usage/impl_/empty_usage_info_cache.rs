// Ported from jadx-core/src/main/java/jadx/api/usage/impl/EmptyUsageInfoCache.java

// NOTE (guide gap): `IUsageInfoCache` (`api/usage/i_usage_info_cache.rs`) is ported in parallel;
// this file assumes the trait shape derived from its Java source: `get(&self, root: &RootNode)`,
// `set(&mut self, root: &RootNode, data: Shared<dyn IUsageInfoData>)`, `: Closeable` supertrait.
use crate::api::usage::i_usage_info_cache::IUsageInfoCache;
use crate::api::usage::i_usage_info_data::IUsageInfoData;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::JResult;

/// Java `public class EmptyUsageInfoCache implements IUsageInfoCache`.
///
/// TYPES.tsv: scope `value`, equality `identity`, no fields, so the value is a unit struct.
/// Java has no explicit constructor (implicit default), so `new` is the only constructor.
/// Java does not override `toString()`, so no `to_jstring` is ported.
#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyUsageInfoCache;

impl EmptyUsageInfoCache {
	/// Java `public EmptyUsageInfoCache()` (implicit default constructor).
	pub fn new() -> EmptyUsageInfoCache {
		EmptyUsageInfoCache
	}
}

impl IUsageInfoCache for EmptyUsageInfoCache {
	/// Java `public @Nullable IUsageInfoData get(RootNode root)`: always `null`.
	fn get(&self, _root: &RootNode) -> Option<Shared<dyn IUsageInfoData>> {
		None
	}

	/// Java `public void set(RootNode root, IUsageInfoData data)`: "do nothing".
	fn set(&mut self, _root: &RootNode, _data: Shared<dyn IUsageInfoData>) {
		// do nothing
	}
}

impl Closeable for EmptyUsageInfoCache {
	/// Java `public void close() throws IOException`: "do nothing".
	fn close(&mut self) -> JResult<()> {
		// do nothing
		Ok(())
	}
}
