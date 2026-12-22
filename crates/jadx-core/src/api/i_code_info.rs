// Ported from jadx-core/src/main/java/jadx/api/ICodeInfo.java

use std::cell::RefCell;

use crate::api::impl_::simple_code_info::SimpleCodeInfo;
use crate::api::metadata::i_code_metadata::ICodeMetadata;
use crate::ir::Shared;
use crate::java::{JStr, JStrUnits};

/// Java `public interface ICodeInfo`.
///
/// Interface with open implementors (`SimpleCodeInfo`, `AnnotatedCodeInfo`), so it is a `trait`
/// (PORTING.md: interface with open impls -> `trait`). TYPES.tsv: scope `value`, equality
/// `identity`, empty Rust column, so every holder is `Shared<dyn ICodeInfo>` (PORTING.md rule 9).
///
/// All three methods read only, so they take `&self`. No body or unit scope is involved.
pub trait ICodeInfo {
	/// Java `String getCodeStr()`.
	/// Returns an owned copy of the stored code (the implementors keep it as a `JStr` field).
	fn get_code_str(&self) -> JStr;

	/// Not Java: calls `f` with the code in pieces that do not split a surrogate pair, so that a
	/// very large code need not be one string.
	fn with_code_pieces(&self, f: &mut dyn FnMut(&[JStrUnits<'_>])) {
		f(&[self.get_code_str().units()]);
	}

	/// Java `ICodeMetadata getCodeMetadata()`.
	fn get_code_metadata(&self) -> Shared<dyn ICodeMetadata>;

	/// Java `boolean hasMetadata()`.
	fn has_metadata(&self) -> bool;
}

thread_local! {
	/// Java `ICodeInfo EMPTY = new SimpleCodeInfo("");`
	///
	/// Java compares this object with `==` in several places (`ClassNode`, `SaveCode`, the GUI
	/// caches), so every caller must get the same object. A Rust trait cannot hold a static field,
	/// and `Shared` is not `Sync`, so the single instance lives in a `thread_local!`. jadx runs
	/// single-threaded (PORTING.md decision 1), so all callers see the same object, as in Java.
	static EMPTY: Shared<dyn ICodeInfo> = Shared::new(SimpleCodeInfo::new(JStr::from(""))).upcast(|a| a as _);
}

/// The Java constant `ICodeInfo.EMPTY`: the one shared empty code info (identity preserved).
pub fn empty() -> Shared<dyn ICodeInfo> {
	EMPTY.with(|e| e.clone())
}
