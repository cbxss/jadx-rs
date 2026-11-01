// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/VarName.java

use crate::java::jstr::JStr;

/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override),
/// so no `PartialEq`/`JavaHash` is derived; Java `==` on a shared instance would use
/// `ir::Shared<VarName>::ptr_eq` at the holder.
#[derive(Default)]
pub struct VarName {
	/// OWNERSHIP.tsv: `Option<JStr>` (default null, not set in every constructor).
	name: Option<JStr>,
}

impl VarName {
	/// Java implicit default constructor: `name` starts as null.
	pub fn new() -> VarName {
		VarName { name: None }
	}

	pub fn get_name(&self) -> Option<JStr> {
		self.name.clone()
	}

	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `toString()` returns the `name` field as-is, which may be null; kept as
	/// `Option<JStr>` so the null result is not replaced by a guessed text.
	pub fn to_jstring(&self) -> Option<JStr> {
		self.name.clone()
	}
}
