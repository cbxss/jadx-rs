// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/AccessFlags.java

use jadx_java::java::jstr::{JStr, JStrBuilder};

use crate::api::plugins::input::data::access_flags_scope::AccessFlagsScope;

// Java `public class AccessFlags`: only static members, never instantiated by jadx, so
// every member is a module-level item.

pub const PUBLIC: i32 = 0x1;
pub const PRIVATE: i32 = 0x2;
pub const PROTECTED: i32 = 0x4;
pub const STATIC: i32 = 0x8;
pub const FINAL: i32 = 0x10;
pub const SYNCHRONIZED: i32 = 0x20;
pub const SUPER: i32 = 0x20;
pub const VOLATILE: i32 = 0x40;
pub const BRIDGE: i32 = 0x40;
pub const TRANSIENT: i32 = 0x80;
pub const VARARGS: i32 = 0x80;
pub const NATIVE: i32 = 0x100;
pub const INTERFACE: i32 = 0x200;
pub const ABSTRACT: i32 = 0x400;
pub const STRICT: i32 = 0x800;
pub const SYNTHETIC: i32 = 0x1000;
pub const ANNOTATION: i32 = 0x2000;
pub const ENUM: i32 = 0x4000;
pub const MODULE: i32 = 0x8000;
pub const CONSTRUCTOR: i32 = 0x10000;
pub const DECLARED_SYNCHRONIZED: i32 = 0x20000;
pub const DATA: i32 = 0x40000;

/// Java `public static boolean hasFlag(int flags, int flagValue)`.
pub fn has_flag(flags: i32, flag_value: i32) -> bool {
	(flags & flag_value) != 0
}

/// Java `public static String format(int flags, AccessFlagsScope scope)`.
pub fn format(flags: i32, scope: AccessFlagsScope) -> JStr {
	let mut code = JStrBuilder::new();
	if has_flag(flags, PUBLIC) {
		code.append_str("public ");
	}
	if has_flag(flags, PRIVATE) {
		code.append_str("private ");
	}
	if has_flag(flags, PROTECTED) {
		code.append_str("protected ");
	}
	if has_flag(flags, STATIC) {
		code.append_str("static ");
	}
	if has_flag(flags, FINAL) {
		code.append_str("final ");
	}
	if has_flag(flags, ABSTRACT) {
		code.append_str("abstract ");
	}
	if has_flag(flags, NATIVE) {
		code.append_str("native ");
	}
	match scope {
		AccessFlagsScope::METHOD => {
			if has_flag(flags, SYNCHRONIZED) {
				code.append_str("synchronized ");
			}
			if has_flag(flags, BRIDGE) {
				code.append_str("bridge ");
			}
			if has_flag(flags, VARARGS) {
				code.append_str("varargs ");
			}
		}

		AccessFlagsScope::FIELD => {
			if has_flag(flags, VOLATILE) {
				code.append_str("volatile ");
			}
			if has_flag(flags, TRANSIENT) {
				code.append_str("transient ");
			}
		}

		AccessFlagsScope::CLASS => {
			if has_flag(flags, MODULE) {
				code.append_str("module ");
			}
			if has_flag(flags, STRICT) {
				code.append_str("strict ");
			}
			if has_flag(flags, SUPER) {
				code.append_str("super ");
			}
			if has_flag(flags, ENUM) {
				code.append_str("enum ");
			}
			if has_flag(flags, DATA) {
				code.append_str("data ");
			}
		}
	}
	if has_flag(flags, SYNTHETIC) {
		code.append_str("synthetic ");
	}
	code.build()
}
