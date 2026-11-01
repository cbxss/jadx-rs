// Ported from jadx-core/src/main/java/jadx/core/dex/info/FieldInfo.java

use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;

use crate::core::codegen::type_gen;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::info_storage::{FieldInfoKey, InfoStorage};
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassInfoId, FieldInfoId};
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Root-scope arena object; `IFieldInfoRef` represents it by `FieldInfoId`.
pub struct FieldInfo {
    decl_class: ClassInfoId,
    name: JStr,
    type_: ArgType,
    alias: JStr,
}

// The shared core specifies arena operations, but not RootNode's arena access.
fn field(_root: &RootNode, _id: FieldInfoId) -> &FieldInfo {
    todo!("FieldInfo.java:36-49: needs root FieldInfo arena lookup (&RootNode, FieldInfoId) -> &FieldInfo")
}

fn field_mut(_root: &mut RootNode, _id: FieldInfoId) -> &mut FieldInfo {
    todo!("FieldInfo.java:52-57: needs root FieldInfo arena lookup (&mut RootNode, FieldInfoId) -> &mut FieldInfo")
}

fn allocate_field_info(_root: &mut RootNode, _value: FieldInfo) -> FieldInfoId {
    todo!("FieldInfo.java:18-22: needs root FieldInfo arena allocation (&mut RootNode, FieldInfo) -> FieldInfoId")
}

fn info_storage_mut(_root: &mut RootNode) -> &mut InfoStorage {
    todo!("FieldInfo.java:27,33: needs RootNode mutable InfoStorage accessor (&mut RootNode) -> &mut InfoStorage")
}

fn intern_field_info(root: &mut RootNode, field: FieldInfoId) -> FieldInfoId {
    let key = FieldInfoKey::new(
        FieldInfo::get_name(root, field),
        FieldInfo::get_type(root, field),
        ClassInfo::get_type(root, FieldInfo::get_decl_class(root, field)),
    );
    info_storage_mut(root).get_field(field, key)
}

impl FieldInfo {
    fn new(root: &mut RootNode, decl_class: ClassInfoId, name: JStr, type_: ArgType) -> FieldInfoId {
        let alias = name.clone();
        allocate_field_info(root, FieldInfo { decl_class, name, type_, alias })
    }
}

pub fn from(root: &mut RootNode, decl_class: ClassInfoId, name: JStr, type_: ArgType) -> FieldInfoId {
    let field = FieldInfo::new(root, decl_class, name, type_);
    intern_field_info(root, field)
}

pub fn from_ref(root: &mut RootNode, field_ref: &dyn IFieldRef) -> FieldInfoId {
    let decl_class = class_info::from_name(root, &field_ref.get_parent_class_type());
    let name = field_ref.get_name();
    let type_ = arg_type::parse_string(&field_ref.get_type());
    let field = FieldInfo::new(root, decl_class, name, type_);
    intern_field_info(root, field)
}

impl FieldInfo {
    pub fn get_name(root: &RootNode, this: FieldInfoId) -> JStr {
        field(root, this).name.clone()
    }

    pub fn get_type(root: &RootNode, this: FieldInfoId) -> ArgType {
        field(root, this).type_.clone()
    }

    pub fn get_decl_class(root: &RootNode, this: FieldInfoId) -> ClassInfoId {
        field(root, this).decl_class
    }

    pub fn get_alias(root: &RootNode, this: FieldInfoId) -> JStr {
        field(root, this).alias.clone()
    }

    pub fn set_alias(root: &mut RootNode, this: FieldInfoId, alias: JStr) {
        field_mut(root, this).alias = alias;
    }

    pub fn remove_alias(root: &mut RootNode, this: FieldInfoId) {
        let name = field(root, this).name.clone();
        field_mut(root, this).alias = name;
    }

    pub fn has_alias(root: &RootNode, this: FieldInfoId) -> bool {
        // Objects.equals: both strings are non-null per OWNERSHIP.tsv.
        !(field(root, this).name == field(root, this).alias)
    }

    pub fn get_full_id(root: &RootNode, this: FieldInfoId) -> JStr {
        let mut result = JStrBuilder::new();
        result.append(&ClassInfo::get_full_name(root, Self::get_decl_class(root, this)));
        result.append_char('.' as u16);
        result.append(&Self::get_name(root, this));
        result.append_char(':' as u16);
        result.append(&type_gen::signature(&Self::get_type(root, this)));
        result.build()
    }

    pub fn get_short_id(root: &RootNode, this: FieldInfoId) -> JStr {
        let mut result = JStrBuilder::new();
        result.append(&Self::get_name(root, this));
        result.append_char(':' as u16);
        result.append(&type_gen::signature(&Self::get_type(root, this)));
        result.build()
    }

    pub fn get_raw_full_id(root: &RootNode, this: FieldInfoId) -> JStr {
        let mut result = JStrBuilder::new();
        result.append(&ClassInfo::make_raw_full_name(root, Self::get_decl_class(root, this)));
        result.append_char('.' as u16);
        result.append(&Self::get_name(root, this));
        result.append_char(':' as u16);
        result.append(&type_gen::signature(&Self::get_type(root, this)));
        result.build()
    }

    pub fn equals_name_and_type(root: &RootNode, this: FieldInfoId, other: FieldInfoId) -> bool {
        field(root, this).name == field(root, other).name
            && field(root, this).type_ == field(root, other).type_
    }

    pub fn get_field_info(_root: &RootNode, this: FieldInfoId) -> FieldInfoId {
        this
    }

    pub fn java_equals(root: &RootNode, this: FieldInfoId, o: Option<FieldInfoId>) -> bool {
        if o == Some(this) {
            return true;
        }
        let Some(field_info) = o else {
            return false;
        };
        // JAVA: getClass() != o.getClass() is unreachable for the final FieldInfo
        // represented by a typed FieldInfoId; other object kinds cannot supply this ID.
        field(root, this).name == field(root, field_info).name
            && field(root, this).type_ == field(root, field_info).type_
            && ClassInfo::java_equals(
                root,
                Self::get_decl_class(root, this),
                Some(Self::get_decl_class(root, field_info)),
            )
    }

    pub fn java_hash(root: &RootNode, this: FieldInfoId) -> i32 {
        let mut result = field(root, this).name.java_hash();
        result = 31_i32.wrapping_mul(result).wrapping_add(field(root, this).type_.java_hash());
        result = 31_i32.wrapping_mul(result).wrapping_add(ClassInfo::java_hash(
            root,
            Self::get_decl_class(root, this),
        ));
        result
    }

    pub fn to_jstring(root: &RootNode, this: FieldInfoId) -> JStr {
        let mut result = JStrBuilder::new();
        result.append(&ClassInfo::to_jstring(root, Self::get_decl_class(root, this)));
        result.append_str(".");
        result.append(&Self::get_name(root, this));
        result.append_char(' ' as u16);
        result.append(&Self::get_type(root, this).to_jstring());
        result.build()
    }
}
