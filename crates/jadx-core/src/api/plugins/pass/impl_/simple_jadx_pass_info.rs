// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/impl/SimpleJadxPassInfo.java

use crate::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use crate::java::JStr;

/// Java `public class SimpleJadxPassInfo implements JadxPassInfo`.
/// Value class (TYPES.tsv: `value`, `identity` equality): no `PartialEq` is declared.
pub struct SimpleJadxPassInfo {
	name: JStr,
	desc: JStr,
}

impl SimpleJadxPassInfo {
	/// Java `public SimpleJadxPassInfo(String name)`: `this(name, name)`.
	pub fn new_string(name: JStr) -> SimpleJadxPassInfo {
		SimpleJadxPassInfo::new_string_string(name.clone(), name)
	}

	/// Java `public SimpleJadxPassInfo(String name, String desc)`.
	pub fn new_string_string(name: JStr, desc: JStr) -> SimpleJadxPassInfo {
		SimpleJadxPassInfo { name, desc }
	}
}

impl JadxPassInfo for SimpleJadxPassInfo {
	/// Java `public String getName()`.
	fn get_name(&self) -> JStr {
		self.name.clone()
	}

	/// Java `public String getDescription()`.
	fn get_description(&self) -> JStr {
		self.desc.clone()
	}

	/// Java `public List<String> runAfter()`: `Collections.emptyList()`.
	fn run_after(&self) -> &[JStr] {
		&[]
	}

	/// Java `public List<String> runBefore()`: `Collections.emptyList()`.
	fn run_before(&self) -> &[JStr] {
		&[]
	}
}
