// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/TryData.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::i_catch::ICatch;
use crate::api::plugins::input::data::i_try::ITry;
use crate::api::plugins::input::data::impl_::input_utils::format_offset;

/// Java `public class TryData implements ITry`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` is derived. OWNERSHIP.tsv: `int startOffset`, `int endOffset` -> `i32`.
/// OWNERSHIP.tsv row `TryData.catchHandler`: java type `ICatch`, `final`, ownership `borrowed?`,
/// owner scope `value`, rust `ICatch`, ref_scopes `value`. The table leaves the ownership open. The
/// chosen mapping is `Shared<dyn ICatch>`: TYPES.tsv gives `ICatch` identity equality and an empty
/// Rust column, which PORTING.md resolved question 9 maps to a shared handle. `DexCodeReader.getTries`
/// hands one `ICatch` object to every `TryData` with the same handler offset, so the handle is
/// cloned, not copied (same as `ITry::get_catch`).
pub struct TryData {
	start_offset: i32,
	end_offset: i32,
	catch_handler: Shared<dyn ICatch>,
}

impl TryData {
	/// Java `public TryData(int startOffset, int endOffset, ICatch catchHandler)`.
	pub fn new(start_offset: i32, end_offset: i32, catch_handler: Shared<dyn ICatch>) -> TryData {
		TryData {
			start_offset,
			end_offset,
			catch_handler,
		}
	}

	/// Java `public String toString()`:
	/// `"Try{" + formatOffset(startOffset) + " - " + formatOffset(endOffset) + ": " + catchHandler + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Try{")
			.append(&format_offset(self.start_offset))
			.append_str(" - ")
			.append(&format_offset(self.end_offset))
			.append_str(": ");
		// JAVA: + catchHandler -> String.valueOf(ICatch), i.e. the dynamic class's toString().
		// ICatch::to_jstring is the trait's toString dispatch.
		let catch_text: JStr = self.catch_handler.get().to_jstring();
		sb.append(&catch_text).append_char('}' as u16);
		sb.build()
	}
}

impl ITry for TryData {
	/// Java `public ICatch getCatch()`: returns the shared handle (clone keeps `ptr_eq`).
	fn get_catch(&self) -> Shared<dyn ICatch> {
		self.catch_handler.clone()
	}

	/// Java `public int getStartOffset()`.
	fn get_start_offset(&self) -> i32 {
		self.start_offset
	}

	/// Java `public int getEndOffset()`.
	fn get_end_offset(&self) -> i32 {
		self.end_offset
	}

	/// Java `public String toString()` (dynamic dispatch through `ITry`).
	fn to_jstring(&self) -> JStr {
		// Inherent method takes priority over the trait method of the same name.
		TryData::to_jstring(self)
	}
}

impl fmt::Display for TryData {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
