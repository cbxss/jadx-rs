// Ported from jadx-core/src/main/java/jadx/api/data/impl/JadxCodeRef.java

use crate::api::data::code_ref_type::CodeRefType;
use crate::api::data::i_java_code_ref::IJavaCodeRef;
use crate::api::java_variable::JavaVariable;
use crate::api::metadata::annotations::var_node::VarNodeRef;
use crate::java::hash::identity_hash_stand_in;
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public static JadxCodeRef forInsn(int offset)`.
pub fn for_insn(offset: i32) -> JadxCodeRef {
	JadxCodeRef::new_code_ref_type_int(CodeRefType::INSN, offset)
}

/// Java `public static JadxCodeRef forMthArg(int argIndex)`.
pub fn for_mth_arg(arg_index: i32) -> JadxCodeRef {
	JadxCodeRef::new_code_ref_type_int(CodeRefType::MTH_ARG, arg_index)
}

/// Java `public static JadxCodeRef forVar(int regNum, int ssaVersion)`.
pub fn for_var_int_int(reg_num: i32, ssa_version: i32) -> JadxCodeRef {
	// Java `regNum << 16 | ssaVersion` (shift count 16 is in range; overflow wraps).
	JadxCodeRef::new_code_ref_type_int(CodeRefType::VAR, reg_num.wrapping_shl(16) | ssa_version)
}

/// Java `public static JadxCodeRef forVar(JavaVariable javaVariable)`.
pub fn for_var_java_variable(java_variable: &JavaVariable) -> JadxCodeRef {
	for_var_int_int(java_variable.get_reg(), java_variable.get_ssa())
}

/// Java `public static JadxCodeRef forVar(VarNode varNode)`.
pub fn for_var_var_node(var_node: &VarNodeRef) -> JadxCodeRef {
	for_var_int_int(var_node.get_reg(), var_node.get_ssa())
}

/// Java `public static JadxCodeRef forCatch(int handlerOffset)`.
pub fn for_catch(handler_offset: i32) -> JadxCodeRef {
	JadxCodeRef::new_code_ref_type_int(CodeRefType::CATCH, handler_offset)
}

/// Java `public class JadxCodeRef implements IJavaCodeRef`.
///
/// TYPES.tsv: value scope, `java` equality. `attachType` is `Option` (null after the
/// json-deserialization constructor, OWNERSHIP.tsv).
#[derive(Clone, Debug)]
pub struct JadxCodeRef {
	attach_type: Option<CodeRefType>,
	index: i32,
}

impl JadxCodeRef {
	/// Java `public JadxCodeRef(CodeRefType attachType, int index)`.
	pub fn new_code_ref_type_int(attach_type: CodeRefType, index: i32) -> JadxCodeRef {
		JadxCodeRef {
			attach_type: Some(attach_type),
			index,
		}
	}

	/// Java `public JadxCodeRef()` — used for json serialization.
	pub fn new() -> JadxCodeRef {
		JadxCodeRef {
			attach_type: None,
			index: 0,
		}
	}

	/// Java `getAttachType()`.
	pub fn get_attach_type(&self) -> Option<CodeRefType> {
		self.attach_type
	}

	/// Java `setAttachType(CodeRefType attachType)`.
	pub fn set_attach_type(&mut self, attach_type: CodeRefType) {
		self.attach_type = Some(attach_type);
	}

	/// Java `getIndex()`.
	pub fn get_index(&self) -> i32 {
		self.index
	}

	/// Java `setIndex(int index)`.
	pub fn set_index(&mut self, index: i32) {
		self.index = index;
	}

	/// Java `equals(Object o)` against another `JadxCodeRef` (the `this == o` fast path is subsumed
	/// by the field comparison).
	pub fn equals(&self, other: &JadxCodeRef) -> bool {
		self.get_index() == other.get_index() && self.get_attach_type() == other.get_attach_type()
	}

	/// Java `hashCode()` = `31 * getAttachType().hashCode() + getIndex()`. Enum `hashCode()` is the
	/// identity hash (`identity_hash_stand_in(ordinal)`); a null `attachType` NPEs.
	pub fn hash_code(&self) -> i32 {
		let attach_type = self
			.get_attach_type()
			.expect("NullPointerException: getAttachType() is null in hashCode()");
		31i32
			.wrapping_mul(identity_hash_stand_in(attach_type.ordinal()))
			.wrapping_add(self.get_index())
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("JadxCodeRef{");
		sb.append_str("attachType=");
		match self.attach_type {
			Some(t) => {
				sb.append(&t.to_jstring());
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(", index=");
		sb.append_str(&self.index.to_string());
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IJavaCodeRef for JadxCodeRef {
	fn get_attach_type(&self) -> Option<CodeRefType> {
		JadxCodeRef::get_attach_type(self)
	}

	fn get_index(&self) -> i32 {
		JadxCodeRef::get_index(self)
	}

	/// Java `equals(Object o)` through the trait. The `o instanceof JadxCodeRef` check cannot be made
	/// on `&dyn IJavaCodeRef` (see `IJavaCodeRef` docs; DIVERGENCES.md): fields are compared through
	/// the getters.
	fn java_equals(&self, other: &dyn IJavaCodeRef) -> bool {
		self.get_index() == other.get_index() && self.get_attach_type() == other.get_attach_type()
	}

	fn java_hash(&self) -> i32 {
		self.hash_code()
	}

	fn to_jstring(&self) -> JStr {
		JadxCodeRef::to_jstring(self)
	}
}

impl PartialEq for JadxCodeRef {
	fn eq(&self, other: &JadxCodeRef) -> bool {
		self.equals(other)
	}
}

impl Eq for JadxCodeRef {}

impl JavaHash for JadxCodeRef {
	fn java_hash(&self) -> i32 {
		self.hash_code()
	}
}

crate::java_to_string_no_cx!(JadxCodeRef);
