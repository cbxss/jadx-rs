// Ported from jadx-core/src/main/java/jadx/core/dex/info/ConstStorage.java

use crate::api::jadx_args::JadxArgs;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassId, FieldId};
use crate::java::util::{ConcurrentHashMap, HashMap, HashSet};
use crate::java::{JStr, JStrBuilder, JavaBoxed, JavaHash};

// OWNERSHIP.tsv requires JavaBoxed and ConcurrentHashMap, neither of which is
// supplied by the frozen shared core. Operations needing their missing contracts
// are explicit todos below; do not replace boxed equality or the concurrent map
// with a per-file implementation.

/// PORTING.md: a collection key captures Java equals/hashCode, not arena identity.
/// ClassNode.equals/hashCode delegate to ClassInfo, whose immutable type is the key.
#[derive(Clone, PartialEq, Eq)]
struct ClassNodeKey {
    type_: ArgType,
}

impl ClassNodeKey {
    fn new(root: &RootNode, cls: ClassId) -> Self {
        Self { type_: ClassInfo::get_type(root, ClassNode::get_class_info(root, cls)) }
    }
}

impl JavaHash for ClassNodeKey {
    fn java_hash(&self) -> i32 {
        self.type_.java_hash()
    }
}

/// Java private static final nested class ValueStorage.
struct ValueStorage {
    values: ConcurrentHashMap<JavaBoxed, FieldInfoRef>,
    duplicates: HashSet<JavaBoxed>,
}

impl ValueStorage {
    /// The implicit constructor runs the Java field initializers in declaration order.
    fn new() -> Self {
        Self {
            values: todo!("needs crate::java::util::ConcurrentHashMap: ConstStorage.java:22: new ConcurrentHashMap with boxed-literal keys"),
            duplicates: HashSet::new(),
        }
    }

    fn get_values(&self) -> &ConcurrentHashMap<JavaBoxed, FieldInfoRef> {
        &self.values
    }

    fn get(&self, key: &JavaBoxed) -> Option<FieldInfoRef> {
        // JAVA: return values.get(key);
        todo!("needs crate::java::util::ConcurrentHashMap: ConstStorage.java:30: get(key), preserving the FieldInfoRef handle")
    }

    /// Returns true if this value is duplicated.
    fn put(&mut self, value: JavaBoxed, fld: FieldInfoRef) -> bool {
        if self.duplicates.contains(&value) {
            // JAVA: values.remove(value);
            let _: Option<FieldInfoRef> = todo!("needs crate::java::util::ConcurrentHashMap: ConstStorage.java:38: remove(value)");
            return true;
        }
        // JAVA: IFieldInfoRef prev = values.put(value, fld);
        let prev: Option<FieldInfoRef> = todo!("needs crate::java::util::ConcurrentHashMap: ConstStorage.java:41: put(value, fld), returning the previous field");
        if prev.is_some() {
            // JAVA: values.remove(value);
            let _: Option<FieldInfoRef> = todo!("needs crate::java::util::ConcurrentHashMap: ConstStorage.java:43: remove(value)");
            self.duplicates.add(value);
            return true;
        }
        false
    }

    pub fn contains(&self, value: &JavaBoxed) -> bool {
        self.duplicates.contains(value)
            || todo!("needs crate::java::util::ConcurrentHashMap: ConstStorage.java:51: containsKey(value)")
    }

    fn remove_for_cls(&mut self, root: &RootNode, cls: ClassId) {
        // JAVA: values.entrySet().removeIf(entry -> { ... });
        // Keep the predicate separate until the shared concurrent-map traversal
        // contract is supplied; HashMap iteration is not a substitute for it.
        let remove_entry = |_key: &JavaBoxed, field: &FieldInfoRef| -> bool {
            if let FieldInfoRef::FieldNode(field) = field {
                return ClassNode::java_equals(root, FieldNode::get_parent_class(root, *field), cls);
            }
            false
        };
        let _: () = todo!("needs crate::java::util::ConcurrentHashMap: ConstStorage.java:55: entrySet().removeIf using remove_entry, leaving duplicates unchanged");
    }
}

pub struct ConstStorage {
    replace_enabled: bool,
    global_values: ValueStorage,
    // OWNERSHIP.tsv names ClassId here. PORTING.md requires the immutable value
    // key because ClassNode has Java value equality (including duplicate nodes).
    classes: HashMap<ClassNodeKey, ValueStorage>,
    resources_names: HashMap<i32, JStr>,
}

impl ConstStorage {
    pub fn new(args: &JadxArgs) -> Self {
        let global_values = ValueStorage::new();
        let classes = HashMap::new();
        let resources_names = HashMap::new();
        let replace_enabled = args.is_replace_consts();
        Self { replace_enabled, global_values, classes, resources_names }
    }

    pub fn add_const_field(&mut self, root: &RootNode, fld: FieldId, value: JavaBoxed, is_public: bool) {
        if is_public {
            self.add_global_const_field(FieldInfoRef::FieldNode(fld), value);
        } else {
            let cls = FieldNode::get_parent_class(root, fld);
            self.get_cls_values(root, cls).put(value, FieldInfoRef::FieldNode(fld));
        }
    }

    pub fn add_global_const_field(&mut self, fld: FieldInfoRef, value: JavaBoxed) {
        self.global_values.put(value, fld);
    }

    pub fn remove_for_class(&mut self, root: &RootNode, cls: ClassId) {
        self.classes.remove(&ClassNodeKey::new(root, cls));
        self.global_values.remove_for_cls(root, cls);
    }

    fn get_cls_values(&mut self, root: &RootNode, cls: ClassId) -> &mut ValueStorage {
        self.classes.compute_if_absent(ClassNodeKey::new(root, cls), |_| ValueStorage::new())
    }

    pub fn get_const_field(
        &self,
        root: &mut RootNode,
        cls: ClassId,
        value: &JavaBoxed,
        search_global: bool,
    ) -> Option<FieldInfoRef> {
        if !self.replace_enabled {
            return None;
        }
        // JAVA: RootNode root = cls.root(); supplied explicitly by the calling convention.
        // JAVA: if (value instanceof Integer) { ... (Integer) value ... }
        let integer: Option<i32> = todo!("needs crate::java::JavaBoxed: ConstStorage.java:101: test for exactly Integer and unbox, without accepting Long or another numeric wrapper");
        if let Some(integer) = integer {
            let r_field = self.get_resource_field(integer, root);
            if let Some(r_field) = r_field {
                return Some(FieldInfoRef::FieldNode(r_field));
            }
        }
        let found_in_global = self.global_values.contains(value);
        if found_in_global && !search_global {
            return None;
        }
        let mut current = Some(cls);
        while let Some(current_cls) = current {
            let class_values = self.classes.get(&ClassNodeKey::new(root, current_cls));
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
            return self.global_values.get(value);
        }
        None
    }

    fn get_resource_field(&self, value: i32, root: &mut RootNode) -> Option<FieldId> {
        let str_ = self.resources_names.get(&value);
        if str_.is_none() {
            return None;
        }
        let str_ = str_.expect("NPE: resource name").clone();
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
                return ClassNode::search_field_by_name(root, inner_class, field_name);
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

    pub fn get_const_field_by_literal_arg(
        &self,
        cx: &mut Ctx,
        cls: ClassId,
        arg: ArgId,
    ) -> Option<FieldInfoRef> {
        if !self.replace_enabled {
            return None;
        }
        let type_ = cx.body().args[arg].typed.get_type().expect("NPE: LiteralArg.type").get_primitive_type();
        if type_.is_none() {
            return None;
        }
        let literal = LiteralArg::get_literal(cx, arg);
        match type_.expect("NPE: primitive type") {
            PrimitiveType::BOOLEAN => {
                let value = literal == 1;
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:171: box Boolean(value)");
                self.get_const_field(cx.root, cls, &boxed, false)
            }
            PrimitiveType::CHAR => {
                let value = literal as u16;
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:173: box Character(value)");
                self.get_const_field(cx.root, cls, &boxed, literal.wrapping_abs() > 10)
            }
            PrimitiveType::BYTE => {
                let value = literal as i8;
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:175: box Byte(value)");
                self.get_const_field(cx.root, cls, &boxed, literal.wrapping_abs() > 10)
            }
            PrimitiveType::SHORT => {
                let value = literal as i16;
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:177: box Short(value)");
                self.get_const_field(cx.root, cls, &boxed, literal.wrapping_abs() > 100)
            }
            PrimitiveType::INT => {
                let value = literal as i32;
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:179: box Integer(value)");
                self.get_const_field(cx.root, cls, &boxed, literal.wrapping_abs() > 100)
            }
            PrimitiveType::LONG => {
                let value = literal;
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:181: box Long(value)");
                self.get_const_field(cx.root, cls, &boxed, literal.wrapping_abs() > 1000)
            }
            PrimitiveType::FLOAT => {
                let f = f32::from_bits(literal as i32 as u32);
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:184: box Float(f), with canonical-NaN and signed-zero equality");
                // Float.compare(f, +0.0f) == 0 holds exactly for positive-zero bits.
                self.get_const_field(cx.root, cls, &boxed, f.to_bits() == 0)
            }
            PrimitiveType::DOUBLE => {
                let d = f64::from_bits(literal as u64);
                let boxed: JavaBoxed = todo!("needs crate::java::JavaBoxed: ConstStorage.java:187: box Double(d), with canonical-NaN and signed-zero equality");
                // Double.compare(d, +0.0d) == 0 holds exactly for positive-zero bits.
                self.get_const_field(cx.root, cls, &boxed, d.to_bits() == 0)
            }
            _ => None,
        }
    }

    pub fn set_resources_names(&mut self, resources_names: HashMap<i32, JStr>) {
        self.resources_names = resources_names;
    }

    pub fn get_resources_names(&self) -> &HashMap<i32, JStr> {
        &self.resources_names
    }

    pub fn get_global_const_fields(&self) -> &ConcurrentHashMap<JavaBoxed, FieldInfoRef> {
        self.global_values.get_values()
    }

    pub fn is_replace_enabled(&self) -> bool {
        self.replace_enabled
    }
}
