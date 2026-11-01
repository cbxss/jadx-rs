// Ported from jadx-core/src/main/java/jadx/core/dex/info/ClassAliasInfo.java

use crate::core::utils::string_utils;
use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::{JStr, JStrBuilder};
use crate::jthrow;

/// Value class; Java equality is identity (TYPES.tsv), so no `PartialEq` is derived.
#[derive(Debug, Clone)]
pub struct ClassAliasInfo {
	short_name: JStr,
	pkg: Option<JStr>,
	full_name: Option<JStr>,
}

impl ClassAliasInfo {
	pub(crate) fn new(pkg: Option<JStr>, short_name: Option<JStr>) -> ClassAliasInfo {
		if string_utils::is_empty(short_name.as_ref()) {
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Class alias can't be empty");
		}
		ClassAliasInfo { pkg, short_name: short_name.unwrap(), full_name: None }
	}

	pub fn get_pkg(&self) -> Option<&JStr> {
		self.pkg.as_ref()
	}

	pub fn get_short_name(&self) -> &JStr {
		&self.short_name
	}

	pub fn get_full_name(&self) -> Option<&JStr> {
		self.full_name.as_ref()
	}

	pub fn set_full_name(&mut self, full_name: Option<JStr>) {
		self.full_name = full_name;
	}

	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Alias{");
		sb.append(&self.short_name);
		sb.append_str(", pkg=");
		match &self.pkg {
			Some(p) => sb.append(p),
			None => sb.append_str("null"),
		};
		sb.append_str(", fullName=");
		match &self.full_name {
			Some(f) => sb.append(f),
			None => sb.append_str("null"),
		};
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl std::fmt::Display for ClassAliasInfo {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.to_jstring(), f)
	}
}
