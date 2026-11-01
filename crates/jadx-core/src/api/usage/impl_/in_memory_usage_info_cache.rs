// Ported from jadx-core/src/main/java/jadx/api/usage/impl/InMemoryUsageInfoCache.java

// NOTE (guide gap): `RootNode.hashCode()` is `Object`'s identity hash (RootNode does not override
// it). PORTING.md has no deterministic stand-in for a root-scope object with no index, and any
// stand-in would change which root a cache entry matches. `root_identity_hash` is a `todo!` until
// a root identity convention exists.
use crate::api::usage::i_usage_info_cache::IUsageInfoCache;
use crate::api::usage::i_usage_info_data::IUsageInfoData;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::JResult;

/// Java `public class InMemoryUsageInfoCache implements IUsageInfoCache`.
///
/// TYPES.tsv: scope `value`, equality `identity`. `IUsageInfoData` is an identity interface, so
/// the held value is `Shared<dyn IUsageInfoData>` (PORTING.md rule 9); OWNERSHIP.tsv marks it
/// nullable (`assigned null`), so it is `Option`.
pub struct InMemoryUsageInfoCache {
	/// Java `private IUsageInfoData data;` (no initializer, so null).
	data: Option<Shared<dyn IUsageInfoData>>,

	/// Java `private int rootNodeHash;`: the identity hash of the root node the data belongs to.
	/// It keeps the hash to reset the cache on a root change.
	root_node_hash: i32,
}

/// Java `RootNode.hashCode()` (identity hash, not overridden). See the guide-gap note above.
fn root_identity_hash(root: &RootNode) -> i32 {
	let _ = root;
	todo!("InMemoryUsageInfoCache.java:20: RootNode.hashCode() is Object identity hash; no deterministic stand-in for a root-scope object yet")
}

impl InMemoryUsageInfoCache {
	/// Java implicit default constructor: `data = null`, `rootNodeHash = 0`.
	pub fn new() -> InMemoryUsageInfoCache {
		InMemoryUsageInfoCache {
			data: None,
			root_node_hash: 0,
		}
	}
}

impl IUsageInfoCache for InMemoryUsageInfoCache {
	/// Java `@Override public @Nullable IUsageInfoData get(RootNode root)`:
	/// `return rootNodeHash == root.hashCode() ? data : null;`
	fn get(&self, root: &RootNode) -> Option<Shared<dyn IUsageInfoData>> {
		if self.root_node_hash == root_identity_hash(root) {
			self.data.clone()
		} else {
			None
		}
	}

	/// Java `@Override public void set(RootNode root, IUsageInfoData data)`.
	fn set(&mut self, root: &RootNode, data: Shared<dyn IUsageInfoData>) {
		self.root_node_hash = root_identity_hash(root);
		self.data = Some(data);
	}
}

impl Closeable for InMemoryUsageInfoCache {
	/// Java `@Override public void close()`: `rootNodeHash = 0; data = null;`
	fn close(&mut self) -> JResult<()> {
		self.root_node_hash = 0;
		self.data = None;
		Ok(())
	}
}
