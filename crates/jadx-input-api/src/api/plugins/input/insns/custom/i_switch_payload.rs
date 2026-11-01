// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/insns/custom/ISwitchPayload.java

use crate::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;

/// Java `public interface ISwitchPayload extends ICustomPayload`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// `extends` maps to supertraits. TYPES.tsv: scope `value`, equality `identity`; implementor
/// `SwitchPayload` (`jadx.api.plugins.input.insns.custom.impl.SwitchPayload`).
///
/// No fields and no constants. All three members are getters: `int getSize()` maps to `i32`;
/// `int[] getKeys()` and `int[] getTargets()` return the implementor's internal arrays
/// (`SwitchPayload.keys` / `targets`, `Box<[i32]>` per OWNERSHIP.tsv), so they map to `&[i32]`
/// (PORTING.md "Lists returned by getters"). The returned slices are read-only borrows of the
/// payload's storage, not mutable views: Java callers that write through the returned array (e.g.
/// `SwitchData.fixTargets`, which does `targets[i] += switchOffset`) must copy the data into their
/// own storage first and mutate that copy. None of the members is overloaded in OVERLOADS.tsv, so
/// each keeps its plain snake_case name. No `cx`/`root` is needed: these are input-API data
/// accessors.
pub trait ISwitchPayload: ICustomPayload {
	/// Java `int getSize()`: number of entries in the switch table.
	fn get_size(&self) -> i32;

	/// Java `int[] getKeys()`: switch case keys.
	fn get_keys(&self) -> &[i32];

	/// Java `int[] getTargets()`: branch target offsets, parallel to `get_keys()`.
	fn get_targets(&self) -> &[i32];
}
