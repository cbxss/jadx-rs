// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/debuginfo/DexLocalVar.java

//! `public class DexLocalVar implements ILocalVar` (TYPES.tsv scope `value`, equality `identity`).

use jadx_core::api::plugins::utils::utils::format_offset;
use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;
use jadx_java::java::{JStr, JStrBuilder};

use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// Java `private static final int PARAM_START_OFFSET = -1;`
const PARAM_START_OFFSET: i32 = -1;

/// Fields per OWNERSHIP.tsv.
///
/// Java `equals`/`hashCode` delegate to `Object` (identity), so no `PartialEq`/`JavaHash` is
/// derived: Java `==` on a `DexLocalVar` is pointer identity of the holder.
pub struct DexLocalVar {
	reg_num: i32,
	name: Option<JStr>,
	type_: Option<JStr>,
	sign: Option<JStr>,

	is_end: bool,
	start_offset: i32,
	end_offset: i32,
}

impl DexLocalVar {
	/// Java `public DexLocalVar(SectionReader dex, int regNum, int nameId, int typeId, int signId)`.
	pub fn new_section_reader_int_int_int_int(
		dex: &mut SectionReader,
		reg_num: i32,
		name_id: i32,
		type_id: i32,
		sign_id: i32,
	) -> DexLocalVar {
		let name = dex.get_string(name_id);
		let type_ = dex.get_type(type_id);
		let sign = dex.get_string(sign_id);
		// `name` and `type` are Option<JStr> (OWNERSHIP.tsv:182-183): getString/getType return
		// null for NO_INDEX, passed straight through as in Java.
		DexLocalVar::new_int_string_string_string(reg_num, name, type_, sign)
	}

	/// Java `public DexLocalVar(int regNum, String name, String type)`.
	pub fn new_int_string_string(reg_num: i32, name: Option<JStr>, type_: Option<JStr>) -> DexLocalVar {
		DexLocalVar::new_int_string_string_string(reg_num, name, type_, None)
	}

	/// Java `public DexLocalVar(int regNum, String name, String type, @Nullable String sign)`.
	pub fn new_int_string_string_string(reg_num: i32, name: Option<JStr>, type_: Option<JStr>, sign: Option<JStr>) -> DexLocalVar {
		DexLocalVar { reg_num, name, type_, sign, is_end: false, start_offset: 0, end_offset: 0 }
	}

	/// Java `public void start(int addr)`.
	pub fn start(&mut self, addr: i32) {
		self.is_end = false;
		self.start_offset = addr;
	}

	/// Java `public boolean end(int addr)`: sets end address of local variable.
	/// Returns `true` if local variable was active, else `false`.
	pub fn end(&mut self, addr: i32) -> bool {
		if self.is_end {
			return false;
		}
		self.is_end = true;
		self.end_offset = addr;
		true
	}

	/// Java `public int getRegNum()`.
	pub fn get_reg_num(&self) -> i32 {
		self.reg_num
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `public String getType()`.
	pub fn get_type(&self) -> Option<&JStr> {
		self.type_.as_ref()
	}

	/// Java `@Nullable public String getSignature()`.
	pub fn get_signature(&self) -> Option<&JStr> {
		self.sign.as_ref()
	}

	/// Java `public int getStartOffset()`.
	pub fn get_start_offset(&self) -> i32 {
		self.start_offset
	}

	/// Java `public void markAsParameter()`.
	pub fn mark_as_parameter(&mut self) {
		self.start_offset = PARAM_START_OFFSET;
	}

	/// Java `public boolean isMarkedAsParameter()`.
	pub fn is_marked_as_parameter(&self) -> bool {
		self.start_offset == PARAM_START_OFFSET
	}

	/// Java `public int getEndOffset()`.
	pub fn get_end_offset(&self) -> i32 {
		self.end_offset
	}

	/// Java `public boolean isEnd()`.
	pub fn is_end(&self) -> bool {
		self.is_end
	}

	// Java `equals(Object)` / `hashCode()` return `super.equals/hashCode` (Object identity):
	// intentionally no `PartialEq` / `JavaHash` impl.

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		if self.start_offset == -1 {
			sb.append_str("-1 ");
		} else {
			sb.append(&format_offset(self.start_offset));
		}
		sb.append_char('-' as u16);
		if self.is_end {
			sb.append(&format_offset(self.end_offset));
		} else {
			sb.append_str("      ");
		}
		sb.append_str(": r");
		sb.append_str(&self.reg_num.to_string());
		sb.append_str(" '");
		// Java string concat renders a null name as "null".
		match &self.name {
			Some(name) => {
				sb.append(name);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str("' ");
		// Java string concat renders a null type as "null".
		match &self.type_ {
			Some(type_) => {
				sb.append(type_);
			}
			None => {
				sb.append_str("null");
			}
		}
		if let Some(sign) = &self.sign {
			sb.append_str(", signature: ");
			sb.append(sign);
		}
		sb.build()
	}
}

impl ILocalVar for DexLocalVar {
	fn get_name(&self) -> Option<&JStr> {
		DexLocalVar::get_name(self)
	}

	fn get_reg_num(&self) -> i32 {
		DexLocalVar::get_reg_num(self)
	}

	fn get_type(&self) -> Option<&JStr> {
		DexLocalVar::get_type(self)
	}

	fn get_signature(&self) -> Option<&JStr> {
		DexLocalVar::get_signature(self)
	}

	fn get_start_offset(&self) -> i32 {
		DexLocalVar::get_start_offset(self)
	}

	fn get_end_offset(&self) -> i32 {
		DexLocalVar::get_end_offset(self)
	}

	fn is_marked_as_parameter(&self) -> bool {
		DexLocalVar::is_marked_as_parameter(self)
	}

	fn to_jstring(&self) -> JStr {
		DexLocalVar::to_jstring(self)
	}
}
