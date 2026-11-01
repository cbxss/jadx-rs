// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/debuginfo/JavaLocalVar.java

use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;
use jadx_java::java::{JStr, JStrBuilder, JavaHash};

/// Java `public class JavaLocalVar implements ILocalVar`.
///
/// `name` is non-null in practice (`hashCode` dereferences it) but comes from a nullable
/// `getUtf8`, so it is `Option` (rendered/compared like Java's `String`).
#[derive(Clone, Debug)]
pub struct JavaLocalVar {
	reg_num: i32,
	name: Option<JStr>,
	type_: Option<JStr>,
	sign: Option<JStr>,

	start_offset: i32,
	end_offset: i32,
}

impl JavaLocalVar {
	/// Java `public JavaLocalVar(int regNum, String name, @Nullable String type, @Nullable String
	/// sign, int startOffset, int endOffset)`.
	pub fn new(
		reg_num: i32,
		name: Option<JStr>,
		type_: Option<JStr>,
		sign: Option<JStr>,
		start_offset: i32,
		end_offset: i32,
	) -> JavaLocalVar {
		JavaLocalVar { reg_num, name, type_, sign, start_offset, end_offset }
	}

	/// Java `public void shiftRegNum(int maxStack)`.
	pub fn shift_reg_num(&mut self, max_stack: i32) {
		self.reg_num = self.reg_num.wrapping_add(max_stack); // convert local var to register
	}

	/// Java `public void setSignature(String sign)`.
	pub fn set_signature(&mut self, sign: Option<JStr>) {
		self.sign = sign;
	}

	/// Java `private static String formatOffset(int offset)`: `String.format("0x%04x", offset)`.
	fn format_offset(offset: i32) -> String {
		format!("0x{:04x}", offset)
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str(&Self::format_offset(self.start_offset));
		sb.append_char('-' as u16);
		sb.append_str(&Self::format_offset(self.end_offset));
		sb.append_str(": r").append_str(&self.reg_num.to_string()).append_str(" '");
		sb.append_nullable(self.name.as_ref());
		sb.append_str("' ");
		sb.append_nullable(self.type_.as_ref());
		if let Some(sign) = &self.sign {
			sb.append_str(", signature: ").append(sign);
		}
		sb.build()
	}
}

impl PartialEq for JavaLocalVar {
	/// Java `public boolean equals(Object o)`.
	fn eq(&self, other: &JavaLocalVar) -> bool {
		self.reg_num == other.reg_num
			&& self.start_offset == other.start_offset
			&& self.end_offset == other.end_offset
			&& self.name.as_ref().expect("NPE: JavaLocalVar.name") == other.name.as_ref().expect("NPE: JavaLocalVar.name")
	}
}

impl Eq for JavaLocalVar {}

impl JavaHash for JavaLocalVar {
	/// Java `public int hashCode()`.
	fn java_hash(&self) -> i32 {
		let mut result = self.reg_num;
		result = result.wrapping_mul(31).wrapping_add(self.name.as_ref().expect("NPE: JavaLocalVar.name").java_hash());
		result = result.wrapping_mul(31).wrapping_add(self.start_offset);
		result = result.wrapping_mul(31).wrapping_add(self.end_offset);
		result
	}
}

impl ILocalVar for JavaLocalVar {
	fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	fn get_reg_num(&self) -> i32 {
		self.reg_num
	}

	fn get_type(&self) -> Option<&JStr> {
		self.type_.as_ref()
	}

	fn get_signature(&self) -> Option<&JStr> {
		self.sign.as_ref()
	}

	fn get_start_offset(&self) -> i32 {
		self.start_offset
	}

	fn get_end_offset(&self) -> i32 {
		self.end_offset
	}

	fn is_marked_as_parameter(&self) -> bool {
		false
	}

	fn to_jstring(&self) -> JStr {
		JavaLocalVar::to_jstring(self)
	}
}
