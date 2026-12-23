// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/debuginfo/JavaLocalVar.java

//! `public class JavaLocalVar implements ILocalVar` (TYPES.tsv scope `value`, equality `java`).

use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;
use jadx_java::java::{JStr, JStrBuilder, JavaHash};

/// Fields per OWNERSHIP.tsv:1550-1555.
///
/// `type_` is `Option<JStr>`, not the `JStr` OWNERSHIP.tsv:1552 lists: the constructor marks
/// `type` `@Nullable`, and `LocalVarTypesAttr.reader()` really passes `null` for it
/// (LocalVarTypesAttr.java:32-36). `ILocalVar::get_type` is `Option<&JStr>` anyway.
///
/// `name` is `Option<JStr>` too: both readers pass `constPool.getUtf8(nameIdx)`, which is null for
/// index 0 (damaged class files). Java stores the null and throws only where it is dereferenced.
///
/// Java overrides `equals`/`hashCode` with value semantics over regNum, name, startOffset and
/// endOffset (type and sign excluded), so `PartialEq`/`Eq`/`JavaHash` are implemented by hand.
/// `JavaCodeReader` keys a `HashMap<JavaLocalVar, JavaLocalVar>` with them.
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
	/// Java `public JavaLocalVar(int regNum, String name, @Nullable String type, @Nullable String sign,
	/// int startOffset, int endOffset)`.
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
		// JAVA: int `+=` wraps on overflow.
		self.reg_num = self.reg_num.wrapping_add(max_stack); // convert local var to register
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `public int getRegNum()`.
	pub fn get_reg_num(&self) -> i32 {
		self.reg_num
	}

	/// Java `public String getType()`.
	pub fn get_type(&self) -> Option<&JStr> {
		self.type_.as_ref()
	}

	/// Java `public @Nullable String getSignature()`.
	pub fn get_signature(&self) -> Option<&JStr> {
		self.sign.as_ref()
	}

	/// Java `public void setSignature(String sign)`.
	///
	/// JAVA: the parameter is not annotated, but the only caller (`JavaCodeReader`) passes
	/// `typedVar.getSignature()`, which is `@Nullable`, so it takes `Option<JStr>`.
	pub fn set_signature(&mut self, sign: Option<JStr>) {
		self.sign = sign;
	}

	/// Java `public int getStartOffset()`.
	pub fn get_start_offset(&self) -> i32 {
		self.start_offset
	}

	/// Java `public int getEndOffset()`.
	pub fn get_end_offset(&self) -> i32 {
		self.end_offset
	}

	/// Java `public boolean isMarkedAsParameter()`.
	pub fn is_marked_as_parameter(&self) -> bool {
		false
	}

	/// Java `private static String formatOffset(int offset)`: `String.format("0x%04x", offset)`.
	fn format_offset(offset: i32) -> JStr {
		// JAVA: `%x` on a negative int prints its two's-complement bits, hence the `as u32`.
		JStr::from(format!("0x{:04x}", offset as u32))
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&JavaLocalVar::format_offset(self.start_offset));
		sb.append_char('-' as u16);
		sb.append(&JavaLocalVar::format_offset(self.end_offset));
		sb.append_str(": r");
		sb.append_str(&self.reg_num.to_string());
		sb.append_str(" '");
		// JAVA: string concat renders a null name or type as "null".
		match &self.name {
			Some(name) => {
				sb.append(name);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str("' ");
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

/// Java `public int hashCode()`.
impl JavaHash for JavaLocalVar {
	fn java_hash(&self) -> i32 {
		let name = self.name.as_ref().expect("NPE: JavaLocalVar.name is null");
		// JAVA: int arithmetic wraps on overflow.
		let mut result = self.reg_num;
		result = 31i32.wrapping_mul(result).wrapping_add(name.java_hash());
		result = 31i32.wrapping_mul(result).wrapping_add(self.start_offset);
		result = 31i32.wrapping_mul(result).wrapping_add(self.end_offset);
		result
	}
}

/// Java `public boolean equals(Object o)`.
///
/// JAVA: the `this == o` shortcut and the `instanceof` check are implied by the typed comparison.
impl PartialEq for JavaLocalVar {
	fn eq(&self, other: &JavaLocalVar) -> bool {
		self.reg_num == other.reg_num
			&& self.start_offset == other.start_offset
			&& self.end_offset == other.end_offset
			&& self.name == other.name
	}
}

impl Eq for JavaLocalVar {}

impl ILocalVar for JavaLocalVar {
	fn get_name(&self) -> Option<&JStr> {
		JavaLocalVar::get_name(self)
	}

	fn get_reg_num(&self) -> i32 {
		JavaLocalVar::get_reg_num(self)
	}

	fn get_type(&self) -> Option<&JStr> {
		JavaLocalVar::get_type(self)
	}

	fn get_signature(&self) -> Option<&JStr> {
		JavaLocalVar::get_signature(self)
	}

	fn get_start_offset(&self) -> i32 {
		JavaLocalVar::get_start_offset(self)
	}

	fn get_end_offset(&self) -> i32 {
		JavaLocalVar::get_end_offset(self)
	}

	fn is_marked_as_parameter(&self) -> bool {
		JavaLocalVar::is_marked_as_parameter(self)
	}

	fn to_jstring(&self) -> JStr {
		JavaLocalVar::to_jstring(self)
	}
}
