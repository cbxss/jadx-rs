// Ported from jadx-core/src/main/java/jadx/core/dex/info/AccessInfo.java

use std::fmt;

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::core::consts;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::fmt::int_to_hex_string;
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::util::JavaEnum;

pub const VISIBILITY_FLAGS: i32 = access_flags::PUBLIC | access_flags::PROTECTED | access_flags::PRIVATE;

/// TYPES.tsv: scope `value`, equality `identity`.
///
/// PORTING.md 31 a M5: stored by value (8 bytes) instead of behind a `Shared` handle (48 bytes
/// with its header). Java's `AccessInfo` is immutable (both fields final, no setter; `add`,
/// `remove`, `changeVisibility` and `getVisibility` return `this` or a new object), so a copy
/// can never observe a mutation through another reference. The only place Java observes its
/// reference identity is `FixAccessModifiers.changeVisibility` (`newAccFlags != accessFlags`),
/// which is answered with Java's own condition for `changeVisibility` returning `this`
/// (`change_visibility_returns_this`). No `equals`/`hashCode`, identity hash or map key uses it.
#[derive(Clone)]
pub struct AccessInfo(AccessInfoData);

#[derive(Clone)]
struct AccessInfoData {
	/// OWNERSHIP.tsv: `i32`, final.
	acc_flags: i32,
	// JAVA: AFType is declared here; Rust enums must be outside the field list (below).
	/// OWNERSHIP.tsv: `AFType`, final.
	type_: AFType,
}

/// Java nested enum, hoisted immediately after the fields because Rust cannot nest it there.
/// TYPES.tsv: `jadx.core.dex.info.AccessInfo.AFType`, enum, equality `enum(identity-hash)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AFType {
	CLASS,
	FIELD,
	METHOD,
}

impl AFType {
	/// `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			AFType::CLASS => "CLASS",
			AFType::FIELD => "FIELD",
			AFType::METHOD => "METHOD",
		}
	}

	/// `Enum.toString()` (= `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

impl JavaEnum for AFType {
	const VALUES: &'static [Self] = &[AFType::CLASS, AFType::FIELD, AFType::METHOD];

	fn ordinal(self) -> usize {
		match self {
			AFType::CLASS => 0,
			AFType::FIELD => 1,
			AFType::METHOD => 2,
		}
	}
}

impl fmt::Display for AFType {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}

impl AccessInfo {
	pub fn new(access_flags: i32, type_: AFType) -> AccessInfo {
		AccessInfo(AccessInfoData { acc_flags: access_flags, type_ })
	}

	// JAVA: @MagicConstant(valuesFromClass = AccessFlags.class)
	pub fn contains_flag(&self, flag: i32) -> bool {
		(self.raw_value() & flag) != 0
	}

	// JAVA: @MagicConstant(valuesFromClass = AccessFlags.class)
	pub fn contains_flags(&self, flags: &[i32]) -> bool {
		for &flag in flags {
			if (self.raw_value() & flag) == 0 {
				return false;
			}
		}
		true
	}

	pub fn remove(&self, flag: i32) -> AccessInfo {
		if self.contains_flag(flag) {
			return AccessInfo::new(self.raw_value() & !flag, self.get_type());
		}
		self.clone()
	}

	pub fn add(&self, flag: i32) -> AccessInfo {
		if !self.contains_flag(flag) {
			return AccessInfo::new(self.raw_value() | flag, self.get_type());
		}
		self.clone()
	}

	pub fn change_visibility(&self, flag: i32) -> AccessInfo {
		let current_vis_flags = self.raw_value() & VISIBILITY_FLAGS;
		if current_vis_flags == flag {
			return self.clone();
		}
		let unset_all_vis_flags = self.raw_value() & !VISIBILITY_FLAGS;
		AccessInfo::new(unset_all_vis_flags | flag, self.get_type())
	}

	pub fn get_visibility(&self) -> AccessInfo {
		AccessInfo::new(self.raw_value() & VISIBILITY_FLAGS, self.get_type())
	}

	pub fn is_visibility_weaker_than(&self, other_acc_info: &AccessInfo) -> bool {
		let this_vis = self.raw_value() & VISIBILITY_FLAGS;
		let other_vis = other_acc_info.raw_value() & VISIBILITY_FLAGS;
		if this_vis == other_vis {
			return false;
		}
		ordered_visibility(this_vis) < ordered_visibility(other_vis)
	}
}

/// Java `private static int orderedVisibility(int flag)`.
fn ordered_visibility(flag: i32) -> i32 {
	match flag {
		access_flags::PRIVATE => 1,
		0 => 2, // package-private
		access_flags::PROTECTED => 3,
		access_flags::PUBLIC => 4,
		_ => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unexpected visibility flag: ");
			msg.append_str(&flag.to_string());
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()))
		}
	}
}

impl AccessInfo {
	pub fn is_public(&self) -> bool {
		(self.raw_value() & access_flags::PUBLIC) != 0
	}

	pub fn is_protected(&self) -> bool {
		(self.raw_value() & access_flags::PROTECTED) != 0
	}

	pub fn is_private(&self) -> bool {
		(self.raw_value() & access_flags::PRIVATE) != 0
	}

	pub fn is_package_private(&self) -> bool {
		(self.raw_value() & VISIBILITY_FLAGS) == 0
	}

	pub fn is_abstract(&self) -> bool {
		(self.raw_value() & access_flags::ABSTRACT) != 0
	}

	pub fn is_interface(&self) -> bool {
		(self.raw_value() & access_flags::INTERFACE) != 0
	}

	pub fn is_annotation(&self) -> bool {
		(self.raw_value() & access_flags::ANNOTATION) != 0
	}

	pub fn is_native(&self) -> bool {
		(self.raw_value() & access_flags::NATIVE) != 0
	}

	pub fn is_static(&self) -> bool {
		(self.raw_value() & access_flags::STATIC) != 0
	}

	pub fn is_final(&self) -> bool {
		(self.raw_value() & access_flags::FINAL) != 0
	}

	pub fn is_constructor(&self) -> bool {
		(self.raw_value() & access_flags::CONSTRUCTOR) != 0
	}

	pub fn is_enum(&self) -> bool {
		(self.raw_value() & access_flags::ENUM) != 0
	}

	pub fn is_synthetic(&self) -> bool {
		(self.raw_value() & access_flags::SYNTHETIC) != 0
	}

	pub fn is_bridge(&self) -> bool {
		(self.raw_value() & access_flags::BRIDGE) != 0
	}

	pub fn is_var_args(&self) -> bool {
		(self.raw_value() & access_flags::VARARGS) != 0
	}

	pub fn is_synchronized(&self) -> bool {
		(self.raw_value() & (access_flags::SYNCHRONIZED | access_flags::DECLARED_SYNCHRONIZED)) != 0
	}

	pub fn is_transient(&self) -> bool {
		(self.raw_value() & access_flags::TRANSIENT) != 0
	}

	pub fn is_volatile(&self) -> bool {
		(self.raw_value() & access_flags::VOLATILE) != 0
	}

	pub fn is_module_info(&self) -> bool {
		(self.raw_value() & access_flags::MODULE) != 0
	}

	pub fn is_data(&self) -> bool {
		(self.raw_value() & access_flags::DATA) != 0
	}

	pub fn get_type(&self) -> AFType {
		self.0.type_
	}

	pub fn make_string(&self, show_hidden: bool) -> JStr {
		let mut code = JStrBuilder::new();
		if self.is_public() {
			code.append_str("public ");
		}
		if self.is_private() {
			code.append_str("private ");
		}
		if self.is_protected() {
			code.append_str("protected ");
		}
		if self.is_static() {
			code.append_str("static ");
		}
		if self.is_final() {
			code.append_str("final ");
		}
		if self.is_abstract() {
			code.append_str("abstract ");
		}
		if self.is_native() {
			code.append_str("native ");
		}
		match self.get_type() {
			AFType::METHOD => {
				if self.is_synchronized() {
					code.append_str("synchronized ");
				}
				if show_hidden {
					if self.is_bridge() {
						code.append_str("/* bridge */ ");
					}
					if consts::DEBUG && self.is_var_args() {
						code.append_str("/* varargs */ ");
					}
				}
			}

			AFType::FIELD => {
				if self.is_volatile() {
					code.append_str("volatile ");
				}
				if self.is_transient() {
					code.append_str("transient ");
				}
			}

			AFType::CLASS => {
				if (self.raw_value() & access_flags::STRICT) != 0 {
					code.append_str("strict ");
				}
				if show_hidden {
					if self.is_data() {
						code.append_str("/* data */ ");
					}
					if self.is_module_info() {
						code.append_str("/* module-info */ ");
					}
					if consts::DEBUG {
						if (self.raw_value() & access_flags::SUPER) != 0 {
							code.append_str("/* super */ ");
						}
						if (self.raw_value() & access_flags::ENUM) != 0 {
							code.append_str("/* enum */ ");
						}
					}
				}
			}
		}
		if self.is_synthetic() && show_hidden {
			code.append_str("/* synthetic */ ");
		}
		code.build()
	}

	pub fn visibility_name(&self) -> JStr {
		if self.is_package_private() {
			return JStr::from("package-private");
		}
		if self.is_public() {
			return JStr::from("public");
		}
		if self.is_private() {
			return JStr::from("private");
		}
		if self.is_protected() {
			return JStr::from("protected");
		}
		let mut msg = JStrBuilder::new();
		msg.append_str("Unknown visibility flags: ");
		msg.append(&self.get_visibility().to_jstring());
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()))
	}

	pub fn raw_value(&self) -> i32 {
		self.0.acc_flags
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut s = JStrBuilder::new();
		s.append_str("AccessInfo: ");
		s.append(&self.get_type().to_jstring());
		s.append_str(" 0x");
		s.append_str(&int_to_hex_string(self.raw_value()));
		s.append_str(" (");
		s.append(&self.make_string(true));
		s.append_char(b')' as u16);
		s.build()
	}
}

impl fmt::Display for AccessInfo {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}

impl AccessInfo {
	/// PORTING.md 31 a M5: Java `changeVisibility(flag) == this` (reference identity of the
	/// result), i.e. the early `return this` branch of `changeVisibility`: the current visibility
	/// bits already equal `flag`. Every other branch returns a new object.
	pub fn change_visibility_returns_this(&self, flag: i32) -> bool {
		(self.raw_value() & VISIBILITY_FLAGS) == flag
	}
}
