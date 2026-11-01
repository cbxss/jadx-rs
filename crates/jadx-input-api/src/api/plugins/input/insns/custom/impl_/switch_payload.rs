// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/insns/custom/impl/SwitchPayload.java

use crate::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use crate::api::plugins::input::insns::custom::i_switch_payload::ISwitchPayload;

/// Java `public class SwitchPayload implements ISwitchPayload`.
///
/// Fields per OWNERSHIP.tsv (all `private final`): `size: int` -> `i32`, `keys: int[]` and
/// `targets: int[]` -> `Box<[i32]>`. Equality and `toString` are not overridden in Java, so the
/// type keeps identity semantics (TYPES.tsv equality `identity`) and gets no `PartialEq`/`Display`.
pub struct SwitchPayload {
	size: i32,
	keys: Box<[i32]>,
	targets: Box<[i32]>,
}

impl SwitchPayload {
	/// Java `public SwitchPayload(int size, int[] keys, int[] targets)`. Single constructor, so
	/// it is `new` (OVERLOADS.tsv has no entry). The Java callers pass freshly built arrays
	/// (`DexInsnFormat`, `LookupSwitchDecoder`, `TableSwitchDecoder`), so the arrays are taken
	/// by value rather than aliased.
	pub fn new(size: i32, keys: Box<[i32]>, targets: Box<[i32]>) -> SwitchPayload {
		SwitchPayload { size, keys, targets }
	}
}

/// Java `ISwitchPayload extends ICustomPayload`. `ICustomPayload` declares no members, so the
/// supertrait impl is empty.
impl ICustomPayload for SwitchPayload {}

impl ISwitchPayload for SwitchPayload {
	/// Java `@Override public int getSize()`.
	fn get_size(&self) -> i32 {
		self.size
	}

	/// Java `@Override public int[] getKeys()`: returns the internal array (live view).
	fn get_keys(&self) -> &[i32] {
		&self.keys
	}

	/// Java `@Override public int[] getTargets()`: returns the internal array (live view).
	fn get_targets(&self) -> &[i32] {
		&self.targets
	}
}
