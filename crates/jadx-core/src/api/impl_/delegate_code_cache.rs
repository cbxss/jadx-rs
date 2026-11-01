// Ported from jadx-core/src/main/java/jadx/api/impl/DelegateCodeCache.java

// NOTE (guide gap): `crate::java` has no `io` module yet (`java.io.Closeable`). This file uses
// `crate::java::io::Closeable` with the same shape `ICodeCache` and `ICodeLoader` use
// (`fn close(&mut self) -> JResult<()>`). Phase 4 reports the missing module.
use crate::api::i_code_cache::ICodeCache;
use crate::api::i_code_info::ICodeInfo;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::{JResult, JStr};

/// Java `public abstract class DelegateCodeCache implements ICodeCache`.
///
/// Abstract in Java, so there is no instantiable kind: the only in-scope use is as the base of
/// subclasses, and the struct has no `kind` enum. The subclasses (`CodeStringCache`,
/// `FixedCodeCache`) live in jadx-gui, which is out of scope for v1. They override `get` /
/// `getCode` and need a dispatch design when they are ported (PORTING.md rule 5).
///
/// `backCache` is a `final` field of type `ICodeCache`. `ICodeCache` is an identity-equality
/// interface with an empty Rust column in TYPES.tsv, so the field is `Shared<dyn ICodeCache>`
/// (PORTING.md rule 9). The field is `pub` to mirror Java's `protected` across crates.
///
/// The Java class forwards every call to `backCache`. Each forwarding method locks the shared
/// cache for that call only, and does not hold the guard past the call.
pub struct DelegateCodeCache {
	/// Java `protected final ICodeCache backCache`.
	pub back_cache: Shared<dyn ICodeCache>,
}

impl DelegateCodeCache {
	/// Java `public DelegateCodeCache(ICodeCache backCache)`.
	pub fn new(back_cache: Shared<dyn ICodeCache>) -> DelegateCodeCache {
		DelegateCodeCache { back_cache }
	}
}

impl ICodeCache for DelegateCodeCache {
	/// Java `@Override public void add(String clsFullName, ICodeInfo codeInfo)`.
	fn add(&mut self, cls_full_name: &JStr, code_info: Shared<dyn ICodeInfo>) {
		self.back_cache.get().add(cls_full_name, code_info);
	}

	/// Java `@Override public void remove(String clsFullName)`.
	fn remove(&mut self, cls_full_name: &JStr) {
		self.back_cache.get().remove(cls_full_name);
	}

	/// Java `@Override public @NotNull ICodeInfo get(String clsFullName)`.
	fn get(&self, cls_full_name: &JStr) -> Shared<dyn ICodeInfo> {
		self.back_cache.get().get(cls_full_name)
	}

	/// Java `@Override @Nullable public String getCode(String clsFullName)`.
	fn get_code(&self, cls_full_name: &JStr) -> Option<JStr> {
		self.back_cache.get().get_code(cls_full_name)
	}

	/// Java `@Override public boolean contains(String clsFullName)`.
	fn contains(&self, cls_full_name: &JStr) -> bool {
		self.back_cache.get().contains(cls_full_name)
	}
}

impl Closeable for DelegateCodeCache {
	/// Java `@Override public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		self.back_cache.get().close()
	}
}
