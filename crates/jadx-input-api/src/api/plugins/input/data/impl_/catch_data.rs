// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/CatchData.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::i_catch::ICatch;
use crate::api::plugins::input::data::impl_::input_utils::format_offset;

/// Java `public class CatchData implements ICatch`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` is derived. Fields per OWNERSHIP.tsv: `int[] handlers` -> `Box<[i32]>`,
/// `String[] types` -> `Box<[JStr]>`, `int allHandler` -> `i32`, all `final`.
/// Java could hold a `null` entry in `types` (JavaCodeReader.convertSingleCatches leaves a second
/// catch-all entry in the list); OWNERSHIP.tsv and `ICatch::get_types` use non-null `JStr`, so the
/// producer must map that case (divergence to record in DIVERGENCES.md).
pub struct CatchData {
	handlers: Box<[i32]>,
	types: Box<[JStr]>,
	all_handler: i32,
}

impl CatchData {
	/// Java `public CatchData(int[] handlers, String[] types, int allHandler)`.
	/// Java stores the arrays by reference; the Rust port takes ownership of them.
	pub fn new(handlers: Box<[i32]>, types: Box<[JStr]>, all_handler: i32) -> CatchData {
		CatchData {
			handlers,
			types,
			all_handler,
		}
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Catch:");
		let size = self.types.len();
		for i in 0..size {
			sb.append_char(' ' as u16);
			sb.append(&self.types[i]);
			sb.append_str("->")
				.append(&format_offset(self.handlers[i]));
		}
		if self.all_handler != -1 {
			sb.append_str(" all->").append(&format_offset(self.all_handler));
		}
		sb.build()
	}
}

impl ICatch for CatchData {
	/// Java `public String[] getTypes()`.
	fn get_types(&self) -> &[JStr] {
		&self.types
	}

	/// Java `public int[] getHandlers()`.
	fn get_handlers(&self) -> &[i32] {
		&self.handlers
	}

	/// Java `public int getCatchAllHandler()`.
	fn get_catch_all_handler(&self) -> i32 {
		self.all_handler
	}

	/// Java `public String toString()` (dynamic dispatch through `ICatch`).
	fn to_jstring(&self) -> JStr {
		// Inherent method takes priority over the trait method of the same name.
		CatchData::to_jstring(self)
	}
}

impl fmt::Display for CatchData {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
