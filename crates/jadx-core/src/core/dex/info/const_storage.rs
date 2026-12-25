// Ported from jadx-core/src/main/java/jadx/core/dex/info/ConstStorage.java

use crate::api::jadx_args::JadxArgs;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::prepare::add_android_constants;
use crate::core::utils::android::android_resources_map;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassId, FieldId};
use crate::java::util::{ConcurrentHashMap, HashMap, HashSet};
use crate::java::{JStr, JStrBuilder, JavaBoxed, JavaHash};
use std::sync::Arc;

/// PORTING.md: a collection key captures Java equals/hashCode, not arena identity.
/// ClassNode.equals/hashCode delegate to ClassInfo, whose immutable type is the key.
#[derive(Clone, PartialEq, Eq)]
struct ClassNodeKey {
    type_: ArgType,
}

impl ClassNodeKey {
    fn new(root: &RootNode, cls: ClassId) -> Self {
        Self { type_: ClassInfo::get_type(root, ClassNode::get_class_info(root, cls)).clone() }
    }
}

impl JavaHash for ClassNodeKey {
    fn java_hash(&self) -> i32 {
        self.type_.java_hash()
    }
}

/// Lookup by the class type without building a key (PORTING.md 30, K7): `ClassNodeKey`'s
/// equality and hash are exactly its type's, so a borrowed `&ArgType` finds the same entry.
impl std::borrow::Borrow<ArgType> for ClassNodeKey {
    fn borrow(&self) -> &ArgType {
        &self.type_
    }
}

/// Java private static final nested class ValueStorage.
struct ValueStorage {
    values: ConcurrentHashMap<JavaBoxed, FieldInfoRef>,
    duplicates: HashSet<JavaBoxed>,
    /// Not Java: the Android resource constants (`AndroidResourcesMap`) are values of this storage
    /// too. They are looked up in the resource map, not stored in `values`.
    android_constants: bool,
}

impl ValueStorage {
    /// The implicit constructor runs the Java field initializers in declaration order.
    fn new() -> Self {
        Self {
            values: ConcurrentHashMap::new(),
            duplicates: HashSet::new(),
            android_constants: false,
        }
    }

    fn get_values(&self) -> &ConcurrentHashMap<JavaBoxed, FieldInfoRef> {
        &self.values
    }

    fn get(&self, key: &JavaBoxed) -> Option<FieldInfoRef> {
        self.values.get(key).cloned()
    }

    /// The path (`type/name`) of the Android constant with this value, unless another field has the
    /// same value (`put` then made it a duplicate).
    fn get_android_constant(&self, key: &JavaBoxed) -> Option<JStr> {
        if !self.android_constants {
            return None;
        }
        let JavaBoxed::Integer(id) = key else {
            return None;
        };
        let path = android_resources_map::find_res_name(*id)?;
        if self.duplicates.contains(key) {
            return None;
        }
        Some(path)
    }

    /// `put` for every Android constant.
    fn add_android_constants(&mut self) {
        self.android_constants = true;
        // normally empty: `AddAndroidConstants` runs before the passes that add values
        let same: Vec<JavaBoxed> =
            self.values.keys().filter(|&value| self.get_android_constant(value).is_some()).cloned().collect();
        for value in same {
            self.values.remove(&value);
            self.duplicates.add(value);
        }
    }

    /// Returns true if this value is duplicated.
    fn put(&mut self, value: JavaBoxed, fld: FieldInfoRef) -> bool {
        if self.duplicates.contains(&value) {
            self.values.remove(&value);
            return true;
        }
        if self.get_android_constant(&value).is_some() {
            self.duplicates.add(value);
            return true;
        }
        let prev = self.values.insert(value.clone(), fld);
        if prev.is_some() {
            self.values.remove(&value);
            self.duplicates.add(value);
            return true;
        }
        false
    }

    pub fn contains(&self, value: &JavaBoxed) -> bool {
        self.duplicates.contains(value)
            || self.values.contains_key(value)
            || self.get_android_constant(value).is_some()
    }

    fn remove_for_cls(&mut self, root: &RootNode, cls: ClassId) {
        // JAVA: values.entrySet().removeIf(entry -> { ... }); removeIf -> retain (keep = !remove)
        self.values.retain(|_key, field| {
            let remove = if let FieldInfoRef::FieldNode(field) = field {
                ClassNode::java_equals(root, FieldNode::get_parent_class(root, *field), cls)
            } else {
                false
            };
            !remove
        });
    }
}

pub struct ConstStorage {
    replace_enabled: bool,
    global_values: ValueStorage,
    // Keyed by Java ClassNode.equals (TYPES.tsv ClassNode equality `java`) via ClassNodeKey,
    // per PORTING.md "Identity and equality"; OWNERSHIP.tsv still says ClassId (needs override).
    classes: HashMap<ClassNodeKey, ValueStorage>,
    // Java shares this one `Map` object by reference with every `BinaryXMLParser` (`resNames`)
    // and its `ValuesParser`s (`resMap`); `Arc` keeps that aliasing instead of deep copies.
    // Never mutated after `setResourcesNames`, which replaces the reference as Java does.
    resources_names: Arc<HashMap<i32, JStr>>,
    /// Not Java: resource fields `get_resource_field` found, by resource id: the class, the index
    /// in its field list and the field. Valid while the class still has that field there (field
    /// names never change; a reload of the class replaces its fields).
    resource_fields: HashMap<i32, (ClassId, u32, FieldId)>,
}

impl ConstStorage {
    pub fn new(args: &JadxArgs) -> Self {
        let global_values = ValueStorage::new();
        let classes = HashMap::new();
        let resources_names = Arc::new(HashMap::new());
        let replace_enabled = args.is_replace_consts();
        Self { replace_enabled, global_values, classes, resources_names, resource_fields: HashMap::new() }
    }

    // RootNode owns this storage (OWNERSHIP.tsv RootNode.constValues) and every Java
    // caller reaches it via root().getConstValues(); methods that also read root are
    // associated functions on `root`, re-fetching the storage after each root call.
    pub fn add_const_field(root: &mut RootNode, fld: FieldId, value: JavaBoxed, is_public: bool) {
        if is_public {
            root.get_const_values_mut().add_global_const_field(FieldInfoRef::FieldNode(fld), value);
        } else {
            let cls = FieldNode::get_parent_class(root, fld);
            Self::get_cls_values(root, cls).put(value, FieldInfoRef::FieldNode(fld));
        }
    }

    pub fn add_global_const_field(&mut self, fld: FieldInfoRef, value: JavaBoxed) {
        self.global_values.put(value, fld);
    }

    /// Java `AddAndroidConstants.init`: `addGlobalConstField` for every Android constant.
    pub fn add_android_constants(&mut self) {
        self.global_values.add_android_constants();
    }

    /// `globalValues.get(value)`
    fn get_global_value(root: &mut RootNode, value: &JavaBoxed) -> Option<FieldInfoRef> {
        let global_values = &root.get_const_values().global_values;
        if let Some(field) = global_values.get(value) {
            return Some(field);
        }
        let path = global_values.get_android_constant(value)?;
        Some(FieldInfoRef::FieldInfo(add_android_constants::android_const_field(root, &path)))
    }

    pub fn remove_for_class(root: &mut RootNode, cls: ClassId) {
        let key = ClassNodeKey::new(root, cls);
        root.get_const_values_mut().classes.remove(&key);
        // globalValues is taken out of root while removeForCls reads root, then put back.
        let mut global_values = std::mem::replace(&mut root.get_const_values_mut().global_values, ValueStorage::new());
        global_values.remove_for_cls(root, cls);
        root.get_const_values_mut().global_values = global_values;
    }

    fn get_cls_values(root: &mut RootNode, cls: ClassId) -> &mut ValueStorage {
        let key = ClassNodeKey::new(root, cls);
        root.get_const_values_mut().classes.compute_if_absent(key, |_| ValueStorage::new())
    }

    pub fn get_const_field(
        root: &mut RootNode,
        cls: ClassId,
        value: &JavaBoxed,
        search_global: bool,
    ) -> Option<FieldInfoRef> {
        if !root.get_const_values().replace_enabled {
            return None;
        }
        // JAVA: RootNode root = cls.root(); supplied explicitly by the calling convention.
        if let JavaBoxed::Integer(integer) = value {
            let r_field = Self::get_resource_field(*integer, root);
            if let Some(r_field) = r_field {
                return Some(FieldInfoRef::FieldNode(r_field));
            }
        }
        let found_in_global = root.get_const_values().global_values.contains(value);
        if found_in_global && !search_global {
            return None;
        }
        let mut current = Some(cls);
        while let Some(current_cls) = current {
            let cls_type: &ArgType = ClassInfo::get_type(root, ClassNode::get_class_info(root, current_cls));
            let class_values = root.get_const_values().classes.get(cls_type);
            if let Some(class_values) = class_values {
                let field = class_values.get(value);
                if let Some(field) = field {
                    if found_in_global {
                        return None;
                    }
                    return Some(field);
                }
            }
            let parent_class = ClassInfo::get_parent_class(root, ClassNode::get_class_info(root, current_cls));
            if parent_class.is_none() {
                break;
            }
            current = root.resolve_class_class_info(parent_class.expect("NPE: parentClass"));
        }
        if search_global {
            return Self::get_global_value(root, value);
        }
        None
    }

    fn get_resource_field(value: i32, root: &mut RootNode) -> Option<FieldId> {
        if let Some(&(cls, idx, field)) = root.get_const_values().resource_fields.get(&value) {
            if ClassNode::get_fields(root, cls).get(idx as usize) == Some(&field) {
                return Some(field);
            }
        }
        let str_ = root.get_const_values().resources_names.get(&value).cloned();
        if str_.is_none() {
            return None;
        }
        let str_ = str_.expect("NPE: resource name");
        let app_res_class = root.get_app_res_class();
        if app_res_class.is_none() {
            return None;
        }
        let app_res_class = app_res_class.expect("NPE: appResClass");
        // JAVA: str.split("/", 2). A single positive-width separator and a
        // positive limit retain an empty trailing part and leave later slashes.
        let slash = str_.index_of_char('/' as u16);
        let parts = if slash == -1 {
            vec![str_.clone()]
        } else {
            vec![str_.substring(0, slash), str_.substring_from(slash.wrapping_add(1))]
        };
        if parts.len() != 2 {
            return None;
        }
        let type_name = &parts[0];
        let field_name = &parts[1];
        for &inner_class in ClassNode::get_inner_classes(root, app_res_class) {
            if ClassInfo::get_short_name(root, ClassNode::get_class_info(root, inner_class)) == *type_name {
                // JAVA: return innerClass.searchFieldByName(fieldName);
                let fields = ClassNode::get_fields(root, inner_class);
                let idx = fields.iter().position(|&f| FieldNode::get_name(root, f) == *field_name)?;
                let field = fields[idx];
                root.get_const_values_mut().resource_fields.insert(value, (inner_class, idx as u32, field));
                return Some(field);
            }
        }
        let mut warn = JStrBuilder::new();
        warn.append_str("Not found resource field with id: ");
        warn.append_str(&value.to_string());
        warn.append_str(", name: ");
        warn.append(&str_.replace(&JStr::from("/"), &JStr::from(".")));
        ClassNode::add_warn(root, app_res_class, warn.build());
        None
    }

    pub fn get_const_field_by_literal_arg(cx: &mut Ctx, cls: ClassId, arg: ArgId) -> Option<FieldInfoRef> {
        if !cx.root.get_const_values().replace_enabled {
            return None;
        }
        let type_ = InsnArg::get_type(cx, arg).expect("NPE: LiteralArg.type").get_primitive_type();
        if type_.is_none() {
            return None;
        }
        let literal = LiteralArg::get_literal(cx, arg);
        match type_.expect("NPE: primitive type") {
            PrimitiveType::BOOLEAN => {
                let value = literal == 1;
                let boxed = JavaBoxed::Boolean(value);
                Self::get_const_field(&mut *cx.root, cls, &boxed, false)
            }
            PrimitiveType::CHAR => {
                let value = literal as u16;
                let boxed = JavaBoxed::Character(value);
                Self::get_const_field(&mut *cx.root, cls, &boxed, literal.wrapping_abs() > 10)
            }
            PrimitiveType::BYTE => {
                let value = literal as i8;
                let boxed = JavaBoxed::Byte(value);
                Self::get_const_field(&mut *cx.root, cls, &boxed, literal.wrapping_abs() > 10)
            }
            PrimitiveType::SHORT => {
                let value = literal as i16;
                let boxed = JavaBoxed::Short(value);
                Self::get_const_field(&mut *cx.root, cls, &boxed, literal.wrapping_abs() > 100)
            }
            PrimitiveType::INT => {
                let value = literal as i32;
                let boxed = JavaBoxed::Integer(value);
                Self::get_const_field(&mut *cx.root, cls, &boxed, literal.wrapping_abs() > 100)
            }
            PrimitiveType::LONG => {
                let value = literal;
                let boxed = JavaBoxed::Long(value);
                Self::get_const_field(&mut *cx.root, cls, &boxed, literal.wrapping_abs() > 1000)
            }
            PrimitiveType::FLOAT => {
                let f = f32::from_bits(literal as i32 as u32);
                let boxed = JavaBoxed::Float(f);
                // Float.compare(f, +0.0f) == 0 holds exactly for positive-zero bits.
                Self::get_const_field(&mut *cx.root, cls, &boxed, f.to_bits() == 0)
            }
            PrimitiveType::DOUBLE => {
                let d = f64::from_bits(literal as u64);
                let boxed = JavaBoxed::Double(d);
                // Double.compare(d, +0.0d) == 0 holds exactly for positive-zero bits.
                Self::get_const_field(&mut *cx.root, cls, &boxed, d.to_bits() == 0)
            }
            _ => None,
        }
    }

    pub fn set_resources_names(&mut self, resources_names: HashMap<i32, JStr>) {
        self.resources_names = Arc::new(resources_names);
        self.resource_fields.clear();
    }

    pub fn get_resources_names(&self) -> &Arc<HashMap<i32, JStr>> {
        &self.resources_names
    }

    /// Without the Android constants: every caller only looks for fields of the app.
    pub fn get_global_const_fields(&self) -> &ConcurrentHashMap<JavaBoxed, FieldInfoRef> {
        self.global_values.get_values()
    }

    pub fn is_replace_enabled(&self) -> bool {
        self.replace_enabled
    }
}
