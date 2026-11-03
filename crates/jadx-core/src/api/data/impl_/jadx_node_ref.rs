// Ported from jadx-core/src/main/java/jadx/api/data/impl/JadxNodeRef.java

use std::cmp::Ordering;

use crate::api::data::i_java_node_ref::{IJavaNodeRef, RefType};
use crate::api::java_class::JavaClass;
use crate::api::java_field::JavaField;
use crate::api::java_method::JavaMethod;
use crate::api::java_node::JavaNode;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, FieldId, MethodId};
use crate::java::hash::{identity_hash_stand_in, objects_hash};
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public static @Nullable JadxNodeRef forJavaNode(JavaNode javaNode)`.
///
/// `javaNode instanceof JavaClass/JavaMethod/JavaField` + cast: the `JavaNode` trait object cannot
/// be downcast to the concrete implementor, so the kind is read from `getCodeNodeRef()` (each of
/// these implementors returns its own node: `JavaClass` -> `cls`, `JavaMethod` -> `mth`,
/// `JavaField` -> `field`; `JavaPackage` / `JavaVariable` return other kinds and fall to `null`).
/// The bodies of `forCls(JavaClass)` / `forMth` / `forFld` are then evaluated on the same data:
/// `getClassNode()` / `getMethodNode()` / `getFieldNode()` are the IDs in the `CodeNodeRef`, and
/// `getDeclaringClass()` is the `JavaNode` trait getter (returns `parent` for methods and fields).
pub fn for_java_node(root: &RootNode, java_node: &dyn JavaNode) -> Option<JadxNodeRef> {
	match java_node.get_code_node_ref() {
		CodeNodeRef::Class(cls) => {
			// forCls((JavaClass) javaNode)
			return Some(JadxNodeRef::new_ref_type_string_string(
				RefType::CLASS,
				get_class_ref_str_for_node(root, cls),
				None,
			));
		}
		CodeNodeRef::Method(mth) => {
			// forMth((JavaMethod) javaNode)
			let decl_cls = JavaNode::get_declaring_class(java_node)
				.expect("NullPointerException: JavaMethod.getDeclaringClass() is never null");
			return Some(for_mth_parts(root, decl_cls, mth));
		}
		CodeNodeRef::Field(fld) => {
			// forFld((JavaField) javaNode)
			let decl_cls = JavaNode::get_declaring_class(java_node)
				.expect("NullPointerException: JavaField.getDeclaringClass() is never null");
			return Some(for_fld_parts(root, decl_cls, fld));
		}
		_ => {}
	}
	None
}

/// Java `public static JadxNodeRef forCls(JavaClass cls)`.
pub fn for_cls_java_class(root: &RootNode, cls: &JavaClass) -> JadxNodeRef {
	JadxNodeRef::new_ref_type_string_string(RefType::CLASS, get_class_ref_str(root, cls), None)
}

/// Java `public static JadxNodeRef forCls(String clsFullName)`.
pub fn for_cls_string(cls_full_name: JStr) -> JadxNodeRef {
	JadxNodeRef::new_ref_type_string_string(RefType::CLASS, cls_full_name, None)
}

/// Java `public static JadxNodeRef forMth(JavaMethod mth)`.
pub fn for_mth(root: &RootNode, mth: &JavaMethod) -> JadxNodeRef {
	let decl_cls = JavaNode::get_declaring_class(mth)
		.expect("NullPointerException: JavaMethod.getDeclaringClass() is never null");
	for_mth_parts(root, decl_cls, mth.get_method_node())
}

/// Body of `forMth`, shared with `forJavaNode` (see there).
fn for_mth_parts(root: &RootNode, decl_cls: &JavaClass, mth_node: MethodId) -> JadxNodeRef {
	JadxNodeRef::new_ref_type_string_string(
		RefType::METHOD,
		get_class_ref_str(root, decl_cls),
		Some(MethodInfo::get_short_id(root, MethodNode::get_method_info(root, mth_node)).clone()),
	)
}

/// Java `public static JadxNodeRef forFld(JavaField fld)`.
pub fn for_fld(root: &RootNode, fld: &JavaField) -> JadxNodeRef {
	let decl_cls = JavaNode::get_declaring_class(fld)
		.expect("NullPointerException: JavaField.getDeclaringClass() is never null");
	for_fld_parts(root, decl_cls, fld.get_field_node())
}

/// Body of `forFld`, shared with `forJavaNode` (see there).
fn for_fld_parts(root: &RootNode, decl_cls: &JavaClass, fld_node: FieldId) -> JadxNodeRef {
	JadxNodeRef::new_ref_type_string_string(
		RefType::FIELD,
		get_class_ref_str(root, decl_cls),
		Some(FieldInfo::get_short_id(root, FieldNode::get_field_info(root, fld_node))),
	)
}

/// Java `public static JadxNodeRef forPkg(String pkgFullName)`.
pub fn for_pkg(pkg_full_name: JStr) -> JadxNodeRef {
	JadxNodeRef::new_ref_type_string_string(RefType::PKG, pkg_full_name, Some(JStr::from("")))
}

/// Java `private static String getClassRefStr(JavaClass cls)`.
fn get_class_ref_str(root: &RootNode, cls: &JavaClass) -> JStr {
	get_class_ref_str_for_node(root, cls.get_class_node())
}

/// `cls.getClassNode().getClassInfo().getRawName()` from the `ClassNode` (used by `forJavaNode`).
fn get_class_ref_str_for_node(root: &RootNode, cls_node: ClassId) -> JStr {
	ClassInfo::get_raw_name(root, ClassNode::get_class_info(root, cls_node)).clone()
}

/// Java `public class JadxNodeRef implements IJavaNodeRef`.
///
/// TYPES.tsv: value scope, `java` equality. Fields per OWNERSHIP.tsv: `refType` / `declClass` are
/// `Option` (null after the json-deserialization ctor), `shortId` is `@Nullable`.
#[derive(Clone, Debug)]
pub struct JadxNodeRef {
	ref_type: Option<RefType>,
	decl_class: Option<JStr>,
	short_id: Option<JStr>,
}

impl JadxNodeRef {
	/// Java `public JadxNodeRef(RefType refType, String declClass, @Nullable String shortId)`.
	pub fn new_ref_type_string_string(ref_type: RefType, decl_class: JStr, short_id: Option<JStr>) -> JadxNodeRef {
		JadxNodeRef {
			ref_type: Some(ref_type),
			decl_class: Some(decl_class),
			short_id,
		}
	}

	/// Java `public JadxNodeRef()` — for json deserialization.
	pub fn new() -> JadxNodeRef {
		JadxNodeRef {
			ref_type: None,
			decl_class: None,
			short_id: None,
		}
	}

	/// Java `getType()`.
	pub fn get_type(&self) -> Option<RefType> {
		self.ref_type
	}

	/// Java `setRefType(RefType refType)`.
	pub fn set_ref_type(&mut self, ref_type: RefType) {
		self.ref_type = Some(ref_type);
	}

	/// Java `getDeclaringClass()`.
	pub fn get_declaring_class(&self) -> Option<JStr> {
		self.decl_class.clone()
	}

	/// Java `setDeclClass(String declClass)`.
	pub fn set_decl_class(&mut self, decl_class: JStr) {
		self.decl_class = Some(decl_class);
	}

	/// Java `@Nullable getShortId()`.
	pub fn get_short_id(&self) -> Option<JStr> {
		self.short_id.clone()
	}

	/// Java `setShortId(@Nullable String shortId)`.
	pub fn set_short_id(&mut self, short_id: Option<JStr>) {
		self.short_id = short_id;
	}

	/// Java `compareTo(@NotNull IJavaNodeRef other)` = `COMPARATOR.compare(this, other)` where
	/// `COMPARATOR = Comparator.comparing(IJavaNodeRef::getType)
	///     .thenComparing(IJavaNodeRef::getDeclaringClass).thenComparing(IJavaNodeRef::getShortId)`.
	/// `Comparator.comparing` calls `a.compareTo(b)` on the keys: a null key on either side NPEs.
	pub fn compare_to(&self, other: &dyn IJavaNodeRef) -> i32 {
		comparator_compare(self, other)
	}

	/// Java `hashCode()` = `Objects.hash(refType, declClass, shortId)`. `RefType.hashCode()` is the
	/// identity hash (`identity_hash_stand_in(ordinal)`); null -> 0.
	pub fn hash_code(&self) -> i32 {
		objects_hash(&[
			match self.ref_type {
				Some(t) => identity_hash_stand_in(t.ordinal()),
				None => 0,
			},
			match &self.decl_class {
				Some(s) => s.java_hash(),
				None => 0,
			},
			match &self.short_id {
				Some(s) => s.java_hash(),
				None => 0,
			},
		])
	}

	/// Java `equals(Object o)` against another `JadxNodeRef` (the `this == o` fast path is subsumed
	/// by the field comparison).
	pub fn equals(&self, that: &JadxNodeRef) -> bool {
		self.ref_type == that.ref_type && self.decl_class == that.decl_class && self.short_id == that.short_id
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		// Java `switch (refType)` on a null enum throws NPE.
		match self.ref_type.expect("NullPointerException: switch on null refType") {
			RefType::CLASS | RefType::PKG => {
				// Java returns `declClass` (may be null; callers then see null).
				match &self.decl_class {
					Some(s) => s.clone(),
					None => JStr::from("null"),
				}
			}
			RefType::FIELD | RefType::METHOD => {
				let mut sb = JStrBuilder::new();
				append_nullable(&mut sb, &self.decl_class);
				sb.append_str("->");
				append_nullable(&mut sb, &self.short_id);
				sb.build()
			}
			#[allow(unreachable_patterns)]
			_ => JStr::from("unknown node ref type"),
		}
	}
}

/// String concatenation of a nullable `String` (`"null"` for null).
fn append_nullable(sb: &mut JStrBuilder, s: &Option<JStr>) {
	match s {
		Some(s) => {
			sb.append(s);
		}
		None => {
			sb.append_str("null");
		}
	}
}

/// `Comparable.compareTo` result of a `String` key; only the sign is consumed by callers.
fn ordering_to_i32(o: Ordering) -> i32 {
	match o {
		Ordering::Less => -1,
		Ordering::Equal => 0,
		Ordering::Greater => 1,
	}
}

/// Java `private static final Comparator<IJavaNodeRef> COMPARATOR` applied to `(a, b)`.
fn comparator_compare(a: &dyn IJavaNodeRef, b: &dyn IJavaNodeRef) -> i32 {
	// comparing(IJavaNodeRef::getType): Enum.compareTo = ordinal difference.
	let a_type = a.get_type().expect("NullPointerException: getType() key is null");
	let b_type = b.get_type().expect("NullPointerException: compareTo(null)");
	let res = (a_type.ordinal() as i32).wrapping_sub(b_type.ordinal() as i32);
	if res != 0 {
		return res;
	}
	// thenComparing(IJavaNodeRef::getDeclaringClass)
	let a_decl = a.get_declaring_class().expect("NullPointerException: getDeclaringClass() key is null");
	let b_decl = b.get_declaring_class().expect("NullPointerException: compareTo(null)");
	let res = ordering_to_i32(a_decl.java_cmp(&b_decl));
	if res != 0 {
		return res;
	}
	// thenComparing(IJavaNodeRef::getShortId)
	let a_short = a.get_short_id().expect("NullPointerException: getShortId() key is null");
	let b_short = b.get_short_id().expect("NullPointerException: compareTo(null)");
	ordering_to_i32(a_short.java_cmp(&b_short))
}

impl IJavaNodeRef for JadxNodeRef {
	fn get_type(&self) -> Option<RefType> {
		JadxNodeRef::get_type(self)
	}

	fn get_declaring_class(&self) -> Option<JStr> {
		JadxNodeRef::get_declaring_class(self)
	}

	fn get_short_id(&self) -> Option<JStr> {
		JadxNodeRef::get_short_id(self)
	}

	fn compare_to(&self, other: &dyn IJavaNodeRef) -> i32 {
		JadxNodeRef::compare_to(self, other)
	}

	/// Java `equals(Object o)` through the trait. The `o instanceof JadxNodeRef` check cannot be made
	/// on `&dyn IJavaNodeRef` (see `IJavaNodeRef` docs; DIVERGENCES.md): fields are compared through
	/// the getters.
	fn java_equals(&self, other: &dyn IJavaNodeRef) -> bool {
		self.ref_type == other.get_type()
			&& self.decl_class == other.get_declaring_class()
			&& self.short_id == other.get_short_id()
	}

	fn java_hash(&self) -> i32 {
		self.hash_code()
	}

	fn to_jstring(&self) -> JStr {
		JadxNodeRef::to_jstring(self)
	}
}

impl PartialEq for JadxNodeRef {
	fn eq(&self, other: &JadxNodeRef) -> bool {
		self.equals(other)
	}
}

impl Eq for JadxNodeRef {}

impl JavaHash for JadxNodeRef {
	fn java_hash(&self) -> i32 {
		self.hash_code()
	}
}

crate::java_to_string_no_cx!(JadxNodeRef);
