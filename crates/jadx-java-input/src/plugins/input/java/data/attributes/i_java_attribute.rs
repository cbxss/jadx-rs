// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/IJavaAttribute.java

use std::sync::Arc;

use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_attr::AnnotationDefaultAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::exceptions_attr::ExceptionsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::inner_classes_attr::InnerClassesAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::method_parameters_attr::MethodParametersAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::signature_attr::SignatureAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::debuginfo::line_number_table_attr::LineNumberTableAttr;
use crate::plugins::input::java::data::attributes::debuginfo::local_var_types_attr::LocalVarTypesAttr;
use crate::plugins::input::java::data::attributes::debuginfo::local_vars_attr::LocalVarsAttr;
use crate::plugins::input::java::data::attributes::types::code_attr::CodeAttr;
use crate::plugins::input::java::data::attributes::types::const_value_attr::ConstValueAttr;
use crate::plugins::input::java::data::attributes::types::ignored_attr::IgnoredAttr;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr::JavaAnnotationsAttr;
use crate::plugins::input::java::data::attributes::types::java_bootstrap_methods_attr::JavaBootstrapMethodsAttr;
use crate::plugins::input::java::data::attributes::types::java_param_anns_attr::JavaParamAnnsAttr;
use crate::plugins::input::java::data::attributes::types::stack_map_table_attr::StackMapTableAttr;

/// Java `public interface IJavaAttribute` (marker interface).
///
/// Closed set of implementors in this plugin, so an enum (PORTING.md "interface as closed sum").
/// Implementors that also extend an input-API attribute class (`JavaSignatureAttr extends
/// SignatureAttr`, ...) hold the input-API attribute handle: they add no fields or behavior, and
/// `getAttributes()` hands out the same object (`AttrRef` clone keeps identity).
pub enum IJavaAttribute {
	CodeAttr(CodeAttr),
	ConstValueAttr(ConstValueAttr),
	IgnoredAttr(IgnoredAttr),
	/// `JavaAnnotationDefaultAttr extends AnnotationDefaultAttr`.
	JavaAnnotationDefaultAttr(AttrRef<AnnotationDefaultAttr>),
	JavaAnnotationsAttr(JavaAnnotationsAttr),
	JavaBootstrapMethodsAttr(JavaBootstrapMethodsAttr),
	/// `JavaExceptionsAttr extends ExceptionsAttr`.
	JavaExceptionsAttr(AttrRef<ExceptionsAttr>),
	/// `JavaInnerClsAttr extends InnerClassesAttr`.
	JavaInnerClsAttr(AttrRef<InnerClassesAttr>),
	/// `JavaMethodParametersAttr extends MethodParametersAttr`.
	JavaMethodParametersAttr(AttrRef<MethodParametersAttr>),
	JavaParamAnnsAttr(JavaParamAnnsAttr),
	/// `JavaSignatureAttr extends SignatureAttr`.
	JavaSignatureAttr(AttrRef<SignatureAttr>),
	/// `JavaSourceFileAttr extends SourceFileAttr`.
	JavaSourceFileAttr(AttrRef<SourceFileAttr>),
	StackMapTableAttr(Arc<StackMapTableAttr>),
	LineNumberTableAttr(LineNumberTableAttr),
	LocalVarsAttr(LocalVarsAttr),
	LocalVarTypesAttr(LocalVarTypesAttr),
}
