// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/insns/custom/IArrayPayload.java

use crate::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_java::shared::Shared;

/// Java `public interface IArrayPayload extends ICustomPayload`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// `extends` maps to a supertrait. TYPES.tsv: scope `value`, equality `identity`; implementor
/// `DexArrayPayload` (`jadx.plugins.input.dex.insns.payloads.DexArrayPayload`).
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
pub trait IArrayPayload: ICustomPayload {
	/// Java `int getSize()`: number of array elements.
	fn get_size(&self) -> i32;

	/// Java `int getElementSize()`: size of one element in bytes.
	fn get_element_size(&self) -> i32;

	/// Java `Object getData()`: the array data. OWNERSHIP.tsv gives the stored type as
	/// `ArrayPayload` (enum I8/I16/I32/I64 boxed slice by elemSize).
	///
	/// TODO(guide_gaps): `ArrayPayload` has no module path yet. It is not in TYPES.tsv, no ported
	/// file defines it, and a trait signature cannot carry `todo!()`. Needs `crate::...::ArrayPayload`
	/// (DexArrayPayload.data, FillArrayData.data); the `use` is added once the enum has a home.
	///
	/// Returns a shared handle, not a borrow: Java returns the same array reference, and
	/// FillArrayData.isSame compares `data == other.data` by identity, so copies must hold the
	/// same object (PORTING.md "Identity and equality", Shared handles).
	fn get_data(&self) -> Shared<ArrayPayload>;
}
