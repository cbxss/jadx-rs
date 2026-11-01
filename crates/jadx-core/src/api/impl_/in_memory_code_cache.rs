// Ported from jadx-core/src/main/java/jadx/api/impl/InMemoryCodeCache.java

// NOTE (guide gap): `crate::java` has no `io` module yet (`java.io.Closeable`). This file uses
// `crate::java::io::Closeable` with the same shape `ICodeCache` and `DelegateCodeCache` use
// (`fn close(&mut self) -> JResult<()>`). Phase 4 reports the missing module.
use crate::api::i_code_cache::ICodeCache;
use crate::api::i_code_info::ICodeInfo;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::util::ConcurrentHashMap;
use crate::java::{JResult, JStr, JStrBuilder};

/// Java `public class InMemoryCodeCache implements ICodeCache`.
///
/// TYPES.tsv: scope `value`, equality `identity`. The only field is `storage`, which is owned
/// (OWNERSHIP.tsv `ConcurrentHashMap<JStr, ICodeInfo>`). `ICodeInfo` is an identity interface, so
/// the map values are `Shared<dyn ICodeInfo>` (PORTING.md rule 9). `ConcurrentHashMap` is the
/// `java::util` alias for `HashMap`, so lookups behave like Java's.
pub struct InMemoryCodeCache {
	/// Java `private final Map<String, ICodeInfo> storage = new ConcurrentHashMap<>();`
	storage: ConcurrentHashMap<JStr, Shared<dyn ICodeInfo>>,
}

impl InMemoryCodeCache {
	/// Java implicit default constructor, with the field initializer for `storage`.
	pub fn new() -> InMemoryCodeCache {
		InMemoryCodeCache {
			storage: ConcurrentHashMap::new(),
		}
	}

	/// Java `public String toString()`: `"InMemoryCodeCache: size=" + storage.size()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("InMemoryCodeCache: size=");
		sb.append_str(&self.storage.len().to_string());
		sb.build()
	}
}

crate::java_to_string_no_cx!(InMemoryCodeCache);

impl ICodeCache for InMemoryCodeCache {
	/// Java `@Override public void add(String clsFullName, ICodeInfo codeInfo)`.
	fn add(&mut self, cls_full_name: &JStr, code_info: Shared<dyn ICodeInfo>) {
		self.storage.insert(cls_full_name.clone(), code_info);
	}

	/// Java `@Override public void remove(String clsFullName)`.
	fn remove(&mut self, cls_full_name: &JStr) {
		self.storage.remove(cls_full_name);
	}

	/// Java `@NotNull @Override public ICodeInfo get(String clsFullName)`.
	fn get(&self, cls_full_name: &JStr) -> Shared<dyn ICodeInfo> {
		let code_info = self.storage.get(cls_full_name);
		match code_info {
			// JAVA: return ICodeInfo.EMPTY; (interface static `new SimpleCodeInfo("")`)
			None => crate::api::i_code_info::empty(),
			Some(code_info) => code_info.clone(),
		}
	}

	/// Java `@Override public @Nullable String getCode(String clsFullName)`.
	fn get_code(&self, cls_full_name: &JStr) -> Option<JStr> {
		match self.storage.get(cls_full_name) {
			None => None,
			Some(code_info) => Some(code_info.get().get_code_str()),
		}
	}

	/// Java `@Override public boolean contains(String clsFullName)`.
	fn contains(&self, cls_full_name: &JStr) -> bool {
		self.storage.contains_key(cls_full_name)
	}
}

impl Closeable for InMemoryCodeCache {
	/// Java `@Override public void close() throws IOException`: `storage.clear()`.
	fn close(&mut self) -> JResult<()> {
		self.storage.clear();
		Ok(())
	}
}
