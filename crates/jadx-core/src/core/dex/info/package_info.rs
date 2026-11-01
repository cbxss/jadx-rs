// Ported from jadx-core/src/main/java/jadx/core/dex/info/PackageInfo.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::Shared;
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java reference handle; cloning preserves identity (PORTING.md, identity and equality).
#[derive(Debug, Clone)]
pub struct PackageInfo(Shared<PackageInfoData>);

#[derive(Debug)]
struct PackageInfoData {
	// OWNERSHIP.tsv: Option<PackageInfo>; PackageInfo itself is the Shared-backed handle.
	parent_pkg: Option<PackageInfo>,
	full_name: JStr,
	name: JStr,
}

// JAVA: static synchronized (PackageInfo.class) — dropped, single-threaded
pub fn from_full_pkg(root: &mut RootNode, full_pkg: &JStr) -> PackageInfo {
	let exist_pkg = root.get_info_storage().get_pkg(full_pkg).cloned();
	if let Some(exist_pkg) = exist_pkg {
		return exist_pkg;
	}
	let new_pkg: PackageInfo;
	let last_dot = full_pkg.last_index_of_char('.' as u16);
	if last_dot == -1 {
		// unknown root pkg
		new_pkg = PackageInfo::new(full_pkg.clone(), None, full_pkg.clone());
	} else {
		let parent_pkg = from_full_pkg(root, &full_pkg.substring(0, last_dot));
		new_pkg = PackageInfo::new(
			full_pkg.clone(),
			Some(parent_pkg),
			full_pkg.substring_from(last_dot.wrapping_add(1)),
		);
	}
	root.get_info_storage_mut().put_pkg(new_pkg.clone());
	new_pkg
}

// JAVA: static synchronized (PackageInfo.class) — dropped, single-threaded
pub fn from_short_name(root: &mut RootNode, parent: Option<&PackageInfo>, short_name: &JStr) -> PackageInfo {
	let full_pkg: JStr = match parent {
		None => short_name.clone(),
		Some(parent) => {
			let mut sb = JStrBuilder::new();
			sb.append(&parent.get_full_name());
			sb.append_char('.' as u16);
			sb.append(short_name);
			sb.build()
		}
	};
	let exist_pkg = root.get_info_storage().get_pkg(&full_pkg).cloned();
	if let Some(exist_pkg) = exist_pkg {
		return exist_pkg;
	}
	let new_pkg = PackageInfo::new(full_pkg, parent.cloned(), short_name.clone());
	root.get_info_storage_mut().put_pkg(new_pkg.clone());
	new_pkg
}

impl PackageInfo {
	fn new(full_name: JStr, parent_pkg: Option<PackageInfo>, name: JStr) -> PackageInfo {
		PackageInfo(Shared::new(PackageInfoData {
			full_name,
			parent_pkg,
			name,
		}))
	}

	pub fn is_root(&self) -> bool {
		self.0.get().parent_pkg.is_none()
	}

	pub fn is_default_pkg(&self) -> bool {
		self.0.get().full_name.is_empty()
	}

	pub fn get_full_name(&self) -> JStr {
		self.0.get().full_name.clone()
	}

	pub fn get_parent_pkg(&self) -> Option<PackageInfo> {
		self.0.get().parent_pkg.clone()
	}

	pub fn get_name(&self) -> JStr {
		self.0.get().name.clone()
	}
}

/// Java `equals`: identity short-circuit, then `Objects.equals(fullName, o.getFullName())`.
impl PartialEq for PackageInfo {
	fn eq(&self, o: &PackageInfo) -> bool {
		if self.ptr_eq(o) {
			return true;
		}
		let full_name = self.0.get().full_name.clone();
		full_name == o.get_full_name()
	}
}

impl Eq for PackageInfo {}

/// Java `hashCode`: `fullName.hashCode()`.
impl JavaHash for PackageInfo {
	fn java_hash(&self) -> i32 {
		self.0.get().full_name.java_hash()
	}
}

impl PackageInfo {
	pub fn to_jstring(&self) -> JStr {
		self.0.get().full_name.clone()
	}
}

impl std::fmt::Display for PackageInfo {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.to_jstring(), f)
	}
}

impl PackageInfo {
	/// Java reference comparison (`==`), separate from full-name-based `equals`.
	pub fn ptr_eq(&self, other: &PackageInfo) -> bool {
		self.0.ptr_eq(&other.0)
	}
}
