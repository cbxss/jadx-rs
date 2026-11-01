// Ported from jadx-core/src/main/java/jadx/core/xmlgen/XmlDeobf.java

use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::nodes::root_node::RootNode;
use crate::java::util::HashSet;
use crate::java::JStr;

// Java: `private XmlDeobf() {}` — utility class, no instances; static methods are free functions.

/// Java `@Nullable public static String deobfClassName(RootNode root, String potentialClassName, String packageName)`
pub fn deobf_class_name(root: &RootNode, potential_class_name: &JStr, package_name: Option<&JStr>) -> Option<JStr> {
	if potential_class_name.index_of_char('.' as u16) == -1 {
		return None;
	}
	let mut potential_class_name = potential_class_name.clone();
	if let Some(package_name) = package_name {
		if potential_class_name.starts_with(&JStr::from(".")) {
			potential_class_name = package_name.concat(&potential_class_name);
		}
	}
	let cls_type = arg_type::object(&potential_class_name);
	let class_info = match root.get_info_storage().get_cls(&cls_type) {
		Some(class_info) => class_info,
		None => {
			// unknown class reference
			return None;
		}
	};
	Some(ClassInfo::get_alias_full_name(root, class_info))
}

/// Java `public static boolean isDuplicatedAttr(String attrFullName, Set<String> attrCache)`
pub fn is_duplicated_attr(attr_full_name: &JStr, attr_cache: &mut HashSet<JStr>) -> bool {
	!attr_cache.add(attr_full_name.clone())
}
