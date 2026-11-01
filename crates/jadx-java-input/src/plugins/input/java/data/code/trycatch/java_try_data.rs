// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/trycatch/JavaTryData.java

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::i_catch::ICatch;
use jadx_input_api::api::plugins::input::data::i_try::ITry;
use jadx_java::java::{JStr, JStrBuilder, JavaHash};
use jadx_java::shared::Shared;

/// Java `public class JavaTryData implements ITry`. `catchHandler` is null until `setCatch`.
/// `equals`/`hashCode` read only the (final) offsets, so it is used directly as a map key.
pub struct JavaTryData {
	start_offset: i32,
	end_offset: i32,
	catch_handler: Option<Shared<dyn ICatch>>,
}

impl JavaTryData {
	/// Java `public JavaTryData(int startOffset, int endOffset)`.
	pub fn new(start_offset: i32, end_offset: i32) -> JavaTryData {
		JavaTryData { start_offset, end_offset, catch_handler: None }
	}

	/// Java `public void setCatch(ICatch catchHandler)`.
	pub fn set_catch(&mut self, catch_handler: Shared<dyn ICatch>) {
		self.catch_handler = Some(catch_handler);
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Try{");
		sb.append(&utils::format_offset(self.start_offset));
		sb.append_str(" - ");
		sb.append(&utils::format_offset(self.end_offset));
		sb.append_str(": ");
		match &self.catch_handler {
			Some(c) => {
				let s = c.get_ref().to_jstring();
				sb.append(&s);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl PartialEq for JavaTryData {
	fn eq(&self, that: &JavaTryData) -> bool {
		self.start_offset == that.start_offset && self.end_offset == that.end_offset
	}
}

impl Eq for JavaTryData {}

impl JavaHash for JavaTryData {
	/// Java `public int hashCode()`: `startOffset + 31 * endOffset`.
	fn java_hash(&self) -> i32 {
		self.start_offset.wrapping_add(self.end_offset.wrapping_mul(31))
	}
}

impl ITry for JavaTryData {
	fn get_catch(&self) -> Shared<dyn ICatch> {
		self.catch_handler.clone().expect("NPE: JavaTryData.catchHandler")
	}

	fn get_start_offset(&self) -> i32 {
		self.start_offset
	}

	fn get_end_offset(&self) -> i32 {
		self.end_offset
	}

	fn to_jstring(&self) -> JStr {
		JavaTryData::to_jstring(self)
	}
}
