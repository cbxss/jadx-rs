// Ported from jadx-core/src/main/java/jadx/core/deobf/DeobfAliasProvider.java

use crate::api::deobf::i_alias_provider::IAliasProvider;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::string_utils;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};
use crate::java::fmt::int_to_hex_string;
use crate::java::{JStr, JStrBuilder};

/// Java `public class DeobfAliasProvider implements IAliasProvider`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Java has only the implicit no-arg constructor,
/// so it is `new` (fields start at Java's defaults: all `0`).
#[derive(Debug, Default)]
pub struct DeobfAliasProvider {
	/// Java `private int pkgIndex = 0;`
	pkg_index: i32,
	/// Java `private int clsIndex = 0;`
	cls_index: i32,
	/// Java `private int fldIndex = 0;`
	fld_index: i32,
	/// Java `private int mthIndex = 0;`
	mth_index: i32,

	/// Java `private int maxLength;`
	max_length: i32,
}

impl DeobfAliasProvider {
	/// Java implicit `public DeobfAliasProvider()`.
	pub fn new() -> DeobfAliasProvider {
		DeobfAliasProvider { pkg_index: 0, cls_index: 0, fld_index: 0, mth_index: 0, max_length: 0 }
	}

	/// Java `private String prepareNamePart(String name)`.
	fn prepare_name_part(&self, name: &JStr) -> JStr {
		if (name.len_utf16() as i32) > self.max_length {
			// JAVA: 'x' + Integer.toHexString(name.hashCode())
			let mut sb = JStrBuilder::new();
			sb.append_char(b'x' as u16);
			sb.append_str(&int_to_hex_string(name.java_hash()));
			return sb.build();
		}
		name_mapper::remove_invalid_chars_middle(name)
	}

	/// Java `private String makeClsPrefix(ClassNode cls)`.
	///
	/// Generate a prefix for a class name that bases on certain class properties, certain
	/// extended superclasses or implemented interfaces.
	fn make_cls_prefix(&self, root: &mut RootNode, cls: ClassId) -> JStr {
		if ClassNode::is_enum(root, cls) {
			return JStr::from("Enum");
		}
		let mut result = JStrBuilder::new();
		if ClassNode::get_access_flags(root, cls).is_interface() {
			result.append_str("Interface");
		} else if ClassNode::get_access_flags(root, cls).is_abstract() {
			result.append_str("Abstract");
		}
		result.append(&get_base_name(root, cls));
		result.build()
	}
}

impl IAliasProvider for DeobfAliasProvider {
	/// Java `public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) {
		self.max_length = root.get_args().get_deobfuscation_max_length();
	}

	/// Java `public void initIndexes(int pkg, int cls, int fld, int mth)`.
	fn init_indexes(&mut self, pkg: i32, cls: i32, fld: i32, mth: i32) {
		self.pkg_index = pkg;
		self.cls_index = cls;
		self.fld_index = fld;
		self.mth_index = mth;
	}

	/// Java `public String forPackage(PackageNode pkg)`.
	fn for_package(&mut self, root: &RootNode, pkg: PackageId) -> Option<JStr> {
		// JAVA: String.format("p%03d%s", pkgIndex++, prepareNamePart(pkg.getPkgInfo().getName()))
		let index = self.pkg_index;
		self.pkg_index = index.wrapping_add(1);
		let name_part = self.prepare_name_part(&root.arenas.packages[pkg].get_pkg_info().get_name());
		let mut sb = JStrBuilder::new();
		sb.append_str(&format!("p{:03}", index));
		sb.append(&name_part);
		Some(sb.build())
	}

	/// Java `public String forClass(ClassNode cls)`.
	fn for_class(&mut self, root: &mut RootNode, cls: ClassId) -> Option<JStr> {
		// `&mut RootNode`: getBaseName -> RootNode.resolveClass(ArgType) may intern a ClassInfo
		let prefix = self.make_cls_prefix(root, cls);
		// JAVA: String.format("%sC%04d%s", prefix, clsIndex++, prepareNamePart(cls.getName()))
		let index = self.cls_index;
		self.cls_index = index.wrapping_add(1);
		let name_part = self.prepare_name_part(&ClassNode::get_name(root, cls));
		let mut sb = JStrBuilder::new();
		sb.append(&prefix);
		sb.append_str(&format!("C{:04}", index));
		sb.append(&name_part);
		Some(sb.build())
	}

	/// Java `public String forField(FieldNode fld)`.
	fn for_field(&mut self, root: &RootNode, fld: FieldId) -> Option<JStr> {
		// JAVA: String.format("f%d%s", fldIndex++, prepareNamePart(fld.getName()))
		let index = self.fld_index;
		self.fld_index = index.wrapping_add(1);
		let name_part = self.prepare_name_part(&FieldNode::get_name(root, fld));
		let mut sb = JStrBuilder::new();
		sb.append_str(&format!("f{}", index));
		sb.append(&name_part);
		Some(sb.build())
	}

	/// Java `public String forMethod(MethodNode mth)`.
	fn for_method(&mut self, root: &RootNode, mth: MethodId) -> Option<JStr> {
		let prefix: &str =
			if root.arenas.methods[mth].contains_i_jadx_attr_type(&a_type::METHOD_OVERRIDE) { "mo" } else { "m" };
		// JAVA: String.format("%s%d%s", prefix, mthIndex++, prepareNamePart(mth.getName()))
		let index = self.mth_index;
		self.mth_index = index.wrapping_add(1);
		let name_part = self.prepare_name_part(&MethodNode::get_name(root, mth));
		let mut sb = JStrBuilder::new();
		sb.append_str(prefix);
		sb.append_str(&format!("{}", index));
		sb.append(&name_part);
		Some(sb.build())
	}
}

/// Java `private static String getBaseName(ClassNode cls)`.
///
/// Process current class and all super classes to get meaningful parent name
fn get_base_name(root: &mut RootNode, cls: ClassId) -> JStr {
	let mut current_cls: Option<ClassId> = Some(cls);
	while let Some(current) = current_cls {
		let super_cls: Option<ArgType> = ClassNode::get_super_class(root, current);
		if let Some(super_cls) = &super_cls {
			let super_cls_name: JStr = super_cls.get_object();
			if super_cls_name.starts_with(&JStr::from("android.app.")) // e.g. Activity or Fragment
				|| super_cls_name.starts_with(&JStr::from("android.os.")) // e.g. AsyncTask
			{
				return get_cls_name(&super_cls_name);
			}
		}
		// JAVA: iterates `cls.getInterfaces()` (the original class, not `currentCls`), kept as is
		for interface_type in ClassNode::get_interfaces(root, cls).iter() {
			let name: JStr = interface_type.get_object();
			if name == "java.lang.Runnable" {
				return JStr::from("Runnable");
			}
			if name.starts_with(&JStr::from("java.util.concurrent.")) // e.g. Callable
				|| name.starts_with(&JStr::from("android.view.")) // e.g. View.OnClickListener
				|| name.starts_with(&JStr::from("android.content.")) // e.g. DialogInterface.OnClickListener
			{
				return get_cls_name(&name);
			}
		}
		let Some(super_cls) = super_cls else {
			break;
		};
		// JAVA: cls.root().resolveClass(superCls)
		current_cls = root.resolve_class_arg_type(&super_cls);
	}
	JStr::from("")
}

/// Java `private static String getClsName(String name)`.
fn get_cls_name(name: &JStr) -> JStr {
	let pgk_end = name.last_index_of_char(b'.' as u16);
	let cls_name = name.substring_from(pgk_end.wrapping_add(1));
	string_utils::remove_char(&cls_name, b'$' as u16)
}
