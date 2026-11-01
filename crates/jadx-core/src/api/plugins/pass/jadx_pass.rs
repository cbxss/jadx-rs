// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/JadxPass.java

use crate::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use crate::api::plugins::pass::types::jadx_after_load_pass::JadxAfterLoadPass;
use crate::api::plugins::pass::types::jadx_decompile_pass::JadxDecompilePass;
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::api::plugins::pass::types::jadx_prepare_pass::JadxPreparePass;
use crate::ir::Shared;

/// Java `public interface JadxPass`.
///
/// Interface with open implementors (`SimpleAfterLoadPass`, the `Jadx*Pass` default-method
/// interfaces, plugin passes), so it is a `trait` (PORTING.md: interface with open impls). No
/// default methods in Java, so both methods are required. TYPES.tsv gives scope `value` and
/// `identity` equality, so no `PartialEq` is declared on the trait.
pub trait JadxPass {
	/// Java `JadxPassInfo getInfo()`: the pass info (name, description, ordering).
	///
	/// Java implementors do both: return a stored object (`SimpleAfterLoadPass.info`, a `final`
	/// field returned as is) or build a new one on every call (`ApplyMappingsPass`,
	/// `LoadMappingsPass`, `CodeMappingsPass`, and the anonymous `CacheInit` pass in `JadxWrapper`).
	/// A `&dyn` borrowed from `&self` cannot express the second kind, so the return is an owned
	/// `Shared<dyn JadxPassInfo>` handle (PORTING.md: identity interface with an empty TYPES.tsv
	/// column). A stored info is returned as a clone of its handle (same object, `ptr_eq` holds);
	/// a fresh one is wrapped in a new handle. The result does not borrow `self`, so a caller such
	/// as `PassMerge.MergePass` can keep it next to the pass it came from.
	fn get_info(&self) -> Shared<dyn JadxPassInfo>;

	/// Java `JadxPassType getPassType()`: the pass type (key used to group custom passes).
	/// Value type returned by value: implementors that build it per call and implementors that
	/// return a stored one both fit an owned return.
	///
	/// Java sub-interfaces (`JadxPreparePass`, `JadxAfterLoadPass`, `JadxDecompilePass`) supply
	/// this as a default method returning their `TYPE` constant. Rust has no default for a
	/// supertrait method inside a sub-trait, so every implementor of those sub-traits returns its
	/// `TYPE` explicitly from `get_pass_type`. A missed one would misroute the pass
	/// (`JadxDecompiler.addCustomPass` and `RootNode.mergePasses` key on this value).
	fn get_pass_type(&self) -> JadxPassType;

	/// Java cast `(JadxAfterLoadPass) pass` (`JadxDecompiler.loadFinished`).
	///
	/// Rust has no cross-trait cast on a `dyn JadxPass`, so this default returns `None` (Java:
	/// not an instance) and every `JadxAfterLoadPass` implementor overrides it with `Some(self)`.
	/// `JadxAfterLoadPass::init` takes `&self`, so a borrow is enough here.
	fn as_after_load_pass(&self) -> Option<&dyn JadxAfterLoadPass> {
		None
	}

	/// Java cast `(JadxPreparePass) p` (`RootNode.mergePasses`).
	///
	/// `JadxPreparePass::init` takes `&mut self` and the caller keeps the pass in a
	/// `Shared<dyn JadxPreparePass>` list, so the cast is on the handle: `this` is the handle that
	/// holds `self`. Default `None` (Java: not an instance; the caller throws
	/// `ClassCastException`). Implementors override with
	/// `this.downcast::<Self>(|_| &()).map(|s| s.upcast(|a| a as _))`.
	/// `Shared::downcast` never calls its `as_any` closure (the type check uses the type recorded
	/// at `Shared::new`), and `dyn JadxPass` has no `Any` supertrait to coerce to, so a dummy
	/// `&()` stands in for it.
	fn as_prepare_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxPreparePass>> {
		let _ = this;
		None
	}

	/// Java cast `(JadxDecompilePass) p` (`RootNode.mergePasses`). Same scheme as
	/// `as_prepare_pass`: default `None`, implementors override with
	/// `this.downcast::<Self>(|_| &()).map(|s| s.upcast(|a| a as _))`.
	fn as_decompile_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxDecompilePass>> {
		let _ = this;
		None
	}
}
