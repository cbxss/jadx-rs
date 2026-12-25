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
use crate::java::{JStr, JStrBuilder, JStrUnits, JavaHash};

pub struct ClassInfo {
    type_: ArgType,
    name: Option<JStr>,
    pkg: Option<JStr>,
    full_name: Option<JStr>,
    parent_class: Option<ClassInfoId>,
    alias: Option<ClassAliasInfo>,
}

/// PORTING.md §34 F2: the final `type` that `InfoStorage` reads to compare an entry.
impl ClassInfo {
    #[inline]
    pub(crate) fn stored_type(&self) -> &ArgType {
        &self.type_
    }
}

impl ClassInfo {
    fn new(root: &mut RootNode, type_: ArgType, can_be_inner: bool) -> ClassInfoId {
        let this = root.arenas.class_infos.alloc(ClassInfo {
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

pub fn from_type(root: &mut RootNode, type_: &ArgType) -> ClassInfoId {
    from_type_owned(root, type_.clone())
}

/// `from_type` for a caller that hands its reference over (PORTING.md §32 D1): Java's `fromType`
/// keeps the same object (`checkClassType` returns it), and so does this; a type object no one
/// else references can have its name shared (`InfoStorage::dedup_arg_type`) before it is stored.
pub fn from_type_owned(root: &mut RootNode, type_: ArgType) -> ClassInfoId {
    let mut cls_type = check_class_type_owned(type_);
    let cls = root.get_info_storage().get_cls(&cls_type);
    if let Some(cls) = cls {
        return cls;
    }
    let can_be_inner = root.get_args().is_move_inner_classes();
    root.get_info_storage_mut().dedup_arg_type(&mut cls_type);
    let new_cls_info = ClassInfo::new(root, cls_type, can_be_inner);
    // InfoStorage::put_cls takes the type before borrowing root-owned storage mutably.
    let cls_type = ClassInfo::get_type(root, new_cls_info).clone();
    root.get_info_storage_mut().put_cls(new_cls_info, cls_type)
}

pub fn from_name(root: &mut RootNode, cls_name: &JStr) -> ClassInfoId {
    // PORTING.md §32 D1: the temporary type is handed over (`from_type_owned`).
    from_type_owned(root, arg_type::object(cls_name))
}

pub fn from_name_without_cache(root: &mut RootNode, full_cls_name: &JStr, can_be_inner: bool) -> ClassInfoId {
    // JAVA: temporary object, GC'd after ClassNode.rename (ClassNode.java:634); arena slot is orphaned
    ClassInfo::new(root, arg_type::object(full_cls_name), can_be_inner)
}

fn check_class_type_owned(type_: ArgType) -> ArgType {
    // JAVA: type == null unreachable — non-null param (resolved q3); no Java caller passes null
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
    type_
}

impl ClassInfo {
    pub fn change_short_name(root: &mut RootNode, this: ClassInfoId, alias_name: Option<&JStr>) {
        let mut new_alias;
        let alias_pkg = Self::get_alias_pkg(root, this);
        let name = root.arenas.class_infos[this].name.clone();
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
        root.process_records.on_class_alias();
        root.arenas.class_infos[this].alias = new_alias;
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
            root.process_records.on_class_alias();
            root.arenas.class_infos[this].alias = Some(new_alias);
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
        root.process_records.on_class_alias();
        root.arenas.class_infos[this].alias = Some(new_alias);
    }

    fn fill_alias_full_name(root: &RootNode, this: ClassInfoId, alias: &mut ClassAliasInfo) {
        if root.arenas.class_infos[this].parent_class.is_none() {
            let full_name = make_full_cls_name(root, alias.get_pkg(), alias.get_short_name(), None, true, false);
            alias.set_full_name(Some(full_name));
        }
    }

    pub fn get_alias_pkg(root: &RootNode, this: ClassInfoId) -> Option<JStr> {
        if Self::is_inner(root, this) {
            return Self::get_alias_pkg(root, root.arenas.class_infos[this].parent_class.expect("NPE: parentClass"));
        }
        match &root.arenas.class_infos[this].alias {
            None => Some(Self::get_package(root, this)),
            Some(alias) => alias.get_pkg().cloned(),
        }
    }

    pub fn get_alias_short_name(root: &RootNode, this: ClassInfoId) -> JStr {
        match &root.arenas.class_infos[this].alias {
            None => Self::get_short_name(root, this),
            Some(alias) => alias.get_short_name().clone(),
        }
    }

    /// `getAliasShortName()` borrowed.
    pub fn alias_short_name_ref(root: &RootNode, this: ClassInfoId) -> &JStr {
        let info = &root.arenas.class_infos[this];
        match &info.alias {
            None => info.name.as_ref().expect("NPE: ClassInfo.name"),
            Some(alias) => alias.get_short_name(),
        }
    }

    pub fn get_alias_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        if let Some(alias) = &root.arenas.class_infos[this].alias {
            let alias_full_name = alias.get_full_name();
            if alias_full_name.is_none() {
                return Self::make_alias_full_name(root, this);
            }
            return alias_full_name.expect("NPE: aliasFullName").clone();
        }
        if let Some(parent_class) = root.arenas.class_infos[this].parent_class {
            if Self::has_alias(root, parent_class) {
                return Self::make_alias_full_name(root, this);
            }
        }
        Self::get_full_name(root, this)
    }

    /// `getAliasFullName().equals(name)` without building the alias name: walks the same
    /// branches as `get_alias_full_name` / `make_alias_full_name` / `make_full_cls_name`
    /// (alias, non-raw) and matches `name` from its end, piece by piece, against the borrowed
    /// short names, `'.'` separators, and the parent's (recursive) alias full name or package.
    /// PORTING.md §32 D5: `name` and the stored names are compared as unit views (no widened copy).
    pub fn alias_full_name_equals(root: &RootNode, this: ClassInfoId, name: JStrUnits<'_>) -> bool {
        let info = &root.arenas.class_infos[this];
        if let Some(alias) = &info.alias {
            if let Some(alias_full_name) = alias.get_full_name() {
                return alias_full_name.units() == name;
            }
            return Self::make_alias_full_name_equals(root, this, alias.get_short_name(), name);
        }
        if let Some(parent_class) = info.parent_class {
            if Self::has_alias(root, parent_class) {
                let short_name = info.name.as_ref().expect("NPE: ClassInfo.name");
                return Self::make_alias_full_name_equals(root, this, short_name, name);
            }
        }
        Self::get_full_name_ref(root, this).units() == name
    }

    /// `makeAliasFullName().equals(name)`; `alias_short_name` is `getAliasShortName()`.
    fn make_alias_full_name_equals(root: &RootNode, this: ClassInfoId, alias_short_name: &JStr, name: JStrUnits<'_>) -> bool {
        let short = alias_short_name.units();
        let info = &root.arenas.class_infos[this];
        if let Some(parent_class) = info.parent_class {
            // parent.getAliasFullName() + '.' + aliasShortName
            if name.len() <= short.len() || !name.ends_with(short) {
                return false;
            }
            let sep = name.len() - short.len() - 1;
            return name.at(sep) == '.' as u16 && Self::alias_full_name_equals(root, parent_class, name.slice(0, sep));
        }
        // Not inner: getAliasPkg() is the alias package, or getPackage() without an alias.
        let pkg = match &info.alias {
            Some(alias) => alias.get_pkg(),
            None => {
                if info.pkg.is_none() {
                    throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Package is null for not inner class"));
                }
                info.pkg.as_ref()
            }
        };
        let pkg = pkg.expect("NPE: pkg").units();
        if pkg.is_empty() {
            return short == name;
        }
        name.len() == pkg.len() + 1 + short.len()
            && name.starts_with(pkg)
            && name.at(pkg.len()) == '.' as u16
            && name.ends_with(short)
    }

    pub fn has_alias(root: &RootNode, this: ClassInfoId) -> bool {
        if let Some(alias) = &root.arenas.class_infos[this].alias {
            // String.equals(null) is false; name keeps its nullable table type.
            if Some(alias.get_short_name()) != root.arenas.class_infos[this].name.as_ref() {
                return true;
            }
        }
        root.arenas.class_infos[this].parent_class.is_some_and(|parent_class| Self::has_alias(root, parent_class))
    }

    pub fn has_alias_pkg(root: &RootNode, this: ClassInfoId) -> bool {
        Some(Self::get_package(root, this)) != Self::get_alias_pkg(root, this)
    }

    pub fn remove_alias(root: &mut RootNode, this: ClassInfoId) {
        root.process_records.on_class_alias();
        root.arenas.class_infos[this].alias = None;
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
                root.arenas.class_infos[this].pkg = None;
                let parent_class = from_name(root, &par_cls_name);
                root.arenas.class_infos[this].parent_class = Some(parent_class);
                cls_name = cls_name.substring_from(sep.wrapping_add(1));
                inner_cls = true;
            }
        }
        // PORTING.md §32 D1: the package, short name and full name are shared copies (the full
        // name of a top-level class equals its type's name, already shared by `from_type_owned`).
        if !inner_cls {
            let cls_pkg = root.get_info_storage_mut().intern_str(cls_pkg);
            root.arenas.class_infos[this].pkg = Some(cls_pkg);
            root.arenas.class_infos[this].parent_class = None;
        }
        let cls_name = root.get_info_storage_mut().intern_str(cls_name);
        root.arenas.class_infos[this].name = Some(cls_name);
        let full_name = Self::make_full_name(root, this);
        let full_name = root.get_info_storage_mut().intern_str(full_name);
        root.arenas.class_infos[this].full_name = Some(full_name);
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
            let class = &root.arenas.class_infos[this];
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
            let class = &root.arenas.class_infos[this];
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
        let parent_class = root.arenas.class_infos[this].parent_class;
        make_full_cls_name(root, alias_pkg.as_ref(), &alias_short_name, parent_class, true, false)
    }

    pub fn make_alias_raw_full_name(root: &RootNode, this: ClassInfoId) -> JStr {
        let alias_pkg = Self::get_alias_pkg(root, this);
        let alias_short_name = Self::get_alias_short_name(root, this);
        let parent_class = root.arenas.class_infos[this].parent_class;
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
        root.arenas.class_infos[this].full_name.clone().expect("NPE: ClassInfo.fullName")
    }

    /// Borrowed `fullName`; owned callers use `get_full_name`.
    pub fn get_full_name_ref(root: &RootNode, this: ClassInfoId) -> &JStr {
        root.arenas.class_infos[this].full_name.as_ref().expect("NPE: ClassInfo.fullName")
    }

    pub fn get_short_name(root: &RootNode, this: ClassInfoId) -> JStr {
        root.arenas.class_infos[this].name.clone().expect("NPE: ClassInfo.name")
    }

    pub fn get_package(root: &RootNode, this: ClassInfoId) -> JStr {
        if let Some(parent_class) = root.arenas.class_infos[this].parent_class {
            return Self::get_package(root, parent_class);
        }
        if root.arenas.class_infos[this].pkg.is_none() {
            throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Package is null for not inner class"));
        }
        root.arenas.class_infos[this].pkg.clone().expect("NPE: pkg")
    }

    pub fn is_default_package(root: &RootNode, this: ClassInfoId) -> bool {
        Self::get_package(root, this).is_empty()
    }

    /// Borrowed `type.getObject()`; owned callers clone.
    pub fn get_raw_name(root: &RootNode, this: ClassInfoId) -> &JStr {
        root.arenas.class_infos[this].type_.get_object_ref()
    }

    pub fn get_alias_name_without_package(root: &RootNode, this: ClassInfoId) -> JStr {
        if root.arenas.class_infos[this].parent_class.is_none() {
            return Self::get_alias_short_name(root, this);
        }
        let parent_class = root.arenas.class_infos[this].parent_class.expect("NPE: parentClass");
        let mut builder = JStrBuilder::new();
        builder.append(&Self::get_alias_name_without_package(root, parent_class));
        builder.append_char('.' as u16);
        builder.append(&Self::get_alias_short_name(root, this));
        builder.build()
    }

    /// Return the outer class of the class represented by this ClassInfo.
    pub fn get_parent_class(root: &RootNode, this: ClassInfoId) -> Option<ClassInfoId> {
        root.arenas.class_infos[this].parent_class
    }

    /// Return the top outer class of the class represented by this ClassInfo.
    pub fn get_top_parent_class(root: &RootNode, this: ClassInfoId) -> Option<ClassInfoId> {
        if let Some(parent_class) = root.arenas.class_infos[this].parent_class {
            let top_cls = Self::get_top_parent_class(root, parent_class);
            return if top_cls.is_some() { top_cls } else { Some(parent_class) };
        }
        None
    }

    pub fn is_inner(root: &RootNode, this: ClassInfoId) -> bool {
        root.arenas.class_infos[this].parent_class.is_some()
    }

    pub fn not_inner(root: &mut RootNode, this: ClassInfoId) {
        let type_ = root.arenas.class_infos[this].type_.clone();
        Self::split_and_apply_names(root, this, &type_, false);
        root.arenas.class_infos[this].parent_class = None;
    }

    pub fn convert_to_inner(root: &mut RootNode, this: ClassInfoId, parent: ClassId) {
        // JAVA: parent.root() is the root context passed here.
        let type_ = root.arenas.class_infos[this].type_.clone();
        Self::split_and_apply_names(root, this, &type_, true);
        let parent_info = ClassNode::get_class_info(root, parent);
        root.arenas.class_infos[this].parent_class = Some(parent_info);
    }

    pub fn update_names(root: &mut RootNode, this: ClassInfoId) {
        let type_ = root.arenas.class_infos[this].type_.clone();
        let is_inner = Self::is_inner(root, this);
        Self::split_and_apply_names(root, this, &type_, is_inner);
    }

    /// Borrowed from the root-scoped `ClassInfo` (Java returns the field reference); owned
    /// callers clone.
    pub fn get_type(root: &RootNode, this: ClassInfoId) -> &ArgType {
        &root.arenas.class_infos[this].type_
    }

    pub fn to_jstring(root: &RootNode, this: ClassInfoId) -> JStr {
        Self::get_full_name(root, this)
    }

    pub fn java_hash(root: &RootNode, this: ClassInfoId) -> i32 {
        root.arenas.class_infos[this].type_.java_hash()
    }

    /// `obj` is `Option` (guide v2.1 resolved question 4): ClassGen.isBothClassesInOneTopClass
    /// (ClassGen.java:777,780) passes `extClsInfo.getTopParentClass()`, null for a top-level class.
    pub fn java_equals(root: &RootNode, this: ClassInfoId, obj: Option<ClassInfoId>) -> bool {
        if obj == Some(this) {
            return true;
        }
        // JAVA: obj instanceof ClassInfo — false for null
        if let Some(obj) = obj {
            return root.arenas.class_infos[this].type_ == root.arenas.class_infos[obj].type_;
        }
        false
    }

    pub fn compare_to(root: &RootNode, this: ClassInfoId, other: ClassInfoId) -> Ordering {
        // PORTING.md 31 b) C5: the same ClassInfo object compares its raw name with itself, which
        // Java's `String.compareTo` answers 0 for; skip the name comparison.
        if this == other {
            return Ordering::Equal;
        }
        Self::get_raw_name(root, this).java_cmp(Self::get_raw_name(root, other))
    }
}
