// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/JavaAttrType.java

use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JStr, JavaHash};

use super::debuginfo::line_number_table_attr::LineNumberTableAttr;
use super::debuginfo::local_var_types_attr::LocalVarTypesAttr;
use super::debuginfo::local_vars_attr::LocalVarsAttr;
use super::i_java_attribute::IJavaAttribute;
use super::i_java_attribute_reader::IJavaAttributeReader;
use super::stack::stack_map_table_reader::StackMapTableReader;
use super::types::code_attr::{self, CodeAttr};
use super::types::const_value_attr::ConstValueAttr;
use super::types::ignored_attr::IgnoredAttr;
use super::types::java_annotation_default_attr::{self, JavaAnnotationDefaultAttr};
use super::types::java_annotations_attr::JavaAnnotationsAttr;
use super::types::java_bootstrap_methods_attr::JavaBootstrapMethodsAttr;
use super::types::java_exceptions_attr::{self, JavaExceptionsAttr};
use super::types::java_inner_cls_attr::{self, JavaInnerClsAttr};
use super::types::java_method_parameters_attr::{self, JavaMethodParametersAttr};
use super::types::java_param_anns_attr::JavaParamAnnsAttr;
use super::types::java_signature_attr::{self, JavaSignatureAttr};
use super::types::java_source_file_attr::{self, JavaSourceFileAttr};
use super::types::stack_map_table_attr::StackMapTableAttr;

/// The reader field type (Java field `IJavaAttributeReader reader`).
// JAVA: the `XxxAttr.reader()` factories return `impl IJavaAttributeReader` values; the common
// field type is the non-`Sync` `Box<dyn ..>`, so the static table is `thread_local!` (PORTING.md
// resolved question 16).
type AttrReader = Box<dyn IJavaAttributeReader>;

/// Java `public final class JavaAttrType<T extends IJavaAttribute>`.
///
/// TYPES.tsv: kind `class`, ownership `value`, equality `java` (`equals`/`hashCode` on `id`).
// JAVA: the type parameter `T` only types `JavaAttrStorage.get` / `AttributesReader.loadOne`
// results; `JavaAttrType<?>` (erased) is `JavaAttrType<dyn IJavaAttribute>`. The Java object (its
// fields) is the single `JavaAttrTypeObj` allocated by `bind`; a `JavaAttrType<T>` is a typed
// reference to it, so the typed constant and the `NAME_TO_TYPE_MAP` entry are the same object
// (`ptr_eq`, `this == o`).
pub struct JavaAttrType<T: ?Sized> {
	obj: &'static JavaAttrTypeObj,
	_attr: PhantomData<fn() -> *const T>,
}

/// The fields of one Java `JavaAttrType` object (allocated once per process by `bind`).
struct JavaAttrTypeObj {
	id: i32,
	name: JStr,
	// JAVA: nullable (`bind(name, null)` for ignored attribute types).
	reader: Option<AttrReader>,
}

impl<T: ?Sized> Clone for JavaAttrType<T> {
	fn clone(&self) -> Self {
		*self
	}
}

impl<T: ?Sized> Copy for JavaAttrType<T> {}

/// The static state of the Java class (`NAME_TO_TYPE_MAP` and every `public static final`
/// constant), built once per process by the Java `static {}` block (`Registry::init`).
struct Registry {
	name_to_type_map: HashMap<JStr, JavaAttrType<dyn IJavaAttribute>>,

	inner_classes: JavaAttrType<JavaInnerClsAttr>,
	bootstrap_methods: JavaAttrType<JavaBootstrapMethodsAttr>,

	const_value: JavaAttrType<ConstValueAttr>,

	code: JavaAttrType<CodeAttr>,
	stack_map_table: JavaAttrType<StackMapTableAttr>,
	line_number_table: JavaAttrType<LineNumberTableAttr>,
	local_var_table: JavaAttrType<LocalVarsAttr>,
	local_var_type_table: JavaAttrType<LocalVarTypesAttr>,

	runtime_annotations: JavaAttrType<JavaAnnotationsAttr>,
	build_annotations: JavaAttrType<JavaAnnotationsAttr>,
	runtime_parameter_annotations: JavaAttrType<JavaParamAnnsAttr>,
	build_parameter_annotations: JavaAttrType<JavaParamAnnsAttr>,
	runtime_type_annotations: JavaAttrType<IgnoredAttr>,
	build_type_annotations: JavaAttrType<IgnoredAttr>,
	annotation_default: JavaAttrType<JavaAnnotationDefaultAttr>,

	source_file: JavaAttrType<JavaSourceFileAttr>,
	signature: JavaAttrType<JavaSignatureAttr>,
	exceptions: JavaAttrType<JavaExceptionsAttr>,
	method_parameters: JavaAttrType<JavaMethodParametersAttr>,

	deprecated: JavaAttrType<IgnoredAttr>,
	synthetic: JavaAttrType<IgnoredAttr>,
	enclosing_method: JavaAttrType<IgnoredAttr>,

	module: JavaAttrType<IgnoredAttr>,
	source_debug_extension: JavaAttrType<IgnoredAttr>,
	nest_host: JavaAttrType<IgnoredAttr>,
	nest_members: JavaAttrType<IgnoredAttr>,
}

thread_local! {
	/// The Java class's static state (`static {}` block), one per thread because the readers are
	/// not `Sync` (PORTING.md resolved question 16).
	// JAVA: leaked so constants and `byName` results are `&'static` like Java static fields. The
	// binding order is fixed, so every thread's table has the same ids and names (`equals` /
	// `hashCode` use `id`, so instances from different threads still compare equal).
	static REGISTRY: &'static Registry = Box::leak(Box::new(Registry::init()));
}

/// The static table of the current thread.
fn registry() -> &'static Registry {
	REGISTRY.with(|r| *r)
}

/// Stores a reader value (a lambda / reader object) as the field's trait object.
fn boxed<R: IJavaAttributeReader + 'static>(reader: R) -> Option<AttrReader> {
	Some(Box::new(reader))
}

impl Registry {
	/// Java `static { .. }`: binding order fixes the ids.
	fn init() -> Registry {
		// JAVA: `NAME_TO_TYPE_MAP = new HashMap<>();` (only `get`/`put`/`size` are used).
		let mut map: HashMap<JStr, JavaAttrType<dyn IJavaAttribute>> = HashMap::new();
		let m = &mut map;

		let const_value = bind(m, "ConstantValue", boxed(ConstValueAttr::reader()));

		let code = bind(m, "Code", boxed(code_attr::reader()));

		let line_number_table = bind(m, "LineNumberTable", boxed(LineNumberTableAttr::reader()));
		let local_var_table = bind(m, "LocalVariableTable", boxed(LocalVarsAttr::reader()));
		let local_var_type_table = bind(m, "LocalVariableTypeTable", boxed(LocalVarTypesAttr::reader()));

		let inner_classes = bind(m, "InnerClasses", boxed(java_inner_cls_attr::reader()));
		let bootstrap_methods = bind(m, "BootstrapMethods", boxed(JavaBootstrapMethodsAttr::reader()));

		let runtime_annotations = bind(
			m,
			"RuntimeVisibleAnnotations",
			boxed(JavaAnnotationsAttr::reader(AnnotationVisibility::RUNTIME)),
		);
		let build_annotations = bind(
			m,
			"RuntimeInvisibleAnnotations",
			boxed(JavaAnnotationsAttr::reader(AnnotationVisibility::BUILD)),
		);
		let runtime_parameter_annotations = bind(
			m,
			"RuntimeVisibleParameterAnnotations",
			boxed(JavaParamAnnsAttr::reader(AnnotationVisibility::RUNTIME)),
		);
		let build_parameter_annotations = bind(
			m,
			"RuntimeInvisibleParameterAnnotations",
			boxed(JavaParamAnnsAttr::reader(AnnotationVisibility::BUILD)),
		);
		let annotation_default = bind(m, "AnnotationDefault", boxed(java_annotation_default_attr::reader()));

		let source_file = bind(m, "SourceFile", boxed(java_source_file_attr::reader()));
		let signature = bind(m, "Signature", boxed(java_signature_attr::reader()));
		let exceptions = bind(m, "Exceptions", boxed(java_exceptions_attr::reader()));
		let method_parameters = bind(m, "MethodParameters", boxed(java_method_parameters_attr::reader()));
		let stack_map_table = bind(m, "StackMapTable", boxed(StackMapTableReader::new()));

		// ignored
		let deprecated = bind(m, "Deprecated", None); // duplicated by annotation
		let synthetic = bind(m, "Synthetic", None); // duplicated by access flag
		let enclosing_method = bind(m, "EnclosingMethod", None);

		// TODO: not supported yet
		let runtime_type_annotations = bind(m, "RuntimeVisibleTypeAnnotations", None);
		let build_type_annotations = bind(m, "RuntimeInvisibleTypeAnnotations", None);
		let module = bind(m, "Module", None);
		let nest_host = bind(m, "NestHost", None);
		let nest_members = bind(m, "NestMembers", None);
		let source_debug_extension = bind(m, "SourceDebugExtension", None);

		Registry {
			name_to_type_map: map,
			inner_classes,
			bootstrap_methods,
			const_value,
			code,
			stack_map_table,
			line_number_table,
			local_var_table,
			local_var_type_table,
			runtime_annotations,
			build_annotations,
			runtime_parameter_annotations,
			build_parameter_annotations,
			runtime_type_annotations,
			build_type_annotations,
			annotation_default,
			source_file,
			signature,
			exceptions,
			method_parameters,
			deprecated,
			synthetic,
			enclosing_method,
			module,
			source_debug_extension,
			nest_host,
			nest_members,
		}
	}
}

/// Java `private static <A extends IJavaAttribute> JavaAttrType<A> bind(String name, IJavaAttributeReader reader)`.
// JAVA: `new JavaAttrType<>(..)` is the one allocation (leaked: it lives in the process-wide
// static table, like a class-static object); the map entry and the returned constant both refer
// to it.
fn bind<A: ?Sized + 'static>(
	name_to_type_map: &mut HashMap<JStr, JavaAttrType<dyn IJavaAttribute>>,
	name: &str,
	reader: Option<AttrReader>,
) -> JavaAttrType<A> {
	let name = JStr::from(name);
	let id = name_to_type_map.len() as i32;
	let obj: &'static JavaAttrTypeObj = Box::leak(Box::new(JavaAttrTypeObj { id, name: name.clone(), reader }));
	name_to_type_map.insert(name, JavaAttrType::new(obj));
	JavaAttrType::new(obj)
}

/// A `public static final JavaAttrType<A>` constant: derefs to its field of the static table.
// JAVA: `JavaAttrType.CODE` etc. are read as `&*java_attr_type::CODE` (or `&java_attr_type::X`
// with deref coercion), the same access shape as a `LazyLock` static; all constants share the one
// (per-thread) `REGISTRY` initialization, as all Java constants share the one `static {}` block.
pub struct JavaAttrTypeConst<A: ?Sized + 'static> {
	get: fn(&'static Registry) -> &'static JavaAttrType<A>,
}

impl<A: ?Sized + 'static> Deref for JavaAttrTypeConst<A> {
	type Target = JavaAttrType<A>;

	fn deref(&self) -> &JavaAttrType<A> {
		(self.get)(registry())
	}
}

pub static INNER_CLASSES: JavaAttrTypeConst<JavaInnerClsAttr> = JavaAttrTypeConst { get: |r| &r.inner_classes };
pub static BOOTSTRAP_METHODS: JavaAttrTypeConst<JavaBootstrapMethodsAttr> =
	JavaAttrTypeConst { get: |r| &r.bootstrap_methods };

pub static CONST_VALUE: JavaAttrTypeConst<ConstValueAttr> = JavaAttrTypeConst { get: |r| &r.const_value };

pub static CODE: JavaAttrTypeConst<CodeAttr> = JavaAttrTypeConst { get: |r| &r.code };
pub static STACK_MAP_TABLE: JavaAttrTypeConst<StackMapTableAttr> = JavaAttrTypeConst { get: |r| &r.stack_map_table };
pub static LINE_NUMBER_TABLE: JavaAttrTypeConst<LineNumberTableAttr> =
	JavaAttrTypeConst { get: |r| &r.line_number_table };
pub static LOCAL_VAR_TABLE: JavaAttrTypeConst<LocalVarsAttr> = JavaAttrTypeConst { get: |r| &r.local_var_table };
pub static LOCAL_VAR_TYPE_TABLE: JavaAttrTypeConst<LocalVarTypesAttr> =
	JavaAttrTypeConst { get: |r| &r.local_var_type_table };

pub static RUNTIME_ANNOTATIONS: JavaAttrTypeConst<JavaAnnotationsAttr> =
	JavaAttrTypeConst { get: |r| &r.runtime_annotations };
pub static BUILD_ANNOTATIONS: JavaAttrTypeConst<JavaAnnotationsAttr> = JavaAttrTypeConst { get: |r| &r.build_annotations };
pub static RUNTIME_PARAMETER_ANNOTATIONS: JavaAttrTypeConst<JavaParamAnnsAttr> =
	JavaAttrTypeConst { get: |r| &r.runtime_parameter_annotations };
pub static BUILD_PARAMETER_ANNOTATIONS: JavaAttrTypeConst<JavaParamAnnsAttr> =
	JavaAttrTypeConst { get: |r| &r.build_parameter_annotations };
pub static RUNTIME_TYPE_ANNOTATIONS: JavaAttrTypeConst<IgnoredAttr> =
	JavaAttrTypeConst { get: |r| &r.runtime_type_annotations };
pub static BUILD_TYPE_ANNOTATIONS: JavaAttrTypeConst<IgnoredAttr> =
	JavaAttrTypeConst { get: |r| &r.build_type_annotations };
pub static ANNOTATION_DEFAULT: JavaAttrTypeConst<JavaAnnotationDefaultAttr> =
	JavaAttrTypeConst { get: |r| &r.annotation_default };

pub static SOURCE_FILE: JavaAttrTypeConst<JavaSourceFileAttr> = JavaAttrTypeConst { get: |r| &r.source_file };
pub static SIGNATURE: JavaAttrTypeConst<JavaSignatureAttr> = JavaAttrTypeConst { get: |r| &r.signature };
pub static EXCEPTIONS: JavaAttrTypeConst<JavaExceptionsAttr> = JavaAttrTypeConst { get: |r| &r.exceptions };
pub static METHOD_PARAMETERS: JavaAttrTypeConst<JavaMethodParametersAttr> =
	JavaAttrTypeConst { get: |r| &r.method_parameters };

pub static DEPRECATED: JavaAttrTypeConst<IgnoredAttr> = JavaAttrTypeConst { get: |r| &r.deprecated };
pub static SYNTHETIC: JavaAttrTypeConst<IgnoredAttr> = JavaAttrTypeConst { get: |r| &r.synthetic };
pub static ENCLOSING_METHOD: JavaAttrTypeConst<IgnoredAttr> = JavaAttrTypeConst { get: |r| &r.enclosing_method };

pub static MODULE: JavaAttrTypeConst<IgnoredAttr> = JavaAttrTypeConst { get: |r| &r.module };
pub static SOURCE_DEBUG_EXTENSION: JavaAttrTypeConst<IgnoredAttr> =
	JavaAttrTypeConst { get: |r| &r.source_debug_extension };
pub static NEST_HOST: JavaAttrTypeConst<IgnoredAttr> = JavaAttrTypeConst { get: |r| &r.nest_host };
pub static NEST_MEMBERS: JavaAttrTypeConst<IgnoredAttr> = JavaAttrTypeConst { get: |r| &r.nest_members };

impl<T: ?Sized> JavaAttrType<T> {
	/// Java `private JavaAttrType(int id, String name, IJavaAttributeReader reader)`: here a typed
	/// reference to the object `bind` allocated.
	fn new(obj: &'static JavaAttrTypeObj) -> JavaAttrType<T> {
		JavaAttrType { obj, _attr: PhantomData }
	}

	/// Java `@Nullable public static JavaAttrType<?> byName(String name)`.
	// JAVA: static method of the generic class; the type argument at the call site is irrelevant.
	// A null `name` (callers pass `getUtf8` results) is handled by the caller (`get(null)` -> null).
	pub fn by_name(name: &JStr) -> Option<&'static JavaAttrType<dyn IJavaAttribute>> {
		registry().name_to_type_map.get(name)
	}

	/// Java `public static int size()`.
	pub fn size() -> i32 {
		registry().name_to_type_map.len() as i32
	}

	/// Java `public int getId()`.
	pub fn get_id(&self) -> i32 {
		self.obj.id
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> &JStr {
		&self.obj.name
	}

	/// Java `public IJavaAttributeReader getReader()` (null for ignored attribute types).
	pub fn get_reader(&self) -> Option<&dyn IJavaAttributeReader> {
		self.obj.reader.as_deref().map(|r| r as &dyn IJavaAttributeReader)
	}

	/// Java reference identity (`==`) between two `JavaAttrType` references of any type argument.
	pub fn ptr_eq<U: ?Sized>(&self, o: &JavaAttrType<U>) -> bool {
		std::ptr::eq(self.obj, o.obj)
	}

	/// Java `public String toString()`: the attribute name.
	pub fn to_jstring(&self) -> JStr {
		self.obj.name.clone()
	}
}

/// Java `public int hashCode()`: `id`.
impl<T: ?Sized> JavaHash for JavaAttrType<T> {
	fn java_hash(&self) -> i32 {
		self.obj.id
	}
}

/// Java `public boolean equals(Object o)`: `this == o || id == ((JavaAttrType<?>) o).id`.
// JAVA: the cast accepts any type argument, so types with different `T` compare by id too.
impl<T: ?Sized, U: ?Sized> PartialEq<JavaAttrType<U>> for JavaAttrType<T> {
	fn eq(&self, o: &JavaAttrType<U>) -> bool {
		if self.ptr_eq(o) {
			return true;
		}
		self.obj.id == o.obj.id
	}
}

impl<T: ?Sized> Eq for JavaAttrType<T> {}

impl<T: ?Sized> fmt::Display for JavaAttrType<T> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
