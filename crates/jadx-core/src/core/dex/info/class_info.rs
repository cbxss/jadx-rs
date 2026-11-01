// Ported from jadx-core/src/main/java/jadx/core/dex/info/ClassInfo.java

use std::cmp::Ordering;

use crate::core::dex::info::class_alias_info::ClassAliasInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::string_utils;
use crate::ir::{ClassId, ClassInfoId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JStr, JStrBuilder, JavaHash};

pub struct ClassInfo {
    type_: ArgType,
    name: Option<JStr>,
    pkg: Option<JStr>,
    full_name: Option<JStr>,
    parent_class: Option<ClassInfoId>,
    alias: Option<ClassAliasInfo>,
}

// RootNode owns these arena objects, but the frozen shared core does not specify
// the root arena's field/accessor names. Keep that integration gap explicit.
fn cls(_root: &RootNode, _id: ClassInfoId) -> &ClassInfo {
    todo!("ClassInfo.java:27: needs root ClassInfo arena lookup (&RootNode, ClassInfoId) -> &ClassInfo")
}

fn cls_mut(_root: &mut RootNode, _id: ClassInfoId) -> &mut ClassInfo {
    todo!("ClassInfo.java:82: needs root ClassInfo arena lookup (&mut RootNode, ClassInfoId) -> &mut ClassInfo")
}

fn allocate_class_info(_root: &mut RootNode, _value: ClassInfo) -> ClassInfoId {
    todo!("ClassInfo.java:26: needs root ClassInfo arena allocation (&mut RootNode, ClassInfo) -> ClassInfoId")
}

impl ClassInfo {
    fn new(root: &mut RootNode, type_: ArgType, can_be_inner: bool) -> ClassInfoId {
        let this = allocate_class_info(root, ClassInfo {
            type_: type_.clone(),
            name: None,
            pkg: None,
            full_name: None,
            parent_class: None,
            alias: None,
        });
        Self::split_and_apply_names(root, this, &type_, can_be_inner);
        this
    }
}

pub fn from_type(root: &mut RootNode, type_: Option<&ArgType>) -> ClassInfoId {
    let cls_type = check_class_type(type_);
    let cls = root.get_info_storage().get_cls(&cls_type);
    if let Some(cls) = cls {
        return cls;
    }
    let can_be_inner = root.get_args().is_move_inner_classes();
    let new_cls_info = ClassInfo::new(root, cls_type.clone(), can_be_inner);
    // InfoStorage::put_cls takes the type before borrowing root-owned storage mutably.
    let cls_type = ClassInfo::get_type(root, new_cls_info);
    root.get_info_storage().put_cls(new_cls_info, cls_type)
}

pub fn from_name(root: &mut RootNode, cls_name: &JStr) -> ClassInfoId {
    from_type(root, Some(&arg_type::object(cls_name)))
}

pub fn from_name_without_cache(root: &mut RootNode, full_cls_name: &JStr, can_be_inner: bool) -> ClassInfoId {
    ClassInfo::new(root, arg_type::object(full_cls_name), can_be_inner)
}

fn check_class_type(type_: Option<&ArgType>) -> ArgType {
    if type_.is_none() {
        throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Null class type"));
    }
    let type_ = type_.expect("NPE: type");
    if type_.is_array() {
        // TODO: check case with method declared in array class like ( clone in int[])
        return (*arg_type::OBJECT).clone();
    }
    if !type_.is_object() || type_.is_generic_type() {
        let mut message = JStrBuilder::new();
        message.append_str("Not class type: ");
        message.append(&type_.to_jstring());
        throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
    }
    if type_.is_generic() {
        return arg_type::object(&type_.get_object());
    }
    type_.clone()
}

impl ClassInfo {
    pub fn change_short_name(root: &mut RootNode, this: ClassInfoId, alias_name: Option<&JStr>) {
        let mut new_alias;
        let alias_pkg = Self::get_alias_pkg(root, this);
        let name = cls(root, this).name.clone();
        if name.as_ref() == alias_name || string_utils::is_empty(alias_name) {
            if Some(Self::get_package(root, this)) == alias_pkg {
                new_alias = None;
            } else {
                new_alias = Some(ClassAliasInfo::new(
                    alias_pkg,
                    name,
                ));
            }
        } else {
            new_alias = Some(ClassAliasInfo::new(
                alias_pkg,
                alias_name.cloned(),
            ));
        }
        if let Some(alias) = new_alias.as_mut() {
            Self::fill_alias_full_name(root, this, alias);
        }
        cls_mut(root, this).alias = new_alias;
    }

    pub fn change_pkg(root: &mut RootNode, this: ClassInfoId, alias_pkg: Option<&JStr>) {
        if Self::is_inner(root, this) {
            let mut message = JStrBuilder::new();
            message.append_str("Can't change package for inner class: ");
            message.append(&Self::to_jstring(root, this));
            throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
        }
        if Self::get_alias_pkg(root, this).as_ref() != alias_pkg {
            let mut new_alias = ClassAliasInfo::new(
                alias_pkg.cloned(),
                Some(Self::get_alias_short_name(root, this)),
            );
            Self::fill_alias_full_name(root, this, &mut new_alias);
            cls_mut(root, this).alias = Some(new_alias);
        }
    }

    pub fn change_pkg_and_name(
        root: &mut RootNode,
        this: ClassInfoId,
        alias_pkg: Option<&JStr>,
        alias_short_name: Option<&JStr>,
    ) {
        if Self::is_inner(root, this) {
            throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Can't change package for inner class"));
        }
        let mut new_alias = ClassAliasInfo::new(alias_pkg.cloned(), alias_short_name.cloned());
        Self::fill_alias_full_name(root, this, &mut new_alias);
        cls_mut(root, this).alias = Some(new_alias);
    }

    fn fill_alias_full_name(root: &RootNode, this: ClassInfoId, alias: &mut ClassAliasInfo) {
        if cls(root, this).parent_class.is_none() {
            let full_name = make_full_cls_name(root, alias.get_pkg(), alias.get_short_name(), None, true, false);
            alias.set_full_name(Some(full_name));
        }
    }

    pub fn get_alias_pkg(root: &RootNode, this: ClassInfoId) -> Option<JStr> {
        if Self::is_inner(root, this) {
            return Self::get_alias_pkg(root, cls(root, this).parent_class.expect("NPE: parentClass"));
        }
        match &cls(root, this).alias {
            None => Some(Self::get_package(root, this)),
            Some(alias) => alias.get_pkg().cloned(),
        }
    }

    pub fn get_alias_short_name(root: &RootNode, this: ClassInfoId) -> JStr {
        match &cls(root, this).alias {
            None => Self::get_short_name(root, this),
            Some(alias) => alias.get_short_name().clone(),
        }
    }

    pub fn get_alias_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        if let Some(alias) = &cls(root, this).alias {
            let alias_full_name = alias.get_full_name();
            if alias_full_name.is_none() {
                return Self::make_alias_full_name(root, this);
            }
            return alias_full_name.expect("NPE: aliasFullName").clone();
        }
        if let Some(parent_class) = cls(root, this).parent_class {
            if Self::has_alias(root, parent_class) {
                return Self::make_alias_full_name(root, this);
            }
        }
        Self::get_full_name(root, this)
    }

    pub fn has_alias(root: &RootNode, this: ClassInfoId) -> bool {
        if let Some(alias) = &cls(root, this).alias {
            // String.equals(null) is false; name keeps its nullable table type.
            if Some(alias.get_short_name()) != cls(root, this).name.as_ref() {
                return true;
            }
        }
        cls(root, this).parent_class.is_some_and(|parent_class| Self::has_alias(root, parent_class))
    }

    pub fn has_alias_pkg(root: &RootNode, this: ClassInfoId) -> bool {
        Some(Self::get_package(root, this)) != Self::get_alias_pkg(root, this)
    }

    pub fn remove_alias(root: &mut RootNode, this: ClassInfoId) {
        cls_mut(root, this).alias = None;
    }

    fn split_and_apply_names(root: &mut RootNode, this: ClassInfoId, type_: &ArgType, can_be_inner: bool) {
        let full_object_name = type_.get_object();
        let cls_pkg;
        let mut cls_name;
        let dot = full_object_name.last_index_of_char('.' as u16);
        if dot == -1 {
            cls_pkg = JStr::from("");
            cls_name = full_object_name;
        } else {
            cls_pkg = full_object_name.substring(0, dot);
            cls_name = full_object_name.substring_from(dot.wrapping_add(1));
        }

        let mut inner_cls = false;
        if can_be_inner {
            let sep = cls_name.last_index_of_char('$' as u16);
            if sep > 0 && sep != (cls_name.len_utf16() as i32).wrapping_sub(1) {
                let mut builder = JStrBuilder::new();
                builder.append(&cls_pkg);
                builder.append_char('.' as u16);
                builder.append(&cls_name.substring(0, sep));
                let mut par_cls_name = builder.build();
                if cls_pkg.is_empty() {
                    par_cls_name = cls_name.substring(0, sep);
                }
                cls_mut(root, this).pkg = None;
                let parent_class = from_name(root, &par_cls_name);
                cls_mut(root, this).parent_class = Some(parent_class);
                cls_name = cls_name.substring_from(sep.wrapping_add(1));
                inner_cls = true;
            }
        }
        if !inner_cls {
            cls_mut(root, this).pkg = Some(cls_pkg);
            cls_mut(root, this).parent_class = None;
        }
        cls_mut(root, this).name = Some(cls_name);
        let full_name = Self::make_full_name(root, this);
        cls_mut(root, this).full_name = Some(full_name);
    }
}

fn make_full_cls_name(
    root: &RootNode,
    pkg: Option<&JStr>,
    short_name: &JStr,
    parent_class: Option<ClassInfoId>,
    alias: bool,
    raw: bool,
) -> JStr {
    if let Some(parent_class) = parent_class {
        let parent_full_name;
        let inner_sep = if raw { '$' as u16 } else { '.' as u16 };
        if alias {
            parent_full_name = if raw {
                ClassInfo::make_alias_raw_full_name(root, parent_class)
            } else {
                ClassInfo::get_alias_full_name(root, parent_class)
            };
        } else {
            parent_full_name = if raw {
                ClassInfo::make_raw_full_name(root, parent_class)
            } else {
                ClassInfo::get_full_name(root, parent_class)
            };
        }
        let mut builder = JStrBuilder::new();
        builder.append(&parent_full_name);
        builder.append_char(inner_sep);
        builder.append(short_name);
        return builder.build();
    }
    let pkg = pkg.expect("NPE: pkg");
    if pkg.is_empty() {
        short_name.clone()
    } else {
        let mut builder = JStrBuilder::new();
        builder.append(pkg);
        builder.append_char('.' as u16);
        builder.append(short_name);
        builder.build()
    }
}

impl ClassInfo {
    fn make_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        let (pkg, name, parent_class) = {
            let class = cls(root, this);
            (class.pkg.clone(), class.name.clone(), class.parent_class)
        };
        make_full_cls_name(
            root,
            pkg.as_ref(),
            name.as_ref().expect("NPE: ClassInfo.name"),
            parent_class,
            false,
            false,
        )
    }

    pub fn make_raw_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        let (pkg, name, parent_class) = {
            let class = cls(root, this);
            (class.pkg.clone(), class.name.clone(), class.parent_class)
        };
        make_full_cls_name(
            root,
            pkg.as_ref(),
            name.as_ref().expect("NPE: ClassInfo.name"),
            parent_class,
            false,
            true,
        )
    }

    pub fn make_alias_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        let alias_pkg = Self::get_alias_pkg(root, this);
        let alias_short_name = Self::get_alias_short_name(root, this);
        let parent_class = cls(root, this).parent_class;
        make_full_cls_name(root, alias_pkg.as_ref(), &alias_short_name, parent_class, true, false)
    }

    pub fn make_alias_raw_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        let alias_pkg = Self::get_alias_pkg(root, this);
        let alias_short_name = Self::get_alias_short_name(root, this);
        let parent_class = cls(root, this).parent_class;
        make_full_cls_name(root, alias_pkg.as_ref(), &alias_short_name, parent_class, true, true)
    }

    pub fn get_alias_full_path(root: &RootNode, this: ClassInfoId) -> JStr {
        let file_name = Self::get_alias_name_without_package(root, this).replace(&JStr::from("."), &JStr::from("_"));
        let alias_pkg = Self::get_alias_pkg(root, this).expect("NPE: aliasPkg");
        if alias_pkg.is_empty() {
            return file_name;
        }
        // JAVA: File.separatorChar
        let separator_char = std::path::MAIN_SEPARATOR as u16;
        let separator = JStr::from_utf16(&[separator_char]);
        let mut builder = JStrBuilder::new();
        builder.append(&alias_pkg.replace(&JStr::from("."), &separator));
        builder.append_char(separator_char);
        builder.append(&file_name);
        builder.build()
    }

    pub fn get_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        // The table preserves Java's initially-null field; the constructor assigns
        // it through splitAndApplyNames before publishing the ClassInfo.
        cls(root, this).full_name.clone().expect("NPE: ClassInfo.fullName")
    }

    pub fn get_short_name(root: &RootNode, this: ClassInfoId) -> JStr {
        cls(root, this).name.clone().expect("NPE: ClassInfo.name")
    }

    pub fn get_package(root: &RootNode, this: ClassInfoId) -> JStr {
        if let Some(parent_class) = cls(root, this).parent_class {
            return Self::get_package(root, parent_class);
        }
        if cls(root, this).pkg.is_none() {
            throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Package is null for not inner class"));
        }
        cls(root, this).pkg.clone().expect("NPE: pkg")
    }

    pub fn is_default_package(root: &RootNode, this: ClassInfoId) -> bool {
        Self::get_package(root, this).is_empty()
    }

    pub fn get_raw_name(root: &RootNode, this: ClassInfoId) -> JStr {
        cls(root, this).type_.get_object()
    }

    pub fn get_alias_name_without_package(root: &RootNode, this: ClassInfoId) -> JStr {
        if cls(root, this).parent_class.is_none() {
            return Self::get_alias_short_name(root, this);
        }
        let parent_class = cls(root, this).parent_class.expect("NPE: parentClass");
        let mut builder = JStrBuilder::new();
        builder.append(&Self::get_alias_name_without_package(root, parent_class));
        builder.append_char('.' as u16);
        builder.append(&Self::get_alias_short_name(root, this));
        builder.build()
    }

    /// Return the outer class of the class represented by this ClassInfo.
    pub fn get_parent_class(root: &RootNode, this: ClassInfoId) -> Option<ClassInfoId> {
        cls(root, this).parent_class
    }

    /// Return the top outer class of the class represented by this ClassInfo.
    pub fn get_top_parent_class(root: &RootNode, this: ClassInfoId) -> Option<ClassInfoId> {
        if let Some(parent_class) = cls(root, this).parent_class {
            let top_cls = Self::get_top_parent_class(root, parent_class);
            return if top_cls.is_some() { top_cls } else { Some(parent_class) };
        }
        None
    }

    pub fn is_inner(root: &RootNode, this: ClassInfoId) -> bool {
        cls(root, this).parent_class.is_some()
    }

    pub fn not_inner(root: &mut RootNode, this: ClassInfoId) {
        let type_ = cls(root, this).type_.clone();
        Self::split_and_apply_names(root, this, &type_, false);
        cls_mut(root, this).parent_class = None;
    }

    pub fn convert_to_inner(root: &mut RootNode, this: ClassInfoId, parent: ClassId) {
        // JAVA: parent.root() is the root context passed here.
        let type_ = cls(root, this).type_.clone();
        Self::split_and_apply_names(root, this, &type_, true);
        let parent_info = ClassNode::get_class_info(root, parent);
        cls_mut(root, this).parent_class = Some(parent_info);
    }

    pub fn update_names(root: &mut RootNode, this: ClassInfoId) {
        let type_ = cls(root, this).type_.clone();
        let is_inner = Self::is_inner(root, this);
        Self::split_and_apply_names(root, this, &type_, is_inner);
    }

    pub fn get_type(root: &RootNode, this: ClassInfoId) -> ArgType {
        cls(root, this).type_.clone()
    }

    pub fn to_jstring(root: &RootNode, this: ClassInfoId) -> JStr {
        Self::get_full_name(root, this)
    }

    pub fn java_hash(root: &RootNode, this: ClassInfoId) -> i32 {
        cls(root, this).type_.java_hash()
    }

    /// `obj` is the result of narrowing Java Object to ClassInfo: None for null
    /// or a different Java class, Some(id) for a ClassInfo object.
    pub fn java_equals(root: &RootNode, this: ClassInfoId, obj: Option<ClassInfoId>) -> bool {
        if Some(this) == obj {
            return true;
        }
        if let Some(obj) = obj {
            return cls(root, this).type_ == cls(root, obj).type_;
        }
        false
    }

    pub fn compare_to(root: &RootNode, this: ClassInfoId, other: ClassInfoId) -> Ordering {
        Self::get_raw_name(root, this).java_cmp(&Self::get_raw_name(root, other))
    }
}
