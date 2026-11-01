// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/insns/payloads/DexArrayPayload.java

use jadx_input_api::api::plugins::input::insns::custom::i_array_payload::{ArrayPayload, IArrayPayload};
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_java::shared::Shared;

/// Java `public class DexArrayPayload implements IArrayPayload`.
///
/// Value class (TYPES.tsv scope `value`, equality `identity`); Java does not override `equals`,
/// `hashCode` or `toString`, so no `PartialEq`, `JavaHash` or `to_jstring` is generated. All
/// fields are `private final` (OWNERSHIP.tsv): `size: int` -> `i32`, `elemSize: int` -> `i32`,
/// `data: Object` -> `ArrayPayload` (the enum over `byte[]` / `short[]` / `int[]` / `long[]`,
/// selected by `elemSize`).
pub struct DexArrayPayload {
	size: i32,
	elem_size: i32,
	/// OWNERSHIP.tsv: `ArrayPayload` (enum I8/I16/I32/I64 boxed slice by elemSize), held as a
	/// `Shared` handle: Java `FillArrayData.isSame` compares `data == other.data` by identity and
	/// `copy()` passes the same array on, so every holder must see the same object.
	data: Shared<ArrayPayload>,
}

impl DexArrayPayload {
	/// Java `public DexArrayPayload(int size, int elemSize, Object data)`. Single constructor, so
	/// it is `new` (OVERLOADS.tsv has no entry). The Java caller (`DexInsnFormat`) passes a
	/// freshly built array, so `data` is taken by value as a new handle.
	///
	/// The enum variant is chosen by the caller (`DexInsnFormat`), which must replicate Java's
	/// `elemSize` switch exactly: 1 -> I8, 2 -> I16, 4 -> I32, 8 -> I64, and 0 -> the empty I8
	/// variant (Java `new byte[0]`). `size` is stored as given, independent of the slice length
	/// (Java `getSize` returns it unchanged). Java also allows inconsistent (`elemSize`, `data`)
	/// pairs that this constructor cannot express.
	pub fn new(size: i32, elem_size: i32, data: Shared<ArrayPayload>) -> DexArrayPayload {
		DexArrayPayload { size, elem_size, data }
	}
}

/// Java `DexArrayPayload implements IArrayPayload`, which extends `ICustomPayload`. Java's
/// `(IArrayPayload) payload` cast on an `ICustomPayload` is expressed through the
/// `ICustomPayload::as_array_payload` hook: this implementor is an `IArrayPayload`, so it
/// returns itself.
impl ICustomPayload for DexArrayPayload {
	fn as_array_payload(&self) -> Option<&dyn IArrayPayload> {
		Some(self)
	}
}

impl IArrayPayload for DexArrayPayload {
	/// Java `@Override public int getSize()`.
	fn get_size(&self) -> i32 {
		self.size
	}

	/// Java `@Override public int getElementSize()`.
	fn get_element_size(&self) -> i32 {
		self.elem_size
	}

	/// Java `@Override public Object getData()`: returns the stored array (same reference). The
	/// returned handle aliases the stored object, so `ptr_eq` holds between the two.
	fn get_data(&self) -> Shared<ArrayPayload> {
		self.data.clone()
	}
}
