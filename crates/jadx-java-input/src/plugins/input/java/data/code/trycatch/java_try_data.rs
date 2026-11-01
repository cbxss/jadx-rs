// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/trycatch/JavaTryData.java

use std::fmt;

use jadx_core::api::plugins::utils::utils::format_offset;
use jadx_input_api::api::plugins::input::data::i_catch::ICatch;
use jadx_input_api::api::plugins::input::data::i_try::ITry;
use jadx_java::java::{JStr, JStrBuilder, JavaHash};
use jadx_java::shared::Shared;

/// Java `public class JavaTryData implements ITry`.
///
/// TYPES.tsv: scope `value`, equality `java` (overrides `equals`/`hashCode` by
/// `startOffset`/`endOffset`; `JavaCodeReader.getTries` uses it as a `HashMap` key).
/// OWNERSHIP.tsv: `startOffset`, `endOffset` -> `i32`; `catchHandler` -> `Option<ICatch>`
/// (null until `setCatch`). The handler is an identity-equality interface value with an empty Rust
/// column (PORTING.md resolved question 9), held as `Shared<dyn ICatch>` like `TryData`.
pub struct JavaTryData {
	start_offset: i32,
	end_offset: i32,
	// JAVA: `private ICatch catchHandler;` (default null) -> `Option<Shared<dyn ICatch>>`.
	catch_handler: Option<Shared<dyn ICatch>>,
}

impl JavaTryData {
	/// Java `public JavaTryData(int startOffset, int endOffset)`.
	pub fn new(start_offset: i32, end_offset: i32) -> JavaTryData {
		JavaTryData {
			start_offset,
			end_offset,
			catch_handler: None,
		}
	}

	/// Java `public void setCatch(ICatch catchHandler)`.
	pub fn set_catch(&mut self, catch_handler: Shared<dyn ICatch>) {
		self.catch_handler = Some(catch_handler);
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
		// JAVA: + catchHandler -> String.valueOf(ICatch): "null" when unset, else the dynamic
		// class's toString() (ICatch::to_jstring).
		match &self.catch_handler {
			Some(c) => {
				let catch_text: JStr = c.get_ref().to_jstring();
				sb.append(&catch_text);
			}
			None => {
				sb.append_nullable(None);
			}
		}
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl ITry for JavaTryData {
	/// Java `public ICatch getCatch()`.
	fn get_catch(&self) -> Shared<dyn ICatch> {
		// JAVA: returns null before setCatch; ITry::get_catch has no nullable return, so an unset
		// handler panics. JavaCodeReader.getTries sets the handler on every try it returns.
		self.catch_handler.clone().expect("JavaTryData.getCatch(): catchHandler is null")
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
		JavaTryData::to_jstring(self)
	}
}

/// Java `equals`: `startOffset == that.startOffset && endOffset == that.endOffset`
/// (`catchHandler` is ignored).
impl PartialEq for JavaTryData {
	fn eq(&self, other: &JavaTryData) -> bool {
		self.start_offset == other.start_offset && self.end_offset == other.end_offset
	}
}

impl Eq for JavaTryData {}

impl JavaHash for JavaTryData {
	/// Java `hashCode`: `startOffset + 31 * endOffset` (int overflow wraps).
	fn java_hash(&self) -> i32 {
		self.start_offset.wrapping_add(31i32.wrapping_mul(self.end_offset))
	}
}

impl std::hash::Hash for JavaTryData {
	/// Consistent with `PartialEq` (offsets only).
	fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
		self.start_offset.hash(state);
		self.end_offset.hash(state);
	}
}

impl fmt::Display for JavaTryData {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
