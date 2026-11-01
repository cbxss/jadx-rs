// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/annotations/AnnotationsParser.java

use jadx_java::java::exceptions::throw;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::annotations::jadx_annotation::JadxAnnotation;

use crate::plugins::input::dex::dex_exception::new_string;
use crate::plugins::input::dex::sections::annotations::encoded_value_parser;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// Java `public class AnnotationsParser` (TYPES.tsv: value scope, identity equality).
///
/// Fields per OWNERSHIP.tsv: `in`/`ext: SectionReader` (final), `offset`, `fieldsCount`,
/// `methodsCount`, `paramsRefCount: i32`. `in` is a Rust keyword, so the field is `in_`.
pub struct AnnotationsParser {
	in_: SectionReader,
	ext: SectionReader,

	offset: i32,
	fields_count: i32,
	methods_count: i32,
	params_ref_count: i32,
}

impl AnnotationsParser {
	/// Java `public AnnotationsParser(SectionReader in, SectionReader ext)`.
	pub fn new(in_: SectionReader, ext: SectionReader) -> AnnotationsParser {
		AnnotationsParser { in_, ext, offset: 0, fields_count: 0, methods_count: 0, params_ref_count: 0 }
	}

	/// Java `public AnnotationsParser copy()`.
	pub fn copy(&self) -> AnnotationsParser {
		AnnotationsParser::new(self.in_.copy(), self.ext.copy())
	}

	/// Java `public void setOffset(int offset)`.
	pub fn set_offset(&mut self, offset: i32) {
		self.offset = offset;
		if offset == 0 {
			self.fields_count = 0;
			self.methods_count = 0;
			self.params_ref_count = 0;
		} else {
			self.in_.set_offset(offset);
			self.in_.pos(4);
			self.fields_count = self.in_.read_int();
			self.methods_count = self.in_.read_int();
			self.params_ref_count = self.in_.read_int();
		}
	}

	/// Java `public List<IAnnotation> readClassAnnotations()`.
	pub fn read_class_annotations(&mut self) -> JList<Shared<dyn IAnnotation>> {
		if self.offset == 0 {
			return JList::empty_list();
		}
		let class_annotations_offset = self.in_.abs_pos(self.offset).read_int();
		self.read_annotation_list(class_annotations_offset)
	}

	/// Java `public Map<Integer, Integer> readFieldsAnnotationOffsetMap()`.
	/// `Collections.emptyMap()` -> a fresh empty `HashMap` (no Java caller mutates the result).
	pub fn read_fields_annotation_offset_map(&mut self) -> HashMap<i32, i32> {
		if self.fields_count == 0 {
			return HashMap::new();
		}
		self.in_.pos(4 * 4);
		let mut map: HashMap<i32, i32> = HashMap::with_capacity(self.fields_count as usize);
		let mut i = 0;
		while i < self.fields_count {
			let field_idx = self.in_.read_int();
			let field_ann_offset = self.in_.read_int();
			map.insert(field_idx, field_ann_offset);
			i += 1;
		}
		map
	}

	/// Java `public Map<Integer, Integer> readMethodsAnnotationOffsetMap()`.
	pub fn read_methods_annotation_offset_map(&mut self) -> HashMap<i32, i32> {
		if self.methods_count == 0 {
			return HashMap::new();
		}
		self.in_.pos((4 * 4i32).wrapping_add(self.fields_count.wrapping_mul(2).wrapping_mul(4)));
		let mut map: HashMap<i32, i32> = HashMap::with_capacity(self.methods_count as usize);
		let mut i = 0;
		while i < self.methods_count {
			let method_idx = self.in_.read_int();
			let method_ann_offset = self.in_.read_int();
			map.insert(method_idx, method_ann_offset);
			i += 1;
		}
		map
	}

	/// Java `public Map<Integer, Integer> readMethodParamsAnnRefOffsetMap()`.
	pub fn read_method_params_ann_ref_offset_map(&mut self) -> HashMap<i32, i32> {
		if self.params_ref_count == 0 {
			return HashMap::new();
		}
		self.in_.pos(
			(4 * 4i32)
				.wrapping_add(self.fields_count.wrapping_mul(2).wrapping_mul(4))
				.wrapping_add(self.methods_count.wrapping_mul(2).wrapping_mul(4)),
		);
		let mut map: HashMap<i32, i32> = HashMap::with_capacity(self.params_ref_count as usize);
		let mut i = 0;
		while i < self.params_ref_count {
			let method_idx = self.in_.read_int();
			let method_ann_ref_offset = self.in_.read_int();
			map.insert(method_idx, method_ann_ref_offset);
			i += 1;
		}
		map
	}

	/// Java `public List<IAnnotation> readAnnotationList(int offset)`.
	pub fn read_annotation_list(&mut self, offset: i32) -> JList<Shared<dyn IAnnotation>> {
		if offset == 0 {
			return JList::empty_list();
		}
		self.in_.abs_pos(offset);
		let size = self.in_.read_int();
		if size == 0 {
			return JList::empty_list();
		}
		let mut list: JList<Shared<dyn IAnnotation>> = JList::with_capacity(size as usize);
		let pos = self.in_.get_abs_pos();
		let mut i: i32 = 0;
		while i < size {
			self.in_.abs_pos(pos.wrapping_add(i.wrapping_mul(4)));
			let ann_offset = self.in_.read_int();
			self.in_.abs_pos(ann_offset);
			list.add(read_annotation(&mut self.in_, &mut self.ext, true));
			i += 1;
		}
		list
	}

	/// Java `public List<List<IAnnotation>> readAnnotationRefList(int offset)`.
	pub fn read_annotation_ref_list(&mut self, offset: i32) -> JList<JList<Shared<dyn IAnnotation>>> {
		if offset == 0 {
			return JList::empty_list();
		}
		self.in_.abs_pos(offset);
		let size = self.in_.read_int();
		if size == 0 {
			return JList::empty_list();
		}
		let mut list: JList<JList<Shared<dyn IAnnotation>>> = JList::with_capacity(size as usize);
		let mut i: i32 = 0;
		while i < size {
			let ref_off = self.in_.read_int();
			let pos = self.in_.get_abs_pos();
			list.add(self.read_annotation_list(ref_off));
			self.in_.abs_pos(pos);
			i += 1;
		}
		list
	}

	/// Java `public EncodedValue parseEncodedValue(SectionReader in)`.
	pub fn parse_encoded_value(&mut self, in_: &mut SectionReader) -> EncodedValue {
		encoded_value_parser::parse_value(in_, &mut self.ext)
	}

	/// Java `public List<EncodedValue> parseEncodedArray(SectionReader in)`.
	pub fn parse_encoded_array(&mut self, in_: &mut SectionReader) -> JList<EncodedValue> {
		encoded_value_parser::parse_encoded_array(in_, &mut self.ext)
	}
}

/// Java `public static IAnnotation readAnnotation(SectionReader in, SectionReader ext, boolean readVisibility)`.
pub fn read_annotation(in_: &mut SectionReader, ext: &mut SectionReader, read_visibility: bool) -> Shared<dyn IAnnotation> {
	let mut visibility: Option<AnnotationVisibility> = None;
	if read_visibility {
		let v = in_.read_u_byte();
		visibility = Some(get_visibility_value(v));
	}
	let type_index = in_.read_uleb128();
	let size = in_.read_uleb128();
	// JAVA: `new LinkedHashMap<>(size)` (insertion order); OWNERSHIP.tsv types
	// `JadxAnnotation.values` as `java_util::HashMap<JStr, EncodedValue>`, so the map built here
	// follows the table (see guide_gaps: iteration order differs from Java's LinkedHashMap).
	// The fix is a tools/ownership/overrides.tsv row typing `JadxAnnotation.values` as
	// `java_util::LinkedHashMap<JStr, EncodedValue>`; then switch this map to LinkedHashMap.
	let mut values: HashMap<JStr, EncodedValue> = HashMap::with_capacity(size as usize);
	let mut i: i32 = 0;
	while i < size {
		let name_idx = in_.read_uleb128();
		// Java `String name` may be null only for NO_INDEX, which a valid annotation element never holds.
		let name = ext.get_string(name_idx).expect("NPE: annotation element name is null");
		values.insert(name, encoded_value_parser::parse_value(in_, ext));
		i += 1;
	}
	// JadxAnnotation.type is non-null per OWNERSHIP.tsv.
	let type_ = ext.get_type(type_index).expect("NPE: annotation type is null");
	match visibility {
		Some(visibility) => Shared::new(JadxAnnotation::new(visibility, type_, values)).upcast(|a| a as _),
		None => todo!(
			"AnnotationsParser.java:153: readVisibility=false passes a null visibility to JadxAnnotation, but OWNERSHIP.tsv types JadxAnnotation.visibility as non-null AnnotationVisibility; needs an overrides.tsv row (Option<AnnotationVisibility>)"
		),
	}
}

/// Java `private static AnnotationVisibility getVisibilityValue(int value)`.
fn get_visibility_value(value: i32) -> AnnotationVisibility {
	match value {
		0 => AnnotationVisibility::BUILD,
		1 => AnnotationVisibility::RUNTIME,
		2 => AnnotationVisibility::SYSTEM,
		_ => {
			let msg = JStrBuilder::new()
				.append_str("Unknown annotation visibility value: ")
				.append_str(&value.to_string())
				.build();
			throw(new_string(msg))
		}
	}
}
