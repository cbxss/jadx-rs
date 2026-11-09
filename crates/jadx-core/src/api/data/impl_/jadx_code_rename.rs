// Ported from jadx-core/src/main/java/jadx/api/data/impl/JadxCodeRename.java

use crate::api::data::i_code_rename::ICodeRename;
use crate::api::data::i_java_code_ref::IJavaCodeRef;
use crate::api::data::i_java_node_ref::IJavaNodeRef;
use crate::java::hash::JavaHash;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public class JadxCodeRename implements ICodeRename`.
///
/// `IJavaNodeRef` / `IJavaCodeRef` are open interfaces (traits) with an empty Rust column in
/// TYPES.tsv, so the fields own the trait object (`Box<dyn ..>`). `nodeRef` / `newName` are null
/// only after the no-arg (JSON) constructor (OWNERSHIP.tsv: default null), hence `Option`.
pub struct JadxCodeRename {
	node_ref: Option<Box<dyn IJavaNodeRef>>,
	/// OWNERSHIP.tsv: `Option<IJavaCodeRef>` (`@Nullable`).
	code_ref: Option<Box<dyn IJavaCodeRef>>,
	new_name: Option<JStr>,
}

impl JadxCodeRename {
	/// Java `JadxCodeRename(IJavaNodeRef nodeRef, String newName)`.
	pub fn new_i_java_node_ref_string(node_ref: Box<dyn IJavaNodeRef>, new_name: JStr) -> JadxCodeRename {
		JadxCodeRename::new_i_java_node_ref_i_java_code_ref_string(node_ref, None, new_name)
	}

	/// Java `JadxCodeRename(IJavaNodeRef nodeRef, @Nullable IJavaCodeRef codeRef, String newName)`.
	pub fn new_i_java_node_ref_i_java_code_ref_string(
		node_ref: Box<dyn IJavaNodeRef>,
		code_ref: Option<Box<dyn IJavaCodeRef>>,
		new_name: JStr,
	) -> JadxCodeRename {
		JadxCodeRename { node_ref: Some(node_ref), code_ref, new_name: Some(new_name) }
	}

	/// Java `JadxCodeRename()`: used in json serialization.
	pub fn new() -> JadxCodeRename {
		JadxCodeRename { node_ref: None, code_ref: None, new_name: None }
	}

	/// Java `getNodeRef()` (see `ICodeRename::get_node_ref`).
	pub fn get_node_ref(&self) -> &dyn IJavaNodeRef {
		// Java returns null here after the json ctor; callers then NPE on use.
		self.node_ref.as_deref().expect("NPE: JadxCodeRename.nodeRef is null")
	}

	/// Java `setNodeRef(IJavaNodeRef nodeRef)`.
	pub fn set_node_ref(&mut self, node_ref: Box<dyn IJavaNodeRef>) {
		self.node_ref = Some(node_ref);
	}

	/// Java `getCodeRef()` (field is `@Nullable`).
	pub fn get_code_ref(&self) -> Option<&dyn IJavaCodeRef> {
		self.code_ref.as_deref()
	}

	/// Java `setCodeRef(IJavaCodeRef codeRef)`: stores into the `@Nullable` field.
	pub fn set_code_ref(&mut self, code_ref: Option<Box<dyn IJavaCodeRef>>) {
		self.code_ref = code_ref;
	}

	/// Java `getNewName()`: null after the json ctor (see `ICodeRename::get_new_name`).
	pub fn get_new_name(&self) -> Option<JStr> {
		self.new_name.clone()
	}

	/// Java `setNewName(String newName)`.
	pub fn set_new_name(&mut self, new_name: JStr) {
		self.new_name = Some(new_name);
	}

	/// Java `compareTo(@NotNull ICodeRename other)`.
	pub fn compare_to(&self, other: &dyn ICodeRename) -> i32 {
		let cmp_node_ref = self.get_node_ref().compare_to(other.get_node_ref());
		if cmp_node_ref != 0 {
			return cmp_node_ref;
		}
		if let (Some(this_code_ref), Some(other_code_ref)) = (self.get_code_ref(), other.get_code_ref()) {
			return this_code_ref.compare_to(other_code_ref);
		}
		// Java `this.getNewName().compareTo(other.getNewName())`: NPE if either is null.
		let this_new_name = self.get_new_name().expect("NPE: JadxCodeRename.getNewName() is null");
		let other_new_name = other.get_new_name().expect("NPE: String.compareTo(null)");
		string_compare_to(&this_new_name, &other_new_name)
	}

	/// Java `equals(Object o)`: callers compare against other `ICodeRename`s.
	pub fn java_equals(&self, o: &dyn ICodeRename) -> bool {
		if std::ptr::eq(self as *const JadxCodeRename as *const (), o as *const dyn ICodeRename as *const ()) {
			return true;
		}
		// JAVA: `!(o instanceof ICodeRename)` unreachable — parameter is typed `&dyn ICodeRename`
		let other = o;
		self.get_node_ref().java_equals(other.get_node_ref())
			&& objects_equals_code_ref(self.get_code_ref(), other.get_code_ref())
	}
}

/// Java `Objects.equals(a, b)` on `IJavaCodeRef`: `(a == b) || (a != null && a.equals(b))`.
fn objects_equals_code_ref(a: Option<&dyn IJavaCodeRef>, b: Option<&dyn IJavaCodeRef>) -> bool {
	match (a, b) {
		(None, None) => true,
		(None, Some(_)) => false,
		// `a.equals(null)`: false by the `equals` contract (JadxCodeRef: `instanceof` fails).
		(Some(_), None) => false,
		(Some(a), Some(b)) => {
			std::ptr::eq(a as *const dyn IJavaCodeRef as *const (), b as *const dyn IJavaCodeRef as *const ())
				|| a.java_equals(b)
		}
	}
}

/// Java `String.compareTo(String)` with its exact int result: difference of the first differing
/// UTF-16 code units, else difference of lengths.
fn string_compare_to(a: &JStr, b: &JStr) -> i32 {
	// PORTING.md §32 D5: read through the unit view (no widened copy).
	let (x, y) = (a.units(), b.units());
	let lim = x.len().min(y.len());
	for k in 0..lim {
		if x.at(k) != y.at(k) {
			return x.at(k) as i32 - y.at(k) as i32;
		}
	}
	(x.len() as i32).wrapping_sub(y.len() as i32)
}

impl PartialEq for JadxCodeRename {
	fn eq(&self, other: &Self) -> bool {
		self.java_equals(other)
	}
}

impl Eq for JadxCodeRename {}

impl JavaHash for JadxCodeRename {
	/// Java `hashCode()`: `31 * getNodeRef().hashCode() + Objects.hashCode(getCodeRef())`.
	fn java_hash(&self) -> i32 {
		let node_ref_hash = self.get_node_ref().java_hash();
		let code_ref_hash = match self.get_code_ref() {
			None => 0,
			Some(c) => c.java_hash(),
		};
		31i32.wrapping_mul(node_ref_hash).wrapping_add(code_ref_hash)
	}
}

impl JadxCodeRename {
	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("JadxCodeRename{");
		match &self.node_ref {
			None => {
				sb.append_str("null");
			}
			Some(n) => {
				sb.append(&n.to_jstring());
			}
		}
		sb.append_str(", codeRef=");
		match &self.code_ref {
			None => {
				sb.append_str("null");
			}
			Some(c) => {
				sb.append(&c.to_jstring());
			}
		}
		sb.append_str(", newName='");
		match &self.new_name {
			None => {
				sb.append_str("null");
			}
			Some(n) => {
				sb.append(n);
			}
		}
		sb.append_char(b'\'' as u16);
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

crate::java_to_string_no_cx!(JadxCodeRename);

impl ICodeRename for JadxCodeRename {
	fn get_node_ref(&self) -> &dyn IJavaNodeRef {
		JadxCodeRename::get_node_ref(self)
	}

	fn get_code_ref(&self) -> Option<&dyn IJavaCodeRef> {
		JadxCodeRename::get_code_ref(self)
	}

	fn get_new_name(&self) -> Option<JStr> {
		JadxCodeRename::get_new_name(self)
	}

	fn compare_to(&self, other: &dyn ICodeRename) -> i32 {
		JadxCodeRename::compare_to(self, other)
	}
}
