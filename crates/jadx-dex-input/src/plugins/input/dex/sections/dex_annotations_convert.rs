// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexAnnotationsConvert.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_class_attr::AnnotationDefaultClassAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::exceptions_attr::ExceptionsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::inner_classes_attr::InnerClassesAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::inner_cls_info::InnerClsInfo;
use jadx_input_api::api::plugins::input::data::attributes::types::method_parameters_attr::{self, MethodParametersAttr};
use jadx_input_api::api::plugins::input::data::attributes::types::signature_attr::SignatureAttr;
use jadx_java::java::exceptions::{java_try, EXCEPTION};
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::dex::sections::annotations::annotations_utils;

// JAVA: `private static final Logger LOG` — replaced by `tracing::warn!` with the same text.

/// Java `public static void forClass(String cls, List<IJadxAttribute> list, List<IAnnotation> annotationList)`.
pub fn for_class(
	cls: JStr,
	list: &mut JList<AttrRef<dyn IJadxAttribute>>,
	annotation_list: &JList<Shared<dyn IAnnotation>>,
) {
	append_annotations(Some(cls), list, annotation_list);
}

/// Java `public static void forMethod(List<IJadxAttribute> list, List<IAnnotation> annotationList)`.
pub fn for_method(list: &mut JList<AttrRef<dyn IJadxAttribute>>, annotation_list: &JList<Shared<dyn IAnnotation>>) {
	append_annotations(None, list, annotation_list);
}

/// Java `public static void forField(List<IJadxAttribute> list, List<IAnnotation> annotationList)`.
pub fn for_field(list: &mut JList<AttrRef<dyn IJadxAttribute>>, annotation_list: &JList<Shared<dyn IAnnotation>>) {
	append_annotations(None, list, annotation_list);
}

/// Java `private static void appendAnnotations(@Nullable String cls, List<IJadxAttribute> attributes,
/// List<IAnnotation> annotations)`.
fn append_annotations(
	cls: Option<JStr>,
	attributes: &mut JList<AttrRef<dyn IJadxAttribute>>,
	annotations: &JList<Shared<dyn IAnnotation>>,
) {
	if annotations.is_empty() {
		return;
	}
	for annotation in annotations.iter() {
		let visibility = annotation.get().get_visibility();
		if visibility == Some(AnnotationVisibility::SYSTEM) {
			convert_system_annotations(cls.as_ref(), attributes, annotation);
		}
	}
	// JAVA: Utils.addToList(attributes, AnnotationsAttr.pack(annotations)) — `Utils` lives in
	// jadx-core, which jadx-dex-input cannot depend on; its body (add when non-null) is inlined.
	if let Some(attr) = AnnotationsAttr::pack(annotations) {
		attributes.add(attr.upcast(|a| a as _));
	}
}

/// Java `private static void convertSystemAnnotations(@Nullable String cls, List<IJadxAttribute> attributes,
/// IAnnotation annotation)`.
fn convert_system_annotations(
	cls: Option<&JStr>,
	attributes: &mut JList<AttrRef<dyn IJadxAttribute>>,
	annotation: &Shared<dyn IAnnotation>,
) {
	let ann_class = annotation.get().get_annotation_class();
	let ann_class_str = ann_class.to_string();
	match ann_class_str.as_str() {
		"Ldalvik/annotation/Signature;" => {
			// JAVA: attributes.add(new SignatureAttr(extractSignature(annotation))) — extractSignature
			// returns null for a single null part (an ENCODED_STRING / ENCODED_TYPE with NO_INDEX;
			// ENCODED_NULL is `EncodedValue.NULL`, whose value is the String "null"); the attribute
			// keeps the null.
			let attr: AttrRef<SignatureAttr> = Shared::new(SignatureAttr::new(extract_signature(annotation)));
			attributes.add(attr.upcast(|a| a as _));
		}

		"Ldalvik/annotation/InnerClass;" => {
			let r = java_try(|| {
				let name: Option<JStr> = annotations_utils::get_value_i_annotation_string_encoded_type_t(
					annotation,
					&JStr::from("name"),
					EncodedType::ENCODED_STRING,
					None,
				);
				let acc_flags: i32 = annotations_utils::get_value_i_annotation_string_encoded_type_t(
					annotation,
					&JStr::from("accessFlags"),
					EncodedType::ENCODED_INT,
					Some(0i32),
				)
				.expect("NPE: unboxing null Integer");
				if name.is_some() || acc_flags != 0 {
					let inner_cls_info = InnerClsInfo::new(cls.cloned(), None, name, acc_flags);
					// JAVA: Collections.singletonMap(cls, innerClsInfo) — the key is `cls`, which is
					// null on the method/field paths (None key).
					let key: Option<JStr> = cls.cloned();
					let mut map = HashMap::new();
					map.insert(key, inner_cls_info);
					let attr: AttrRef<InnerClassesAttr> = Shared::new(InnerClassesAttr::new(map));
					attributes.add(attr.upcast(|a| a as _));
				}
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: LOG.warn("Failed to parse annotation: {}", annotation, e) — `IAnnotation`
					// has no toString in its trait; the annotation class is logged instead.
					tracing::warn!(error = ?e, "Failed to parse annotation: {}", ann_class);
				}
				Err(e) => {
					let _: Result<(), _> = e.rethrow();
				}
			}
		}

		"Ldalvik/annotation/AnnotationDefault;" => {
			let ann_value: Option<EncodedValue> = annotation.get().get_default_value().cloned();
			if let Some(ann_value) = ann_value {
				if ann_value.get_type() == EncodedType::ENCODED_ANNOTATION {
					// JAVA: (IAnnotation) annValue.getValue()
					let def_annotation: Shared<dyn IAnnotation> = match ann_value.get_value() {
						EncodedVal::Annotation(a) => a.clone(),
						// JAVA: a null value casts; `defAnnotation.getValues()` then throws. Not produced
						// by `EncodedValueParser` (an ENCODED_ANNOTATION value is never null).
						EncodedVal::Null => panic!(
							"NullPointerException: Cannot invoke \"jadx.api.plugins.input.data.annotations.IAnnotation.getValues()\" because \"defAnnotation\" is null"
						),
						other => other.throw_class_cast("jadx.api.plugins.input.data.annotations.IAnnotation"),
					};
					// JAVA: the map is shared by reference; cloned here (read-only afterwards).
					let values = def_annotation.get().get_values().clone();
					let attr: AttrRef<AnnotationDefaultClassAttr> = Shared::new(AnnotationDefaultClassAttr::new(values));
					attributes.add(attr.upcast(|a| a as _));
				}
			}
		}

		"Ldalvik/annotation/Throws;" => {
			let r = java_try(|| {
				let default_value: Option<EncodedValue> = annotation.get().get_default_value().cloned();
				if let Some(default_value) = default_value {
					// JAVA: ((List<EncodedValue>) defaultValue.getValue()).stream().map(ev -> (String) ev.getValue())
					let list: &Vec<EncodedValue> = match default_value.get_value() {
						EncodedVal::Array(list) => list,
						// Not produced by `EncodedValueParser` (an array value is never null;
						// ENCODED_NULL is the String "null", a CCE below).
						EncodedVal::Null => panic!(
							"NullPointerException: Cannot invoke \"java.util.List.stream()\" because the return value of \"jadx.api.plugins.input.data.annotations.EncodedValue.getValue()\" is null"
						),
						other => other.throw_class_cast("java.util.List"),
					};
					let excs: Vec<Option<JStr>> = list
						.iter()
						.map(|ev| match ev.get_value() {
							EncodedVal::String(s) | EncodedVal::Type(s) => Some(s.clone()),
							// JAVA: `(String) null` casts: a NO_INDEX string / type element becomes a
							// null list entry, kept in the attribute (consumers throw when they parse
							// it). An ENCODED_NULL element is the String "null" (`EncodedValue.NULL`).
							EncodedVal::Null => None,
							other => other.throw_class_cast("java.lang.String"),
						})
						.collect();
					let attr: AttrRef<ExceptionsAttr> = Shared::new(ExceptionsAttr::new(excs));
					attributes.add(attr.upcast(|a| a as _));
				}
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::warn!(error = ?e, "Failed to convert dalvik throws annotation");
				}
				Err(e) => {
					let _: Result<(), _> = e.rethrow();
				}
			}
		}

		"Ldalvik/annotation/MethodParameters;" => {
			let r = java_try(|| {
				let names: Vec<EncodedValue> = annotations_utils::get_array(annotation, &JStr::from("names"));
				let acc_flags: Vec<EncodedValue> = annotations_utils::get_array(annotation, &JStr::from("accessFlags"));
				if !names.is_empty() && names.len() == acc_flags.len() {
					let size = names.len();
					let mut list: Vec<method_parameters_attr::Info> = Vec::with_capacity(size);
					for i in 0..size {
						// JAVA: (String) names.get(i).getValue()
						// A NO_INDEX string -> null name. An ENCODED_NULL is the String "null"
						// (`EncodedValue.NULL`), so the name is "null", as in Java.
						let name: Option<JStr> = match names[i].get_value() {
							EncodedVal::Null => None,
							EncodedVal::String(s) | EncodedVal::Type(s) => Some(s.clone()),
							other => other.throw_class_cast("java.lang.String"),
						};
						// JAVA: (int) accFlags.get(i).getValue()
						let acc_flag: i32 = match acc_flags[i].get_value() {
							EncodedVal::Int(v) => *v,
							// JAVA: `(int)` on an Object is `(Integer)` + `intValue()`. Not produced by
							// `EncodedValueParser` (an int value is never null).
							EncodedVal::Null => panic!(
								"NullPointerException: Cannot invoke \"java.lang.Integer.intValue()\" because the return value of \"jadx.api.plugins.input.data.annotations.EncodedValue.getValue()\" is null"
							),
							other => other.throw_class_cast("java.lang.Integer"),
						};
						list.push(method_parameters_attr::Info::new(acc_flag, name));
					}
					let attr: AttrRef<MethodParametersAttr> = Shared::new(MethodParametersAttr::new(list));
					attributes.add(attr.upcast(|a| a as _));
				}
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: LOG.warn("Failed to parse annotation: {}", annotation, e) — see above.
					tracing::warn!(error = ?e, "Failed to parse annotation: {}", ann_class);
				}
				Err(e) => {
					let _: Result<(), _> = e.rethrow();
				}
			}
		}

		_ => {}
	}
}

/// Java `private static String extractSignature(IAnnotation annotation)`. Returns `None` where
/// Java returns null (a single part whose value is null: an ENCODED_STRING / ENCODED_TYPE with
/// NO_INDEX). A single ENCODED_NULL part returns the String "null" (`EncodedValue.NULL`).
fn extract_signature(annotation: &Shared<dyn IAnnotation>) -> Option<JStr> {
	// JAVA: (List<EncodedValue>) annotation.getDefaultValue().getValue() — NPE if no default value.
	let default_value: EncodedValue = annotation.get().get_default_value().cloned().expect("NPE: getDefaultValue() is null");
	let values: &Vec<EncodedValue> = match default_value.get_value() {
		EncodedVal::Array(list) => list,
		// Not produced by `EncodedValueParser` (an array value is never null).
		EncodedVal::Null => {
			panic!("NullPointerException: Cannot invoke \"java.util.List.size()\" because \"values\" is null")
		}
		other => other.throw_class_cast("java.util.List"),
	};
	if values.len() == 1 {
		// JAVA: return (String) values.get(0).getValue();
		return match values[0].get_value() {
			EncodedVal::Null => None,
			EncodedVal::String(s) | EncodedVal::Type(s) => Some(s.clone()),
			other => other.throw_class_cast("java.lang.String"),
		};
	}
	let mut sb = JStrBuilder::new();
	for part in values.iter() {
		match part.get_value() {
			EncodedVal::String(s) | EncodedVal::Type(s) => {
				sb.append(s);
			}
			// JAVA: sb.append((String) null) appends "null".
			EncodedVal::Null => {
				sb.append_str("null");
			}
			other => other.throw_class_cast("java.lang.String"),
		}
	}
	Some(sb.build())
}
