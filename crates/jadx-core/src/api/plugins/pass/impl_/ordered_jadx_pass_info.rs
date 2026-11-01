// Ported from jadx-core/src/main/java/jadx/api/plugins/pass/impl/OrderedJadxPassInfo.java

use crate::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use crate::java::{JStr, JStrBuilder};

/// Java `public class OrderedJadxPassInfo implements JadxPassInfo`.
///
/// `name`/`desc` are `final` `String`s (`JStr`). `runAfter`/`runBefore` are `final List<String>`
/// (`Vec<JStr>` per OWNERSHIP.tsv): the 4-argument constructor takes ownership of the caller's
/// lists, and `after`/`before` push onto them.
///
/// Value class with identity equality (TYPES.tsv): no `PartialEq` is derived.
pub struct OrderedJadxPassInfo {
	name: JStr,
	desc: JStr,
	run_after: Vec<JStr>,
	run_before: Vec<JStr>,
}

impl OrderedJadxPassInfo {
	/// Java `public OrderedJadxPassInfo(String name, String desc)`:
	/// `this(name, desc, new ArrayList<>(), new ArrayList<>())`.
	pub fn new_string_string(name: JStr, desc: JStr) -> OrderedJadxPassInfo {
		OrderedJadxPassInfo::new_string_string_list_list(name, desc, Vec::new(), Vec::new())
	}

	/// Java `public OrderedJadxPassInfo(String name, String desc, List<String> runAfter,
	/// List<String> runBefore)`.
	pub fn new_string_string_list_list(
		name: JStr,
		desc: JStr,
		run_after: Vec<JStr>,
		run_before: Vec<JStr>,
	) -> OrderedJadxPassInfo {
		OrderedJadxPassInfo { name, desc, run_after, run_before }
	}

	/// Java `public OrderedJadxPassInfo after(String pass)`: `runAfter.add(pass); return this;`.
	/// Mutates the receiver in place and returns it (`this`), so the receiver stays usable after
	/// the call; chained calls on a fresh temporary work for the rest of the expression.
	pub fn after(&mut self, pass: JStr) -> &mut OrderedJadxPassInfo {
		self.run_after.push(pass);
		self
	}

	/// Java `public OrderedJadxPassInfo before(String pass)`: `runBefore.add(pass); return this;`.
	pub fn before(&mut self, pass: JStr) -> &mut OrderedJadxPassInfo {
		self.run_before.push(pass);
		self
	}

	/// Java `public String toString()`:
	/// `"PassInfo{'" + name + '\'' + ", desc='" + desc + '\'' + ", runAfter=" + runAfter
	///  + ", runBefore=" + runBefore + '}'`.
	/// The list parts use `AbstractCollection.toString()` (see `list_to_jstring`).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("PassInfo{'");
		sb.append(&self.name);
		sb.append_char('\'' as u16);
		sb.append_str(", desc='");
		sb.append(&self.desc);
		sb.append_char('\'' as u16);
		sb.append_str(", runAfter=");
		sb.append(&list_to_jstring(&self.run_after));
		sb.append_str(", runBefore=");
		sb.append(&list_to_jstring(&self.run_before));
		sb.append_char('}' as u16);
		sb.build()
	}
}

/// Java `AbstractCollection.toString()` for a `List<String>`: `[]` when empty, otherwise
/// `[e1, e2, ...]` with each element's `String` text unquoted (elements are never null here).
fn list_to_jstring(list: &[JStr]) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char('[' as u16);
	for (i, e) in list.iter().enumerate() {
		if i > 0 {
			sb.append_str(", ");
		}
		sb.append(e);
	}
	sb.append_char(']' as u16);
	sb.build()
}

impl JadxPassInfo for OrderedJadxPassInfo {
	/// Java `public String getName()`.
	fn get_name(&self) -> JStr {
		self.name.clone()
	}

	/// Java `public String getDescription()`.
	fn get_description(&self) -> JStr {
		self.desc.clone()
	}

	/// Java `public List<String> runAfter()`: live view of the internal list.
	fn run_after(&self) -> &[JStr] {
		&self.run_after
	}

	/// Java `public List<String> runBefore()`: live view of the internal list.
	fn run_before(&self) -> &[JStr] {
		&self.run_before
	}
}

crate::java_to_string_no_cx!(OrderedJadxPassInfo);
