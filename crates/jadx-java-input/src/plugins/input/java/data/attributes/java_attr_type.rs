// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/JavaAttrType.java

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::debuginfo::line_number_table_attr;
use crate::plugins::input::java::data::attributes::debuginfo::local_var_types_attr;
use crate::plugins::input::java::data::attributes::debuginfo::local_vars_attr;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::stack::stack_map_table_reader::StackMapTableReader;
use crate::plugins::input::java::data::attributes::types::code_attr;
use crate::plugins::input::java::data::attributes::types::const_value_attr;
use crate::plugins::input::java::data::attributes::types::java_annotation_default_attr;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr;
use crate::plugins::input::java::data::attributes::types::java_bootstrap_methods_attr;
use crate::plugins::input::java::data::attributes::types::java_exceptions_attr;
use crate::plugins::input::java::data::attributes::types::java_inner_cls_attr;
use crate::plugins::input::java::data::attributes::types::java_method_parameters_attr;
use crate::plugins::input::java::data::attributes::types::java_param_anns_attr;
use crate::plugins::input::java::data::attributes::types::java_signature_attr;
use crate::plugins::input::java::data::attributes::types::java_source_file_attr;

/// Java `public final class JavaAttrType<T extends IJavaAttribute>`.
///
/// Instances are the static constants; the variants are declared in Java's `bind` order, so the
/// ordinal is Java's `id` (`NAME_TO_TYPE_MAP.size()` at bind time). Equality and `hashCode` are by
/// `id`, as in Java. The generic parameter `T` (the attribute class) is checked by the callers
/// (`match` on `IJavaAttribute`).
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum JavaAttrType {
	CONST_VALUE,
	CODE,
	LINE_NUMBER_TABLE,
	LOCAL_VAR_TABLE,
	LOCAL_VAR_TYPE_TABLE,
	INNER_CLASSES,
	BOOTSTRAP_METHODS,
	RUNTIME_ANNOTATIONS,
	BUILD_ANNOTATIONS,
	RUNTIME_PARAMETER_ANNOTATIONS,
	BUILD_PARAMETER_ANNOTATIONS,
	ANNOTATION_DEFAULT,
	SOURCE_FILE,
	SIGNATURE,
	EXCEPTIONS,
	METHOD_PARAMETERS,
	STACK_MAP_TABLE,
	// ignored
	DEPRECATED,
	SYNTHETIC,
	ENCLOSING_METHOD,
	// TODO: not supported yet
	RUNTIME_TYPE_ANNOTATIONS,
	BUILD_TYPE_ANNOTATIONS,
	MODULE,
	NEST_HOST,
	NEST_MEMBERS,
	SOURCE_DEBUG_EXTENSION,
}

const ALL: [JavaAttrType; 26] = [
	JavaAttrType::CONST_VALUE,
	JavaAttrType::CODE,
	JavaAttrType::LINE_NUMBER_TABLE,
	JavaAttrType::LOCAL_VAR_TABLE,
	JavaAttrType::LOCAL_VAR_TYPE_TABLE,
	JavaAttrType::INNER_CLASSES,
	JavaAttrType::BOOTSTRAP_METHODS,
	JavaAttrType::RUNTIME_ANNOTATIONS,
	JavaAttrType::BUILD_ANNOTATIONS,
	JavaAttrType::RUNTIME_PARAMETER_ANNOTATIONS,
	JavaAttrType::BUILD_PARAMETER_ANNOTATIONS,
	JavaAttrType::ANNOTATION_DEFAULT,
	JavaAttrType::SOURCE_FILE,
	JavaAttrType::SIGNATURE,
	JavaAttrType::EXCEPTIONS,
	JavaAttrType::METHOD_PARAMETERS,
	JavaAttrType::STACK_MAP_TABLE,
	JavaAttrType::DEPRECATED,
	JavaAttrType::SYNTHETIC,
	JavaAttrType::ENCLOSING_METHOD,
	JavaAttrType::RUNTIME_TYPE_ANNOTATIONS,
	JavaAttrType::BUILD_TYPE_ANNOTATIONS,
	JavaAttrType::MODULE,
	JavaAttrType::NEST_HOST,
	JavaAttrType::NEST_MEMBERS,
	JavaAttrType::SOURCE_DEBUG_EXTENSION,
];

/// Java's per-type `reader` field, as bound in the static initializer (indexed by `id`).
static READERS: LazyLock<Vec<Option<Box<dyn IJavaAttributeReader>>>> = LazyLock::new(|| {
	ALL.iter()
		.map(|t| -> Option<Box<dyn IJavaAttributeReader>> {
			match t {
				JavaAttrType::CONST_VALUE => Some(const_value_attr::reader()),
				JavaAttrType::CODE => Some(code_attr::reader()),
				JavaAttrType::LINE_NUMBER_TABLE => Some(line_number_table_attr::reader()),
				JavaAttrType::LOCAL_VAR_TABLE => Some(local_vars_attr::reader()),
				JavaAttrType::LOCAL_VAR_TYPE_TABLE => Some(local_var_types_attr::reader()),
				JavaAttrType::INNER_CLASSES => Some(java_inner_cls_attr::reader()),
				JavaAttrType::BOOTSTRAP_METHODS => Some(java_bootstrap_methods_attr::reader()),
				JavaAttrType::RUNTIME_ANNOTATIONS => Some(java_annotations_attr::reader(AnnotationVisibility::RUNTIME)),
				JavaAttrType::BUILD_ANNOTATIONS => Some(java_annotations_attr::reader(AnnotationVisibility::BUILD)),
				JavaAttrType::RUNTIME_PARAMETER_ANNOTATIONS => {
					Some(java_param_anns_attr::reader(AnnotationVisibility::RUNTIME))
				}
				JavaAttrType::BUILD_PARAMETER_ANNOTATIONS => {
					Some(java_param_anns_attr::reader(AnnotationVisibility::BUILD))
				}
				JavaAttrType::ANNOTATION_DEFAULT => Some(java_annotation_default_attr::reader()),
				JavaAttrType::SOURCE_FILE => Some(java_source_file_attr::reader()),
				JavaAttrType::SIGNATURE => Some(java_signature_attr::reader()),
				JavaAttrType::EXCEPTIONS => Some(java_exceptions_attr::reader()),
				JavaAttrType::METHOD_PARAMETERS => Some(java_method_parameters_attr::reader()),
				JavaAttrType::STACK_MAP_TABLE => Some(Box::new(StackMapTableReader::new())),
				// ignored: duplicated by annotation / access flag, or not supported yet
				JavaAttrType::DEPRECATED
				| JavaAttrType::SYNTHETIC
				| JavaAttrType::ENCLOSING_METHOD
				| JavaAttrType::RUNTIME_TYPE_ANNOTATIONS
				| JavaAttrType::BUILD_TYPE_ANNOTATIONS
				| JavaAttrType::MODULE
				| JavaAttrType::NEST_HOST
				| JavaAttrType::NEST_MEMBERS
				| JavaAttrType::SOURCE_DEBUG_EXTENSION => None,
			}
		})
		.collect()
});

impl JavaAttrType {
	/// Java `@Nullable public static JavaAttrType<?> byName(String name)`.
	pub fn by_name(name: &JStr) -> Option<JavaAttrType> {
		ALL.iter().copied().find(|t| *name == JStr::from(t.get_name()))
	}

	/// Java `public static int size()`.
	pub fn size() -> i32 {
		ALL.len() as i32
	}

	/// Java `public int getId()`.
	pub fn get_id(self) -> i32 {
		self as i32
	}

	/// Java `public String getName()`.
	pub fn get_name(self) -> &'static str {
		match self {
			JavaAttrType::CONST_VALUE => "ConstantValue",
			JavaAttrType::CODE => "Code",
			JavaAttrType::LINE_NUMBER_TABLE => "LineNumberTable",
			JavaAttrType::LOCAL_VAR_TABLE => "LocalVariableTable",
			JavaAttrType::LOCAL_VAR_TYPE_TABLE => "LocalVariableTypeTable",
			JavaAttrType::INNER_CLASSES => "InnerClasses",
			JavaAttrType::BOOTSTRAP_METHODS => "BootstrapMethods",
			JavaAttrType::RUNTIME_ANNOTATIONS => "RuntimeVisibleAnnotations",
			JavaAttrType::BUILD_ANNOTATIONS => "RuntimeInvisibleAnnotations",
			JavaAttrType::RUNTIME_PARAMETER_ANNOTATIONS => "RuntimeVisibleParameterAnnotations",
			JavaAttrType::BUILD_PARAMETER_ANNOTATIONS => "RuntimeInvisibleParameterAnnotations",
			JavaAttrType::ANNOTATION_DEFAULT => "AnnotationDefault",
			JavaAttrType::SOURCE_FILE => "SourceFile",
			JavaAttrType::SIGNATURE => "Signature",
			JavaAttrType::EXCEPTIONS => "Exceptions",
			JavaAttrType::METHOD_PARAMETERS => "MethodParameters",
			JavaAttrType::STACK_MAP_TABLE => "StackMapTable",
			JavaAttrType::DEPRECATED => "Deprecated",
			JavaAttrType::SYNTHETIC => "Synthetic",
			JavaAttrType::ENCLOSING_METHOD => "EnclosingMethod",
			JavaAttrType::RUNTIME_TYPE_ANNOTATIONS => "RuntimeVisibleTypeAnnotations",
			JavaAttrType::BUILD_TYPE_ANNOTATIONS => "RuntimeInvisibleTypeAnnotations",
			JavaAttrType::MODULE => "Module",
			JavaAttrType::NEST_HOST => "NestHost",
			JavaAttrType::NEST_MEMBERS => "NestMembers",
			JavaAttrType::SOURCE_DEBUG_EXTENSION => "SourceDebugExtension",
		}
	}

	/// Java `public IJavaAttributeReader getReader()` (null for ignored types).
	pub fn get_reader(self) -> Option<&'static dyn IJavaAttributeReader> {
		READERS[self as usize].as_deref()
	}

	/// Java `public int hashCode()`: `id`.
	pub fn java_hash(self) -> i32 {
		self.get_id()
	}

	/// Java `public String toString()`: `name`.
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.get_name())
	}
}
