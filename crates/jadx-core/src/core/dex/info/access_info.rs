// Ported from jadx-core/src/main/java/jadx/core/dex/info/AccessInfo.java

use std::fmt;

use jadx_input_api::api::plugins::input::data::access_flags::AccessFlags;

use crate::core::consts::Consts;
use crate::core::utils::exceptions::jadx_runtime_exception::JadxError;
use crate::java::JStr;

// Java `AccessInfo` does not override equals/hashCode (identity equality, value scope):
// no PartialEq/Hash are derived.
#[derive(Clone, Copy, Debug)]
pub struct AccessInfo {
	acc_flags: i32,
	r#type: AFType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AFType {
	CLASS,
	FIELD,
	METHOD,
}

impl fmt::Display for AFType {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(match self {
			AFType::CLASS => "CLASS",
			AFType::FIELD => "FIELD",
			AFType::METHOD => "METHOD",
		})
	}
}

impl AccessInfo {
	pub const VISIBILITY_FLAGS: i32 = AccessFlags::PUBLIC | AccessFlags::PROTECTED | AccessFlags::PRIVATE;

	pub fn new(access_flags: i32, r#type: AFType) -> AccessInfo {
		AccessInfo {
			acc_flags: access_flags,
			r#type,
		}
	}

	pub fn contains_flag(&self, flag: i32) -> bool {
		(self.acc_flags & flag) != 0
	}

	pub fn contains_flags(&self, flags: &[i32]) -> bool {
		for &flag in flags {
			if (self.acc_flags & flag) == 0 {
				return false;
			}
		}
		true
	}

	pub fn remove(&self, flag: i32) -> AccessInfo {
		if self.contains_flag(flag) {
			return AccessInfo::new(self.acc_flags & !flag, self.r#type);
		}
		*self
	}

	pub fn add(&self, flag: i32) -> AccessInfo {
		if !self.contains_flag(flag) {
			return AccessInfo::new(self.acc_flags | flag, self.r#type);
		}
		*self
	}

	pub fn change_visibility(&self, flag: i32) -> AccessInfo {
		let current_vis_flags = self.acc_flags & Self::VISIBILITY_FLAGS;
		if current_vis_flags == flag {
			return *self;
		}
		let unset_all_vis_flags = self.acc_flags & !Self::VISIBILITY_FLAGS;
		AccessInfo::new(unset_all_vis_flags | flag, self.r#type)
	}

	pub fn get_visibility(&self) -> AccessInfo {
		AccessInfo::new(self.acc_flags & Self::VISIBILITY_FLAGS, self.r#type)
	}

	pub fn is_visibility_weaker_than(&self, other_acc_info: &AccessInfo) -> Result<bool, JadxError> {
		let this_vis = self.acc_flags & Self::VISIBILITY_FLAGS;
		let other_vis = other_acc_info.acc_flags & Self::VISIBILITY_FLAGS;
		if this_vis == other_vis {
			return Ok(false);
		}
		Ok(Self::ordered_visibility(this_vis)? < Self::ordered_visibility(other_vis)?)
	}

	fn ordered_visibility(flag: i32) -> Result<i32, JadxError> {
		match flag {
			AccessFlags::PRIVATE => Ok(1),
			0 => Ok(2), // package-private
			AccessFlags::PROTECTED => Ok(3),
			AccessFlags::PUBLIC => Ok(4),
			_ => Err(JadxError::runtime(format!("Unexpected visibility flag: {}", flag))),
		}
	}

	pub fn is_public(&self) -> bool {
		(self.acc_flags & AccessFlags::PUBLIC) != 0
	}

	pub fn is_protected(&self) -> bool {
		(self.acc_flags & AccessFlags::PROTECTED) != 0
	}

	pub fn is_private(&self) -> bool {
		(self.acc_flags & AccessFlags::PRIVATE) != 0
	}

	pub fn is_package_private(&self) -> bool {
		(self.acc_flags & Self::VISIBILITY_FLAGS) == 0
	}

	pub fn is_abstract(&self) -> bool {
		(self.acc_flags & AccessFlags::ABSTRACT) != 0
	}

	pub fn is_interface(&self) -> bool {
		(self.acc_flags & AccessFlags::INTERFACE) != 0
	}

	pub fn is_annotation(&self) -> bool {
		(self.acc_flags & AccessFlags::ANNOTATION) != 0
	}

	pub fn is_native(&self) -> bool {
		(self.acc_flags & AccessFlags::NATIVE) != 0
	}

	pub fn is_static(&self) -> bool {
		(self.acc_flags & AccessFlags::STATIC) != 0
	}

	pub fn is_final(&self) -> bool {
		(self.acc_flags & AccessFlags::FINAL) != 0
	}

	pub fn is_constructor(&self) -> bool {
		(self.acc_flags & AccessFlags::CONSTRUCTOR) != 0
	}

	pub fn is_enum(&self) -> bool {
		(self.acc_flags & AccessFlags::ENUM) != 0
	}

	pub fn is_synthetic(&self) -> bool {
		(self.acc_flags & AccessFlags::SYNTHETIC) != 0
	}

	pub fn is_bridge(&self) -> bool {
		(self.acc_flags & AccessFlags::BRIDGE) != 0
	}

	pub fn is_var_args(&self) -> bool {
		(self.acc_flags & AccessFlags::VARARGS) != 0
	}

	pub fn is_synchronized(&self) -> bool {
		(self.acc_flags & (AccessFlags::SYNCHRONIZED | AccessFlags::DECLARED_SYNCHRONIZED)) != 0
	}

	pub fn is_transient(&self) -> bool {
		(self.acc_flags & AccessFlags::TRANSIENT) != 0
	}

	pub fn is_volatile(&self) -> bool {
		(self.acc_flags & AccessFlags::VOLATILE) != 0
	}

	pub fn is_module_info(&self) -> bool {
		(self.acc_flags & AccessFlags::MODULE) != 0
	}

	pub fn is_data(&self) -> bool {
		(self.acc_flags & AccessFlags::DATA) != 0
	}

	pub fn get_type(&self) -> AFType {
		self.r#type
	}

	pub fn make_string(&self, show_hidden: bool) -> JStr {
		JStr::from(self.make_string_native(show_hidden).as_str())
	}

	/// Body of Java `makeString`; the result is ASCII-only, so building it as a native
	/// `String` is equivalent. Shared by `make_string` and `Display`.
	fn make_string_native(&self, show_hidden: bool) -> String {
		let mut code = String::new();
		if self.is_public() {
			code.push_str("public ");
		}
		if self.is_private() {
			code.push_str("private ");
		}
		if self.is_protected() {
			code.push_str("protected ");
		}
		if self.is_static() {
			code.push_str("static ");
		}
		if self.is_final() {
			code.push_str("final ");
		}
		if self.is_abstract() {
			code.push_str("abstract ");
		}
		if self.is_native() {
			code.push_str("native ");
		}
		match self.r#type {
			AFType::METHOD => {
				if self.is_synchronized() {
					code.push_str("synchronized ");
				}
				if show_hidden {
					if self.is_bridge() {
						code.push_str("/* bridge */ ");
					}
					if Consts::DEBUG && self.is_var_args() {
						code.push_str("/* varargs */ ");
					}
				}
			}

			AFType::FIELD => {
				if self.is_volatile() {
					code.push_str("volatile ");
				}
				if self.is_transient() {
					code.push_str("transient ");
				}
			}

			AFType::CLASS => {
				if (self.acc_flags & AccessFlags::STRICT) != 0 {
					code.push_str("strict ");
				}
				if show_hidden {
					if self.is_data() {
						code.push_str("/* data */ ");
					}
					if self.is_module_info() {
						code.push_str("/* module-info */ ");
					}
					if Consts::DEBUG {
						if (self.acc_flags & AccessFlags::SUPER) != 0 {
							code.push_str("/* super */ ");
						}
						if (self.acc_flags & AccessFlags::ENUM) != 0 {
							code.push_str("/* enum */ ");
						}
					}
				}
			}
		}
		if self.is_synthetic() && show_hidden {
			code.push_str("/* synthetic */ ");
		}
		code
	}

	pub fn visibility_name(&self) -> Result<JStr, JadxError> {
		if self.is_package_private() {
			return Ok(JStr::from("package-private"));
		}
		if self.is_public() {
			return Ok(JStr::from("public"));
		}
		if self.is_private() {
			return Ok(JStr::from("private"));
		}
		if self.is_protected() {
			return Ok(JStr::from("protected"));
		}
		Err(JadxError::runtime(format!("Unknown visibility flags: {}", self.get_visibility())))
	}

	pub fn raw_value(&self) -> i32 {
		self.acc_flags
	}
}

impl fmt::Display for AccessInfo {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		// Integer.toHexString: unsigned two's-complement hex, lowercase, no padding
		write!(
			f,
			"AccessInfo: {} 0x{:x} ({})",
			self.r#type,
			self.acc_flags as u32,
			self.make_string_native(true)
		)
	}
}
