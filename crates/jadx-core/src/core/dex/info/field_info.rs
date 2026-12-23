// Ported from jadx-core/src/main/java/jadx/core/dex/info/FieldInfo.java

use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;

use crate::core::codegen::type_gen;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::info_storage::FieldInfoKey;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassInfoId, FieldInfoId};
use crate::java::{JStr, JStrBuilder};

/// Root-scope arena object; `IFieldInfoRef` represents it by `FieldInfoId`.
pub struct FieldInfo {
    decl_class: ClassInfoId,
    name: JStr,
    type_: ArgType,
    // JAVA: nullable (`setAlias(null)` from `UserRenames` code data; PORTING.md 28 h).
    alias: Option<JStr>,
}

/// PORTING.md §34 F2: the final key fields `InfoStorage` reads to compare an entry.
impl FieldInfo {
    #[inline]
    pub(crate) fn stored_name(&self) -> &JStr {
        &self.name
    }
    #[inline]
    pub(crate) fn stored_type(&self) -> &ArgType {
        &self.type_
    }
    #[inline]
    pub(crate) fn stored_decl_class(&self) -> ClassInfoId {
        self.decl_class
    }
}

fn field(root: &RootNode, id: FieldInfoId) -> &FieldInfo {
    &root.arenas.field_infos[id]
}

fn field_mut(root: &mut RootNode, id: FieldInfoId) -> &mut FieldInfo {
    &mut root.arenas.field_infos[id]
}

impl FieldInfo {
    fn new(root: &mut RootNode, decl_class: ClassInfoId, name: JStr, type_: ArgType) -> FieldInfoId {
        let alias = Some(name.clone());
        root.arenas.field_infos.alloc(FieldInfo { decl_class, name, type_, alias })
    }
}

pub fn from(root: &mut RootNode, decl_class: ClassInfoId, name: JStr, type_: ArgType) -> FieldInfoId {
    intern(root, decl_class, name, type_)
}

/// Java `new FieldInfo(declClass, name, type)` + `InfoStorage.getField(field)`. The storage
/// keys `fields` by FieldInfo's equals/hashCode (name, type, declClass.type), which only read
/// the constructor arguments, so the lookup runs on them first and the arena slot is
/// allocated only on a miss. Java's discarded duplicate object has no observable effect; the
/// returned object and the relative order of kept slots are unchanged (PORTING.md 22f item 1).
fn intern(root: &mut RootNode, decl_class: ClassInfoId, name: JStr, type_: ArgType) -> FieldInfoId {
    let key = FieldInfoKey::new(name.clone(), type_.clone(), ClassInfo::get_type(root, decl_class).clone());
    if let Some(f) = root.get_info_storage().find_field(&key, &root.arenas) {
        return f;
    }
    // Not Java (PORTING.md 26 B2): the new object and its key share the interned name.
    drop(key);
    let name = root.get_info_storage_mut().intern_str(name);
    // PORTING.md §32 D1: one shared copy of each class name in the type (before the key clones it).
    let mut type_ = type_;
    root.get_info_storage_mut().dedup_arg_type(&mut type_);
    let key = FieldInfoKey::new(name.clone(), type_.clone(), ClassInfo::get_type(root, decl_class).clone());
    let field = FieldInfo::new(root, decl_class, name, type_);
    let (storage, arenas) = root.info_storage_and_arenas();
    storage.put_field(field, key, arenas)
}

pub fn from_ref(root: &mut RootNode, field_ref: &dyn IFieldRef) -> FieldInfoId {
    let decl_class = class_info::from_name(root, &field_ref.get_parent_class_type());
    let name = field_ref.get_name();
    let type_ = arg_type::parse_string(&field_ref.get_type());
    intern(root, decl_class, name, type_)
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

    /// Java `getAlias()` where the caller dereferences the result: a null alias throws here
    /// (as `MethodInfo::get_alias`). Callers that tolerate null use `get_alias_nullable`.
    pub fn get_alias(root: &RootNode, this: FieldInfoId) -> JStr {
        field(root, this).alias.clone().expect("NPE: FieldInfo.getAlias() is null")
    }

    /// Java `getAlias()`, nullable.
    pub fn get_alias_nullable(root: &RootNode, this: FieldInfoId) -> Option<JStr> {
        field(root, this).alias.clone()
    }

    /// Java `setAlias(String alias)`: `alias` may be null.
    pub fn set_alias(root: &mut RootNode, this: FieldInfoId, alias: impl Into<Option<JStr>>) {
        let alias: Option<JStr> = alias.into();
        root.process_records.on_field_alias(this, &alias);
        field_mut(root, this).alias = alias;
    }

    pub fn remove_alias(root: &mut RootNode, this: FieldInfoId) {
        let name = field(root, this).name.clone();
        field_mut(root, this).alias = Some(name);
    }

    pub fn has_alias(root: &RootNode, this: FieldInfoId) -> bool {
        // JAVA: `!Objects.equals(name, alias)`: `name` is non-null, `alias` may be null.
        Some(&field(root, this).name) != field(root, this).alias.as_ref()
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

    /// Java callers never pass null (Resolved question 4).
    pub fn java_equals(root: &RootNode, this: FieldInfoId, o: FieldInfoId) -> bool {
        if this == o {
            return true;
        }
        // JAVA: `o == null || getClass() != o.getClass()` unreachable: callers pass a non-null
        // FieldInfo (a typed FieldInfoId), and FieldInfo is final.
        let field_info = o;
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
