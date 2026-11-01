// Ported from jadx-core/src/main/java/jadx/api/ICodeCache.java

// NOTE (guide gap): `crate::java` has no `io` module yet (`java.io.Closeable`). This file uses
// `crate::java::io::Closeable` with the same shape `ICodeLoader` uses (`fn close(&mut self) ->
// JResult<()>`). Phase 4 reports the missing module.
use crate::api::i_code_info::ICodeInfo;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::JStr;

/// Java `public interface ICodeCache extends Closeable`.
///
/// Interface with open implementors (`NoOpCodeCache`, `DelegateCodeCache`, `InMemoryCodeCache`),
/// so it is a `trait` (PORTING.md: interface with open impls -> `trait`). TYPES.tsv: scope `value`,
/// equality `identity` and an empty Rust column, so every holder is `Shared<dyn ICodeCache>`
/// (PORTING.md rule 9).
///
/// `Closeable` is a supertrait, mirroring Java's `extends Closeable`. The inherited
/// `close() throws IOException` is declared by `Closeable`, not here, so it is not repeated.
///
/// Mutation: `add` and `remove` change the cache, so they take `&mut self`. Callers reach the
/// object through `Shared::get()`. `get`, `get_code` and `contains` only read.
pub trait ICodeCache: Closeable {
	/// Java `void add(String clsFullName, ICodeInfo codeInfo)`.
	/// `code_info` is stored by the implementor, so it is taken by value (owned handle).
	fn add(&mut self, cls_full_name: &JStr, code_info: Shared<dyn ICodeInfo>);

	/// Java `void remove(String clsFullName)`.
	fn remove(&mut self, cls_full_name: &JStr);

	/// Java `@NotNull ICodeInfo get(String clsFullName)`.
	fn get(&self, cls_full_name: &JStr) -> Shared<dyn ICodeInfo>;

	/// Java `@Nullable String getCode(String clsFullName)`.
	fn get_code(&self, cls_full_name: &JStr) -> Option<JStr>;

	/// Java `boolean contains(String clsFullName)`.
	fn contains(&self, cls_full_name: &JStr) -> bool;
}
