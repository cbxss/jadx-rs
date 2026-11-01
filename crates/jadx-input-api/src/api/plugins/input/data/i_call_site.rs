// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/ICallSite.java

use crate::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use crate::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;

/// Java `public interface ICallSite extends ICustomPayload`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// `extends` maps to a supertrait. TYPES.tsv: scope `value`, equality `identity`, empty Rust
/// column, so a held value is `Shared<dyn ICallSite>` (PORTING.md resolved question 9); the
/// payload slot `DexInsnData.payload` reaches it through the `ICustomPayload` `Any` downcast.
/// Implementor `CallSite` (`jadx.api.plugins.input.data.impl.CallSite`).
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
pub trait ICallSite: ICustomPayload {
	/// Java `List<EncodedValue> getValues()`: the call site's encoded values. The implementor's
	/// list is internal storage (`CallSite.values`, `Vec<EncodedValue>` per OWNERSHIP.tsv), so the
	/// getter returns a live view `&[EncodedValue]` (PORTING.md "Lists returned by getters").
	fn get_values(&self) -> &[EncodedValue];

	/// Java `void load()`: lazy loading of the call site's values. Mutates the implementor, so it
	/// takes `&mut self`. Callers holding a `Shared<dyn ICallSite>` call it through `get_mut()`.
	fn load(&mut self);
}
