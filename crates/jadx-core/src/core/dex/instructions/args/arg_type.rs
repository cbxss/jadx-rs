// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/ArgType.java

use std::fmt;
use std::sync::{LazyLock, Mutex};

use jadx_java::jarc::JArc;

use crate::core::consts::{
    CLASS_CLASS, CLASS_ENUM, CLASS_ERROR, CLASS_EXCEPTION, CLASS_OBJECT, CLASS_RUNTIME_EXCEPTION, CLASS_STRING,
    CLASS_THROWABLE,
};
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::java::exceptions::{throw, ILLEGAL_ARGUMENT_EXCEPTION, UNSUPPORTED_OPERATION_EXCEPTION};
use crate::java::fmt::int_to_hex_string;
use crate::java::hash::{identity_hash_stand_in, list_hash};
use crate::java::util::JavaEnum;
use crate::java::{JavaHash, JavaThrowable, JList, JStr, JStrBuilder};

/// Copying this handle copies a Java reference, not the type object.
#[derive(Clone)]
pub struct ArgType(JArc<ArgTypeData>);

pub struct ArgTypeData {
    hash: i32,
    kind: ArgTypeKind,
}

const _: () = assert!(std::mem::size_of::<ArgTypeData>() == 32);

/// The generic kinds are boxed (not Java; PORTING.md 26 B2): they are rare, and inline they made
/// every `ArgTypeData` 64 B; the common object, array and primitive types now take 32 B.
enum ArgTypeKind {
    PrimitiveArg(PrimitiveArg),
    ObjectType(ObjectType),
    GenericType(Box<GenericType>),
    WildcardType(Box<WildcardType>),
    GenericObject(Box<GenericObject>),
    OuterGenericObject(Box<OuterGenericObject>),
    ArrayArg(ArrayArg),
    UnknownArg(UnknownArg),
}

pub static INT: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::INT));
pub static BOOLEAN: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::BOOLEAN));
pub static BYTE: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::BYTE));
pub static SHORT: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::SHORT));
pub static CHAR: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::CHAR));
pub static FLOAT: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::FLOAT));
pub static DOUBLE: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::DOUBLE));
pub static LONG: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::LONG));
pub static VOID: LazyLock<ArgType> = LazyLock::new(|| primitive(PrimitiveType::VOID));

pub static OBJECT: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_OBJECT)));
pub static CLASS: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_CLASS)));
pub static STRING: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_STRING)));
pub static ENUM: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_ENUM)));
pub static THROWABLE: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_THROWABLE)));
pub static ERROR: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_ERROR)));
pub static EXCEPTION: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_EXCEPTION)));
pub static RUNTIME_EXCEPTION: LazyLock<ArgType> = LazyLock::new(|| object_no_cache(&JStr::from(CLASS_RUNTIME_EXCEPTION)));
pub static OBJECT_ARRAY: LazyLock<ArgType> = LazyLock::new(|| array_arg_type(&OBJECT));
pub static WILDCARD: LazyLock<ArgType> = LazyLock::new(wildcard);

pub static UNKNOWN: LazyLock<ArgType> = LazyLock::new(|| unknown(&PrimitiveType::VALUES));
pub static UNKNOWN_OBJECT: LazyLock<ArgType> = LazyLock::new(|| unknown(&[PrimitiveType::OBJECT, PrimitiveType::ARRAY]));
pub static UNKNOWN_OBJECT_NO_ARRAY: LazyLock<ArgType> = LazyLock::new(|| unknown(&[PrimitiveType::OBJECT]));
pub static UNKNOWN_ARRAY: LazyLock<ArgType> = LazyLock::new(|| array_arg_type(&UNKNOWN));

pub static NARROW: LazyLock<ArgType> = LazyLock::new(|| unknown(&[
    PrimitiveType::INT, PrimitiveType::FLOAT,
    PrimitiveType::BOOLEAN, PrimitiveType::SHORT, PrimitiveType::BYTE, PrimitiveType::CHAR,
    PrimitiveType::OBJECT, PrimitiveType::ARRAY,
]));
pub static NARROW_NUMBERS: LazyLock<ArgType> = LazyLock::new(|| unknown(&[
    PrimitiveType::BOOLEAN, PrimitiveType::INT, PrimitiveType::FLOAT,
    PrimitiveType::SHORT, PrimitiveType::BYTE, PrimitiveType::CHAR,
]));
pub static NARROW_INTEGRAL: LazyLock<ArgType> = LazyLock::new(|| unknown(&[
    PrimitiveType::INT, PrimitiveType::SHORT, PrimitiveType::BYTE, PrimitiveType::CHAR,
]));
pub static NARROW_NUMBERS_NO_BOOL: LazyLock<ArgType> = LazyLock::new(|| unknown(&[
    PrimitiveType::INT, PrimitiveType::FLOAT,
    PrimitiveType::SHORT, PrimitiveType::BYTE, PrimitiveType::CHAR,
]));
pub static NARROW_NEG_NUMBERS: LazyLock<ArgType> = LazyLock::new(|| unknown(&[
    PrimitiveType::INT, PrimitiveType::SHORT, PrimitiveType::BYTE, PrimitiveType::FLOAT,
]));
pub static NARROW_NUMBERS_NO_FLOAT: LazyLock<ArgType> = LazyLock::new(|| unknown(&[
    PrimitiveType::INT, PrimitiveType::BOOLEAN,
    PrimitiveType::SHORT, PrimitiveType::BYTE, PrimitiveType::CHAR,
]));
pub static WIDE: LazyLock<ArgType> = LazyLock::new(|| unknown(&[PrimitiveType::LONG, PrimitiveType::DOUBLE]));
pub static INT_FLOAT: LazyLock<ArgType> = LazyLock::new(|| unknown(&[PrimitiveType::INT, PrimitiveType::FLOAT]));
pub static INT_BOOLEAN: LazyLock<ArgType> = LazyLock::new(|| unknown(&[PrimitiveType::INT, PrimitiveType::BOOLEAN]));
pub static BYTE_BOOLEAN: LazyLock<ArgType> = LazyLock::new(|| unknown(&[PrimitiveType::BYTE, PrimitiveType::BOOLEAN]));
pub static UNKNOWN_INT: LazyLock<ArgType> = LazyLock::new(|| unknown(&[PrimitiveType::INT]));

fn primitive(stype: PrimitiveType) -> ArgType {
    PrimitiveArg::new(stype)
}

fn object_no_cache(obj: &JStr) -> ArgType {
    ObjectType::new(obj)
}

pub fn object(obj: &JStr) -> ArgType {
    // TODO: add caching
    let clean_object_name = utils::clean_object_name(obj);
    if clean_object_name == CLASS_OBJECT {
        OBJECT.clone()
    } else if clean_object_name == CLASS_STRING {
        STRING.clone()
    } else if clean_object_name == CLASS_CLASS {
        CLASS.clone()
    } else if clean_object_name == CLASS_THROWABLE {
        THROWABLE.clone()
    } else if clean_object_name == CLASS_EXCEPTION {
        EXCEPTION.clone()
    } else {
        ObjectType::new(&clean_object_name)
    }
}

pub fn generic_type_string(type_: &JStr) -> ArgType {
    GenericType::new_string(type_)
}

pub fn generic_type_string_arg_type(type_: &JStr, extend_type: &ArgType) -> ArgType {
    GenericType::new_string_arg_type(type_, extend_type)
}

pub fn generic_type_string_list(type_: &JStr, extend_types: JList<ArgType>) -> ArgType {
    GenericType::new_string_list(type_, extend_types)
}

pub fn wildcard() -> ArgType {
    WildcardType::new(&OBJECT, WildcardBound::UNBOUND)
}

pub fn wildcard_arg_type_wildcard_bound(obj: &ArgType, bound: WildcardBound) -> ArgType {
    WildcardType::new(obj, bound)
}

pub fn generic_arg_type_list(obj: &ArgType, generics: JList<ArgType>) -> ArgType {
    if !obj.is_object() {
        let mut message = JStrBuilder::new();
        message.append_str("Expected Object as ArgType, got: ").append(&obj.to_jstring());
        throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, message.build()));
    }
    GenericObject::new(&obj.get_object(), generics)
}

pub fn generic_arg_type_arg_type_varargs(obj: &ArgType, generics: &[ArgType]) -> ArgType {
    // JAVA: Arrays.asList is fixed-size (add/remove throw UOE, set allowed); crate::java::JList has
    // no fixed-size kind, and no caller mutates the generics list.
    generic_arg_type_list(obj, generics.to_vec().into())
}

pub fn generic_string_list(obj: &JStr, generics: JList<ArgType>) -> ArgType {
    GenericObject::new(&utils::clean_object_name(obj), generics)
}

pub fn generic_string_arg_type(obj: &JStr, generic: &ArgType) -> ArgType {
    generic_string_list(obj, JList::singleton_list(generic.clone()))
}

pub fn generic_string_arg_type_varargs(obj: &JStr, generics: &[ArgType]) -> ArgType {
    // JAVA: Arrays.asList is fixed-size (add/remove throw UOE, set allowed); crate::java::JList has
    // no fixed-size kind, and no caller mutates the generics list.
    generic_string_list(obj, generics.to_vec().into())
}

pub fn outer_generic(generic_outer_type: &ArgType, inner_type: &ArgType) -> ArgType {
    assert!(generic_outer_type.is_object(), "ClassCastException: ObjectType");
    assert!(inner_type.is_object(), "ClassCastException: ObjectType");
    OuterGenericObject::new(generic_outer_type, inner_type)
}

pub fn array_arg_type(vtype: &ArgType) -> ArgType {
    ArrayArg::new(vtype)
}

pub fn array_arg_type_int(type_: &ArgType, dimension: i32) -> ArgType {
    if dimension == 1 {
        return ArrayArg::new(type_);
    }
    let mut arr_type = type_.clone();
    let mut i = 0_i32;
    while i < dimension {
        arr_type = ArrayArg::new(&arr_type);
        i = i.wrapping_add(1);
    }
    arr_type
}

pub fn unknown(types: &[PrimitiveType]) -> ArgType {
    UnknownArg::new(types)
}

// KnownType's overrides are dispatched by ArgType below; KnownType is not instantiable.
const EMPTY_POSSIBLES: &[PrimitiveType] = &[];

struct PrimitiveArg {
    type_: PrimitiveType,
}

impl PrimitiveArg {
    fn new(type_: PrimitiveType) -> ArgType {
        let hash = primitive_type_identity_hash(type_);
        ArgType::from_data(hash, ArgTypeKind::PrimitiveArg(Self { type_ }))
    }

    fn get_primitive_type(&self) -> PrimitiveType {
        self.type_
    }

    fn is_primitive(&self) -> bool {
        true
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        self.type_ == obj.type_
    }

    fn to_jstring(&self) -> JStr {
        self.type_.to_jstring()
    }
}

struct ObjectType {
    obj_name: JStr,
}

impl ObjectType {
    fn new(obj: &JStr) -> ArgType {
        ArgType::from_data(obj.java_hash(), ArgTypeKind::ObjectType(Self { obj_name: obj.clone() }))
    }

    fn get_object(&self) -> JStr {
        self.obj_name.clone()
    }

    fn is_object(&self) -> bool {
        true
    }

    fn get_primitive_type(&self) -> PrimitiveType {
        PrimitiveType::OBJECT
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        self.obj_name == obj.obj_name
    }

    fn to_jstring(&self) -> JStr {
        self.obj_name.clone()
    }
}

struct GenericType {
    base: ObjectType,
    // Mutated through aliases (setExtendTypes); Sync so ArgType statics are shared.
    extend_types: Mutex<JList<ArgType>>,
}

impl GenericType {
    fn new_string(obj: &JStr) -> ArgType {
        Self::new_string_list(obj, JList::empty_list())
    }

    fn new_string_arg_type(obj: &JStr, extend_type: &ArgType) -> ArgType {
        Self::new_string_list(obj, JList::singleton_list(extend_type.clone()))
    }

    fn new_string_list(obj: &JStr, extend_types: JList<ArgType>) -> ArgType {
        ArgType::from_data(obj.java_hash(), ArgTypeKind::GenericType(Box::new(Self {
            base: ObjectType { obj_name: obj.clone() },
            extend_types: Mutex::new(extend_types),
        })))
    }

    fn is_generic_type(&self) -> bool {
        true
    }

    /// Snapshot of the list: Java callers never mutate it in place (only replace it through
    /// setExtendTypes), and no lock guard may escape across calls.
    fn get_extend_types(&self) -> JList<ArgType> {
        self.extend_types.lock().unwrap().clone()
    }

    fn set_extend_types(&self, extend_types: JList<ArgType>) {
        *self.extend_types.lock().unwrap() = extend_types;
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        self.base.internal_equals(&obj.base)
            && self.get_extend_types().as_ref() == obj.get_extend_types().as_ref()
    }

    fn to_jstring(&self) -> JStr {
        let ext_types = self.get_extend_types();
        if ext_types.is_empty() {
            return self.base.obj_name.clone();
        }
        let mut out = JStrBuilder::new();
        out.append(&self.base.obj_name).append_str(" extends ")
            // Utils.listToString(extendTypes, " & "): ArgType.toString needs no cx.
            .append(&utils::list_to_string_iterable_string_function(
                ext_types.iter(), &JStr::from(" & "), |t: &ArgType| t.to_jstring()));
        out.build()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum WildcardBound {
    EXTENDS,
    UNBOUND,
    SUPER,
}

impl WildcardBound {
    pub fn get_num(&self) -> i32 {
        match self {
            Self::EXTENDS => 1,
            Self::UNBOUND => 0,
            Self::SUPER => -1,
        }
    }

    pub fn get_str(&self) -> JStr {
        JStr::from(match self {
            Self::EXTENDS => "? extends ",
            Self::UNBOUND => "?",
            Self::SUPER => "? super ",
        })
    }

    pub fn get_by_num(num: i32) -> WildcardBound {
        if num == 0 {
            WildcardBound::UNBOUND
        } else if num == 1 {
            WildcardBound::EXTENDS
        } else {
            WildcardBound::SUPER
        }
    }
}

struct WildcardType {
    base: ObjectType,
    type_: ArgType,
    bound: WildcardBound,
}

impl WildcardType {
    fn new(obj: &ArgType, bound: WildcardBound) -> ArgType {
        let obj_name = OBJECT.get_object();
        ArgType::from_data(obj_name.java_hash(), ArgTypeKind::WildcardType(Box::new(Self {
            base: ObjectType { obj_name },
            type_: obj.clone(),
            bound,
        })))
    }

    fn is_wildcard(&self) -> bool {
        true
    }

    fn is_generic(&self) -> bool {
        true
    }

    fn get_wildcard_type(&self) -> ArgType {
        self.type_.clone()
    }

    fn get_wildcard_bound(&self) -> WildcardBound {
        self.bound
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        self.base.internal_equals(&obj.base)
            && self.bound == obj.bound
            && self.type_ == obj.type_
    }

    fn to_jstring(&self) -> JStr {
        if self.bound == WildcardBound::UNBOUND {
            return self.bound.get_str();
        }
        let mut out = JStrBuilder::new();
        out.append(&self.bound.get_str()).append(&self.type_.to_jstring());
        out.build()
    }
}

struct GenericObject {
    base: ObjectType,
    generics: JList<ArgType>,
}

impl GenericObject {
    fn new(obj: &JStr, generics: JList<ArgType>) -> ArgType {
        let value = Self { base: ObjectType { obj_name: obj.clone() }, generics };
        let hash = value.calc_hash();
        ArgType::from_data(hash, ArgTypeKind::GenericObject(Box::new(value)))
    }

    fn calc_hash(&self) -> i32 {
        self.base.obj_name.java_hash().wrapping_add(31_i32.wrapping_mul(list_hash(&self.generics)))
    }

    fn is_generic(&self) -> bool {
        true
    }

    fn get_generic_types(&self) -> &JList<ArgType> {
        &self.generics
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        self.base.internal_equals(&obj.base) && self.generics.as_ref() == obj.generics.as_ref()
    }

    fn to_jstring(&self) -> JStr {
        let mut out = JStrBuilder::new();
        out.append(&self.base.to_jstring()).append_char(b'<' as u16)
            // Utils.listToString(generics): ArgType.toString needs no cx.
            .append(&utils::list_to_string_iterable_function(self.generics.iter(), |t: &ArgType| t.to_jstring()));
        out.append_char(b'>' as u16).build()
    }
}

struct OuterGenericObject {
    base: ObjectType,
    outer_type: ArgType,
    inner_type: ArgType,
}

impl OuterGenericObject {
    fn new(outer_type: &ArgType, inner_type: &ArgType) -> ArgType {
        let mut obj_name = JStrBuilder::new();
        obj_name.append(&outer_type.get_object()).append_char(b'$' as u16).append(&inner_type.get_object());
        let value = Self {
            base: ObjectType { obj_name: obj_name.build() },
            outer_type: outer_type.clone(),
            inner_type: inner_type.clone(),
        };
        let hash = value.calc_hash();
        ArgType::from_data(hash, ArgTypeKind::OuterGenericObject(Box::new(value)))
    }

    fn calc_hash(&self) -> i32 {
        self.base.obj_name.java_hash().wrapping_add(31_i32.wrapping_mul(
            self.outer_type.java_hash().wrapping_add(31_i32.wrapping_mul(self.inner_type.java_hash())),
        ))
    }

    fn is_generic(&self) -> bool {
        true
    }

    fn get_generic_types(&self) -> Option<&JList<ArgType>> {
        self.inner_type.get_generic_types()
    }

    fn get_outer_type(&self) -> ArgType {
        self.outer_type.clone()
    }

    fn get_inner_type(&self) -> ArgType {
        self.inner_type.clone()
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        self.base.internal_equals(&obj.base)
            && self.outer_type == obj.outer_type
            && self.inner_type == obj.inner_type
    }

    fn to_jstring(&self) -> JStr {
        let mut out = JStrBuilder::new();
        out.append(&self.outer_type.to_jstring()).append_char(b'$' as u16).append(&self.inner_type.to_jstring());
        out.build()
    }
}

const ARRAY_POSSIBLES: &[PrimitiveType] = &[PrimitiveType::ARRAY];

struct ArrayArg {
    array_element: ArgType,
}

impl ArrayArg {
    fn new(array_element: &ArgType) -> ArgType {
        ArgType::from_data(array_element.java_hash(), ArgTypeKind::ArrayArg(Self {
            array_element: array_element.clone(),
        }))
    }

    fn get_array_element(&self) -> ArgType {
        self.array_element.clone()
    }

    fn is_array(&self) -> bool {
        true
    }

    fn get_primitive_type(&self) -> PrimitiveType {
        PrimitiveType::ARRAY
    }

    fn is_type_known(&self) -> bool {
        self.array_element.is_type_known()
    }

    fn select_first(&self) -> Option<ArgType> {
        Some(array_arg_type(&self.array_element.select_first().expect("NPE: ArrayArg.arrayElement")))
    }

    fn get_possible_types(&self) -> &[PrimitiveType] {
        ARRAY_POSSIBLES
    }

    fn get_array_dimension(&self) -> i32 {
        1_i32.wrapping_add(self.array_element.get_array_dimension())
    }

    fn get_array_root_element(&self) -> ArgType {
        self.array_element.get_array_root_element()
    }

    fn internal_equals(&self, other: &Self) -> bool {
        self.array_element == other.get_array_element()
    }

    fn to_jstring(&self) -> JStr {
        let mut out = JStrBuilder::new();
        out.append(&self.array_element.to_jstring()).append_str("[]");
        out.build()
    }
}

struct UnknownArg {
    possible_types: Box<[PrimitiveType]>,
}

impl UnknownArg {
    fn new(types: &[PrimitiveType]) -> ArgType {
        let possible_types: Box<[PrimitiveType]> = types.into();
        // Arrays.hashCode(possibleTypes); PrimitiveType.hashCode is an enum identity hash.
        let hash = possible_types.iter().fold(1_i32, |h, type_| {
            h.wrapping_mul(31).wrapping_add(primitive_type_identity_hash(*type_))
        });
        ArgType::from_data(hash, ArgTypeKind::UnknownArg(Self { possible_types }))
    }

    fn get_possible_types(&self) -> &[PrimitiveType] {
        &self.possible_types
    }

    fn is_type_known(&self) -> bool {
        false
    }

    fn contains(&self, type_: PrimitiveType) -> bool {
        for t in self.possible_types.iter() {
            if *t == type_ {
                return true;
            }
        }
        false
    }

    fn select_first(&self) -> Option<ArgType> {
        if self.contains(PrimitiveType::OBJECT) {
            return Some(OBJECT.clone());
        }
        if self.contains(PrimitiveType::ARRAY) {
            return Some(array_arg_type(&OBJECT));
        }
        Some(primitive(self.possible_types[0]))
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        self.possible_types == obj.possible_types
    }

    fn to_jstring(&self) -> JStr {
        if self.possible_types.len() == PrimitiveType::VALUES.len() {
            JStr::from("??")
        } else {
            let mut out = JStrBuilder::new();
            // Utils.arrayToStr(possibleTypes) (String.valueOf per element), inlined: the shared
            // helper needs a cx that PrimitiveType.toString does not.
            out.append_str("??[");
            for (i, t) in self.possible_types.iter().enumerate() {
                if i != 0 {
                    out.append_str(", ");
                }
                out.append(&t.to_jstring());
            }
            out.append_char(b']' as u16).build()
        }
    }
}

/// `PrimitiveType.hashCode()` is the enum's identity hash (TYPES.tsv `enum(identity-hash)`).
fn primitive_type_identity_hash(type_: PrimitiveType) -> i32 {
    identity_hash_stand_in(type_.ordinal() as usize)
}

impl ArgType {
    fn from_data(hash: i32, kind: ArgTypeKind) -> Self {
        Self(JArc::new(ArgTypeData { hash, kind }))
    }

    /// Java reference identity, distinct from equals.
    pub fn same(&self, other: &Self) -> bool {
        JArc::ptr_eq(&self.0, &other.0)
    }

    /// Not Java (PORTING.md §32 D1): replaces the class-name strings inside this type with the
    /// shared copy `dedup` returns for them (an equal string). Only type objects referenced from
    /// this handle alone are changed (`Arc::get_mut`), in place: no type object is created,
    /// replaced or merged, so `same()` (Java `==`) and every `equals`/`hashCode` give what they
    /// gave before. A type object that has other references is left as it is, with its parts.
    pub(crate) fn dedup_names_in_place(&mut self, dedup: &mut dyn FnMut(&JStr) -> JStr) {
        let Some(data) = JArc::get_mut(&mut self.0) else {
            return;
        };
        fn name(o: &mut ObjectType, dedup: &mut dyn FnMut(&JStr) -> JStr) {
            let shared = dedup(&o.obj_name);
            debug_assert!(shared == o.obj_name);
            o.obj_name = shared;
        }
        match &mut data.kind {
            ArgTypeKind::ObjectType(o) => name(o, dedup),
            ArgTypeKind::GenericType(g) => {
                name(&mut g.base, dedup);
                let list = g.extend_types.get_mut().unwrap_or_else(|e| e.into_inner());
                for t in list.elements_in_place() {
                    t.dedup_names_in_place(dedup);
                }
            }
            ArgTypeKind::WildcardType(w) => {
                name(&mut w.base, dedup);
                w.type_.dedup_names_in_place(dedup);
            }
            ArgTypeKind::GenericObject(g) => {
                name(&mut g.base, dedup);
                for t in g.generics.elements_in_place() {
                    t.dedup_names_in_place(dedup);
                }
            }
            ArgTypeKind::OuterGenericObject(o) => {
                name(&mut o.base, dedup);
                o.outer_type.dedup_names_in_place(dedup);
                o.inner_type.dedup_names_in_place(dedup);
            }
            ArgTypeKind::ArrayArg(a) => a.array_element.dedup_names_in_place(dedup),
            ArgTypeKind::PrimitiveArg(_) | ArgTypeKind::UnknownArg(_) => {}
        }
    }

    /// The `obj_name` storage of this object type (tests: PORTING.md §32 D1).
    #[cfg(test)]
    pub(crate) fn object_name_ptr(&self) -> usize {
        self.get_object_ref().storage_addr()
    }

    fn object_base(&self) -> Option<&ObjectType> {
        match &self.0.kind {
            ArgTypeKind::ObjectType(value) => Some(value),
            ArgTypeKind::GenericType(value) => Some(&value.base),
            ArgTypeKind::WildcardType(value) => Some(&value.base),
            ArgTypeKind::GenericObject(value) => Some(&value.base),
            ArgTypeKind::OuterGenericObject(value) => Some(&value.base),
            _ => None,
        }
    }

    pub fn is_type_known(&self) -> bool {
        match &self.0.kind {
            ArgTypeKind::ArrayArg(value) => value.is_type_known(),
            ArgTypeKind::UnknownArg(value) => value.is_type_known(),
            _ => true, // KnownType.isTypeKnown
        }
    }

    pub fn get_primitive_type(&self) -> Option<PrimitiveType> {
        match &self.0.kind {
            ArgTypeKind::PrimitiveArg(value) => Some(value.get_primitive_type()),
            ArgTypeKind::ArrayArg(value) => Some(value.get_primitive_type()),
            ArgTypeKind::UnknownArg(_) => None,
            _ => Some(self.object_base().expect("ClassCastException: ObjectType").get_primitive_type()),
        }
    }

    pub fn is_primitive(&self) -> bool {
        match &self.0.kind {
            ArgTypeKind::PrimitiveArg(value) => value.is_primitive(),
            _ => false,
        }
    }

    pub fn get_object(&self) -> JStr {
        self.get_object_ref().clone()
    }

    /// Borrowing `getObject()` (same exception for non-object kinds).
    pub fn get_object_ref(&self) -> &JStr {
        if let Some(value) = self.object_base() {
            return &value.obj_name;
        }
        let class = match &self.0.kind {
            ArgTypeKind::PrimitiveArg(_) => "class jadx.core.dex.instructions.args.ArgType$PrimitiveArg",
            ArgTypeKind::ArrayArg(_) => "class jadx.core.dex.instructions.args.ArgType$ArrayArg",
            ArgTypeKind::UnknownArg(_) => "class jadx.core.dex.instructions.args.ArgType$UnknownArg",
            _ => unreachable!(),
        };
        let mut message = JStrBuilder::new();
        message.append_str("ArgType.getObject(), call class: ").append_str(class);
        throw(JavaThrowable::new(&UNSUPPORTED_OPERATION_EXCEPTION, message.build()));
    }

    pub fn is_object(&self) -> bool {
        self.object_base().map_or(false, ObjectType::is_object)
    }

    pub fn is_generic(&self) -> bool {
        match &self.0.kind {
            ArgTypeKind::WildcardType(value) => value.is_generic(),
            ArgTypeKind::GenericObject(value) => value.is_generic(),
            ArgTypeKind::OuterGenericObject(value) => value.is_generic(),
            _ => false,
        }
    }

    pub fn is_generic_type(&self) -> bool {
        match &self.0.kind {
            ArgTypeKind::GenericType(value) => value.is_generic_type(),
            _ => false,
        }
    }

    pub fn get_generic_types(&self) -> Option<&JList<ArgType>> {
        match &self.0.kind {
            ArgTypeKind::GenericObject(value) => Some(value.get_generic_types()),
            ArgTypeKind::OuterGenericObject(value) => value.get_generic_types(),
            _ => None,
        }
    }

    pub fn get_extend_types(&self) -> JList<ArgType> {
        match &self.0.kind {
            ArgTypeKind::GenericType(value) => value.get_extend_types(),
            _ => JList::empty_list(), // Collections.emptyList()
        }
    }

    pub fn set_extend_types(&self, extend_types: JList<ArgType>) {
        if let ArgTypeKind::GenericType(value) = &self.0.kind {
            value.set_extend_types(extend_types);
        }
    }

    pub fn get_wildcard_type(&self) -> Option<ArgType> {
        match &self.0.kind {
            ArgTypeKind::WildcardType(value) => Some(value.get_wildcard_type()),
            _ => None,
        }
    }

    pub fn get_wildcard_bound(&self) -> Option<WildcardBound> {
        match &self.0.kind {
            ArgTypeKind::WildcardType(value) => Some(value.get_wildcard_bound()),
            _ => None,
        }
    }

    pub fn is_wildcard(&self) -> bool {
        match &self.0.kind {
            ArgTypeKind::WildcardType(value) => value.is_wildcard(),
            _ => false,
        }
    }

    pub fn get_outer_type(&self) -> Option<ArgType> {
        match &self.0.kind {
            ArgTypeKind::OuterGenericObject(value) => Some(value.get_outer_type()),
            _ => None,
        }
    }

    pub fn get_inner_type(&self) -> Option<ArgType> {
        match &self.0.kind {
            ArgTypeKind::OuterGenericObject(value) => Some(value.get_inner_type()),
            _ => None,
        }
    }

    pub fn is_array(&self) -> bool {
        match &self.0.kind {
            ArgTypeKind::ArrayArg(value) => value.is_array(),
            _ => false,
        }
    }

    pub fn get_array_dimension(&self) -> i32 {
        match &self.0.kind {
            ArgTypeKind::ArrayArg(value) => value.get_array_dimension(),
            _ => 0,
        }
    }

    pub fn get_array_element(&self) -> Option<ArgType> {
        match &self.0.kind {
            ArgTypeKind::ArrayArg(value) => Some(value.get_array_element()),
            _ => None,
        }
    }

    pub fn get_array_root_element(&self) -> ArgType {
        match &self.0.kind {
            ArgTypeKind::ArrayArg(value) => value.get_array_root_element(),
            _ => self.clone(),
        }
    }

    pub fn contains(&self, type_: PrimitiveType) -> bool {
        match &self.0.kind {
            ArgTypeKind::UnknownArg(value) => value.contains(type_),
            _ => self.get_primitive_type() == Some(type_), // KnownType.contains
        }
    }

    pub fn select_first(&self) -> Option<ArgType> {
        match &self.0.kind {
            ArgTypeKind::ArrayArg(value) => value.select_first(),
            ArgTypeKind::UnknownArg(value) => value.select_first(),
            _ => None, // KnownType.selectFirst
        }
    }

    pub fn get_possible_types(&self) -> &[PrimitiveType] {
        match &self.0.kind {
            ArgTypeKind::ArrayArg(value) => value.get_possible_types(),
            ArgTypeKind::UnknownArg(value) => value.get_possible_types(),
            _ => EMPTY_POSSIBLES, // KnownType.getPossibleTypes
        }
    }
}

pub fn is_cast_needed(root: &RootNode, from: &ArgType, to: &ArgType) -> bool {
    if from == to {
        return false;
    }
    let result = root.get_type_compare().get_ref().compare_types_arg_type_arg_type(root, from, to);
    !result.is_narrow()
}

pub fn is_instance_of(root: &RootNode, type_: &ArgType, of: &ArgType) -> bool {
    if type_ == of {
        return true;
    }
    if !type_.is_object() || !of.is_object() {
        return false;
    }
    root.get_clsp().is_implements(&type_.get_object(), &of.get_object())
}

impl ArgType {
    /// `getObject().hashCode()` for an object type. Java's `ObjectType` constructor stores
    /// `this.hash = objName.hashCode()` (objName is final), so for that kind the stored hash is
    /// the value; other kinds compute it.
    pub fn object_name_java_hash(&self) -> i32 {
        match &self.0.kind {
            ArgTypeKind::ObjectType(value) => {
                debug_assert_eq!(self.0.hash, value.obj_name.java_hash());
                self.0.hash
            }
            _ => self.get_object_ref().java_hash(),
        }
    }
}

pub fn is_cls_known(root: &RootNode, cls: &ArgType) -> bool {
    if cls.is_object() {
        return root.get_clsp().is_cls_known(&cls.get_object());
    }
    false
}

impl ArgType {
    pub fn can_be_object(&self) -> bool {
        self.is_object() || (!self.is_type_known() && self.contains(PrimitiveType::OBJECT))
    }

    pub fn can_be_array(&self) -> bool {
        self.is_array() || (!self.is_type_known() && self.contains(PrimitiveType::ARRAY))
    }

    pub fn can_be_primitive(&self, primitive_type: PrimitiveType) -> bool {
        (self.is_primitive() && self.get_primitive_type() == Some(primitive_type))
            || (!self.is_type_known() && self.contains(primitive_type))
    }

    pub fn can_be_any_number(&self) -> bool {
        if self.is_primitive() {
            return !self.get_primitive_type().expect("NPE: primitive type").is_object_or_array();
        }
        for primitive_type in self.get_possible_types() {
            if !primitive_type.is_object_or_array() {
                return true;
            }
        }
        false
    }
}

pub fn convert_from_primitive_type(primitive_type: PrimitiveType) -> ArgType {
    match primitive_type {
        PrimitiveType::BOOLEAN => BOOLEAN.clone(),
        PrimitiveType::CHAR => CHAR.clone(),
        PrimitiveType::BYTE => BYTE.clone(),
        PrimitiveType::SHORT => SHORT.clone(),
        PrimitiveType::INT => INT.clone(),
        PrimitiveType::FLOAT => FLOAT.clone(),
        PrimitiveType::LONG => LONG.clone(),
        PrimitiveType::DOUBLE => DOUBLE.clone(),
        PrimitiveType::OBJECT => OBJECT.clone(),
        PrimitiveType::ARRAY => OBJECT_ARRAY.clone(),
        PrimitiveType::VOID => VOID.clone(),
    }
    // Java's fallback OBJECT after the exhaustive enum switch is unreachable.
}

/// Java `parse(String)` at a site whose argument can be null (`IMethodProto.getReturnType()` of a
/// dex proto with a NO_INDEX return type): null throws `Failed to parse type string: null`.
pub fn parse_string_nullable(type_: Option<&JStr>) -> ArgType {
    match type_ {
        Some(type_) => parse_string(type_),
        None => throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, JStr::from("Failed to parse type string: null"))),
    }
}

pub fn parse_string(type_: &JStr) -> ArgType {
    // JAVA: type == null: see parse_string_nullable for the callers that can pass null
    if type_.is_empty() {
        let mut message = JStrBuilder::new();
        message.append_str("Failed to parse type string: ").append(type_);
        throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
    }
    let f = type_.char_at(0);
    match f {
        0x4c => object(type_),
        0x54 => generic_type_string(&type_.substring(1, (type_.len_utf16() as i32).wrapping_sub(1))),
        0x5b => array_arg_type(&parse_string(&type_.substring_from(1))),
        _ => {
            if type_.len_utf16() != 1 {
                let mut message = JStrBuilder::new();
                message.append_str("Unknown type string: \"").append(type_).append_char(b'"' as u16);
                throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
            }
            parse_char(f)
        }
    }
}

pub fn parse_char(f: u16) -> ArgType {
    match f {
        0x5a => BOOLEAN.clone(),
        0x42 => BYTE.clone(),
        0x43 => CHAR.clone(),
        0x53 => SHORT.clone(),
        0x49 => INT.clone(),
        0x4a => LONG.clone(),
        0x46 => FLOAT.clone(),
        0x44 => DOUBLE.clone(),
        0x56 => VOID.clone(),
        _ => {
            let mut message = JStrBuilder::new();
            message.append_str("Unknown type char: '").append_char(f).append_str("' (0x")
                .append_str(&int_to_hex_string(f as i32)).append_char(b')' as u16);
            throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
        }
    }
}

impl ArgType {
    pub fn get_reg_count(&self) -> i32 {
        if self.is_primitive() {
            let type_ = self.get_primitive_type();
            if type_ == Some(PrimitiveType::LONG) || type_ == Some(PrimitiveType::DOUBLE) {
                return 2;
            } else {
                return 1;
            }
        }
        if !self.is_type_known() {
            return 0;
        }
        1
    }

    pub fn contains_generic(&self) -> bool {
        if self.is_generic() || self.is_generic_type() {
            return true;
        }
        if self.is_array() {
            let array_element = self.get_array_element();
            if let Some(array_element) = array_element {
                return array_element.contains_generic();
            }
        }
        false
    }

    pub fn contains_type_variable(&self) -> bool {
        if self.is_generic_type() {
            return true;
        }
        let wildcard_type = self.get_wildcard_type();
        if let Some(wildcard_type) = wildcard_type {
            return wildcard_type.contains_type_variable();
        }
        if self.is_generic() {
            let generic_types = self.get_generic_types();
            if let Some(generic_types) = generic_types {
                for generic_type in generic_types.iter() {
                    if generic_type.contains_type_variable() {
                        return true;
                    }
                }
            }
            let outer_type = self.get_outer_type();
            if let Some(outer_type) = outer_type {
                return outer_type.contains_type_variable();
            }
            return false;
        }
        if self.is_array() {
            let array_element = self.get_array_element();
            if let Some(array_element) = array_element {
                return array_element.contains_type_variable();
            }
        }
        false
    }

    pub fn is_void(&self) -> bool {
        self.is_primitive() && self.get_primitive_type() == Some(PrimitiveType::VOID)
    }

    /// Recursively visit all subtypes; return Some to exit early.
    pub fn visit_types<R>(&self, visitor: &mut impl FnMut(&ArgType) -> Option<R>) -> Option<R> {
        let r = visitor(self);
        if r.is_some() {
            return r;
        }
        if self.is_array() {
            let array_element = self.get_array_element();
            if let Some(array_element) = array_element {
                return array_element.visit_types(visitor);
            }
        }
        let wildcard_type = self.get_wildcard_type();
        if let Some(wildcard_type) = wildcard_type {
            let res = wildcard_type.visit_types(visitor);
            if res.is_some() {
                return res;
            }
        }
        if self.is_generic() {
            let generic_types = self.get_generic_types();
            if let Some(generic_types) = generic_types {
                for generic_type in generic_types.iter() {
                    let res = generic_type.visit_types(visitor);
                    if res.is_some() {
                        return res;
                    }
                }
            }
        }
        None
    }
}

pub fn try_to_resolve_class_alias_root_node_arg_type(root: &mut RootNode, type_: &ArgType) -> ArgType {
    if type_.is_generic_type() {
        return type_.clone();
    }
    if type_.is_array() {
        let root_type = type_.get_array_root_element();
        let alias_type = try_to_resolve_class_alias_root_node_arg_type(root, &root_type);
        if alias_type.same(&root_type) {
            return type_.clone();
        }
        return array_arg_type_int(&alias_type, type_.get_array_dimension());
    }
    if type_.is_object() {
        let wildcard_type = type_.get_wildcard_type();
        if let Some(wildcard_type) = wildcard_type {
            let resolved = try_to_resolve_class_alias_root_node_arg_type(root, &wildcard_type);
            return WildcardType::new(&resolved, type_.get_wildcard_bound().expect("NPE: wildcard bound"));
        }
        let cls_info = class_info::from_name(root, &type_.get_object());
        let base_type = if ClassInfo::has_alias(root, cls_info) {
            object(&ClassInfo::get_alias_full_name(root, cls_info))
        } else {
            type_.clone()
        };
        if !type_.is_generic() {
            return base_type;
        }
        let generic_types = type_.get_generic_types();
        if let Some(generic_types) = generic_types {
            return GenericObject::new(&base_type.get_object(),
                try_to_resolve_class_alias_root_node_list(root, generic_types));
        }
    }
    type_.clone()
}

pub fn try_to_resolve_class_alias_root_node_list(root: &mut RootNode, types: &JList<ArgType>) -> JList<ArgType> {
    list_utils::map(types, |t| try_to_resolve_class_alias_root_node_arg_type(root, t))
}

impl ArgType {
    pub fn to_jstring(&self) -> JStr {
        // ArgType.toString's base text is "ARG_TYPE"; every concrete kind overrides it.
        match &self.0.kind {
            ArgTypeKind::PrimitiveArg(value) => value.to_jstring(),
            ArgTypeKind::ObjectType(value) => value.to_jstring(),
            ArgTypeKind::GenericType(value) => value.to_jstring(),
            ArgTypeKind::WildcardType(value) => value.to_jstring(),
            ArgTypeKind::GenericObject(value) => value.to_jstring(),
            ArgTypeKind::OuterGenericObject(value) => value.to_jstring(),
            ArgTypeKind::ArrayArg(value) => value.to_jstring(),
            ArgTypeKind::UnknownArg(value) => value.to_jstring(),
        }
    }

    pub fn java_hash(&self) -> i32 {
        self.0.hash
    }

    fn internal_equals(&self, obj: &Self) -> bool {
        match (&self.0.kind, &obj.0.kind) {
            (ArgTypeKind::PrimitiveArg(this), ArgTypeKind::PrimitiveArg(other)) => this.internal_equals(other),
            (ArgTypeKind::ObjectType(this), ArgTypeKind::ObjectType(other)) => this.internal_equals(other),
            (ArgTypeKind::GenericType(this), ArgTypeKind::GenericType(other)) => this.internal_equals(other),
            (ArgTypeKind::WildcardType(this), ArgTypeKind::WildcardType(other)) => this.internal_equals(other),
            (ArgTypeKind::GenericObject(this), ArgTypeKind::GenericObject(other)) => this.internal_equals(other),
            (ArgTypeKind::OuterGenericObject(this), ArgTypeKind::OuterGenericObject(other)) => this.internal_equals(other),
            (ArgTypeKind::ArrayArg(this), ArgTypeKind::ArrayArg(other)) => this.internal_equals(other),
            (ArgTypeKind::UnknownArg(this), ArgTypeKind::UnknownArg(other)) => this.internal_equals(other),
            _ => panic!("ClassCastException: ArgType.internalEquals"),
        }
    }

    pub fn java_equals(&self, obj: Option<&Self>) -> bool {
        if obj.is_some_and(|obj| self.same(obj)) {
            return true;
        }
        let Some(obj) = obj else {
            return false;
        };
        if self.0.hash != obj.java_hash() {
            return false;
        }
        if std::mem::discriminant(&self.0.kind) != std::mem::discriminant(&obj.0.kind) {
            return false;
        }
        self.internal_equals(obj)
    }
}

impl PartialEq for ArgType {
    fn eq(&self, other: &Self) -> bool {
        self.java_equals(Some(other))
    }
}

impl Eq for ArgType {}

impl std::hash::Hash for ArgType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i32(self.0.hash);
    }
}

crate::java_to_string_no_cx!(ArgType);

impl JavaHash for ArgType {
    fn java_hash(&self) -> i32 {
        ArgType::java_hash(self)
    }
}

impl fmt::Display for ArgType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.to_jstring(), f)
    }
}

impl fmt::Debug for ArgType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.to_jstring(), f)
    }
}

impl JavaEnum for WildcardBound {
    const VALUES: &'static [Self] = &[Self::EXTENDS, Self::UNBOUND, Self::SUPER];

    fn ordinal(self) -> usize {
        self as usize
    }
}
