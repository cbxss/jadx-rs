// Ported from jadx-core/src/main/java/jadx/api/impl/NoOpCodeCache.java

use crate::api::i_code_cache::ICodeCache;
use crate::api::i_code_info::{self, ICodeInfo};
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::{JResult, JStr};

/// Java `public class NoOpCodeCache implements ICodeCache`.
///
/// TYPES.tsv: scope `value`, equality `identity`, no fields, so the value is a unit struct.
/// Java never mutates through the singleton `INSTANCE`, so each use is a fresh value (see
/// `instance()`), following the `TempFilesGetter` precedent (PORTING.md rule 5).
#[derive(Clone, Copy, Debug)]
pub struct NoOpCodeCache;

/// Java `public static final NoOpCodeCache INSTANCE = new NoOpCodeCache();`
pub fn instance() -> NoOpCodeCache {
	NoOpCodeCache::new()
}

impl NoOpCodeCache {
	/// Java `public NoOpCodeCache()` (implicit default constructor).
	pub fn new() -> NoOpCodeCache {
		NoOpCodeCache
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from("NoOpCodeCache")
	}
}

crate::java_to_string_no_cx!(NoOpCodeCache);

impl ICodeCache for NoOpCodeCache {
	/// Java `public void add(String clsFullName, ICodeInfo codeInfo)`: "do nothing".
	fn add(&mut self, _cls_full_name: &JStr, _code_info: Shared<dyn ICodeInfo>) {
		// do nothing
	}

	/// Java `public void remove(String clsFullName)`: "do nothing".
	fn remove(&mut self, _cls_full_name: &JStr) {
		// do nothing
	}

	/// Java `@NotNull public ICodeInfo get(String clsFullName)`: returns `ICodeInfo.EMPTY`.
	fn get(&self, _cls_full_name: &JStr) -> Shared<dyn ICodeInfo> {
		i_code_info::empty()
	}

	/// Java `public @Nullable String getCode(String clsFullName)`.
	fn get_code(&self, _cls_full_name: &JStr) -> Option<JStr> {
		None
	}

	/// Java `public boolean contains(String clsFullName)`.
	fn contains(&self, _cls_full_name: &JStr) -> bool {
		false
	}
}

impl Closeable for NoOpCodeCache {
	/// Java `public void close()`: "do nothing".
	fn close(&mut self) -> JResult<()> {
		// do nothing
		Ok(())
	}
}
