// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/AnnotationMethodParamsAttr.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::{AttrRef, Shared};

use crate::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;
use crate::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;

/// Java `public static @Nullable AnnotationMethodParamsAttr pack(List<List<IAnnotation>> annotationRefList)`.
///
/// Static method of the class, so a free function (PORTING.md: Java `static` methods are free
/// functions in the module). The caller's list is only read, so it is taken as a slice. The
/// `@Nullable` result is `Option`, and the class's rust type is `AttrRef<..>` (TYPES.tsv), so the
/// created object is returned as a shared handle.
pub fn pack(annotation_ref_list: &[Vec<Shared<dyn IAnnotation>>]) -> Option<AttrRef<AnnotationMethodParamsAttr>> {
	if annotation_ref_list.is_empty() {
		return None;
	}
	let mut list: Vec<Option<AttrRef<AnnotationsAttr>>> = Vec::with_capacity(annotation_ref_list.len());
	for ann_list in annotation_ref_list {
		// JAVA: `AnnotationsAttr.pack` returns @Nullable (empty list, or only SYSTEM-visibility
		// annotations), and `ArrayList.add(null)` stores it: the null element is produced by real
		// Java code, so the element type is `Option` (PORTING.md rule 3).
		list.push(AnnotationsAttr::pack(ann_list));
	}
	Some(Shared::new(AnnotationMethodParamsAttr::new(list)))
}

/// Java `public class AnnotationMethodParamsAttr extends PinnedAttribute`.
///
/// Class with one `private final List<AnnotationsAttr> paramList` (OWNERSHIP.tsv: `final`, owner
/// scope `pinned-attr`). The superclass `PinnedAttribute` has no fields, so it adds nothing to the
/// struct. Stored as `AttrRef<AnnotationMethodParamsAttr>` (TYPES.tsv: equality `identity`, no
/// `equals`/`hashCode` override, so no `PartialEq` is derived).
///
/// Element type: `Option<AttrRef<AnnotationsAttr>>`. OWNERSHIP.tsv says `Vec<AttrRef<AnnotationsAttr>>`,
/// but `pack` above adds `null` elements that real Java produces. The table row needs an
/// `overrides.tsv` entry (see the report); until it exists this file follows PORTING.md rule 3.
pub struct AnnotationMethodParamsAttr {
	param_list: Vec<Option<AttrRef<AnnotationsAttr>>>,
}

jadx_java::java_object!(AnnotationMethodParamsAttr, "jadx.api.plugins.input.data.attributes.types.AnnotationMethodParamsAttr");

impl AnnotationMethodParamsAttr {
	/// Java `private AnnotationMethodParamsAttr(List<AnnotationsAttr> paramsList)`. Single
	/// constructor, so the name is `new`. Private in Java, so private here: only `pack` calls it.
	fn new(params_list: Vec<Option<AttrRef<AnnotationsAttr>>>) -> AnnotationMethodParamsAttr {
		AnnotationMethodParamsAttr { param_list: params_list }
	}

	/// Java `public List<AnnotationsAttr> getParamList()`: the internal list (live view), returned
	/// as a slice (PORTING.md "getter returning an internal list").
	pub fn get_param_list(&self) -> &[Option<AttrRef<AnnotationsAttr>>] {
		&self.param_list
	}

	/// Java `public String toString()`: `paramList.toString()`, where `paramList` is an
	/// `ArrayList`, so the text is `AbstractCollection.toString()`: `"["` + elements joined by
	/// `", "` + `"]"`. A null element renders as `String.valueOf(null)` = `"null"`; a non-null
	/// element renders as `AnnotationsAttr.toString()` (`to_jstring`).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_char('[' as u16);
		for (i, param) in self.param_list.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			match param {
				None => {
					sb.append_str("null");
				}
				Some(ann) => {
					sb.append(&ann.get().to_jstring());
				}
			}
		}
		sb.append_char(']' as u16);
		sb.build()
	}
}

impl IJadxAttribute for AnnotationMethodParamsAttr {
	/// Java `public JadxAttrType<AnnotationMethodParamsAttr> getAttrType() { return JadxAttrType.ANNOTATION_MTH_PARAMETERS; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::ANNOTATION_MTH_PARAMETERS
	}

	/// Inherited `final` `PinnedAttribute.keepLoaded()` (returns `true`), delegated per the
	/// `PinnedAttribute` port.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Java `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class overrides.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

impl fmt::Display for AnnotationMethodParamsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
