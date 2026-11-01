// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/types/JadxPassType.java

use crate::java::{JStr, JavaHash};

/// Java `public class JadxPassType`: a pass type identified by its class name.
/// Value class; Java `equals`/`hashCode` are over `cls` only (TYPES.tsv `java`), so the derived
/// `PartialEq`/`Eq` compare `cls` content (Java `String.equals`) and `JavaHash` is `String.hashCode`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JadxPassType {
	cls: JStr,
}

impl JadxPassType {
	pub fn new(cls_name: JStr) -> JadxPassType {
		JadxPassType { cls: cls_name }
	}

	/// Java `hashCode()`: `cls.hashCode()`.
	pub fn java_hash(&self) -> i32 {
		self.cls.java_hash()
	}

	/// Java `toString()`: `cls`.
	pub fn to_jstring(&self) -> JStr {
		self.cls.clone()
	}
}

impl JavaHash for JadxPassType {
	fn java_hash(&self) -> i32 {
		JadxPassType::java_hash(self)
	}
}

crate::java_to_string_no_cx!(JadxPassType);
