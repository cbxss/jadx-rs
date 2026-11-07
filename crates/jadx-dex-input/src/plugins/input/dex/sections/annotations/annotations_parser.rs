// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/annotations/AnnotationsParser.java

use jadx_java::java::exceptions::{throw, ILLEGAL_ARGUMENT_EXCEPTION, OUT_OF_MEMORY_ERROR};
use jadx_java::java::util::{HashMap, LinkedHashMap};
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::jthrow;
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
		if self.fields_count < 0 {
			// JAVA: new HashMap<>(fieldsCount) throws for a negative initial capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal initial capacity: {}", self.fields_count);
		}
		// JAVA: `HashMap(int)` only sets a threshold and allocates its table on the first put, so the
		// untrusted count does not pre-size the map (a huge count must not allocate gigabytes up front).
		let mut map: HashMap<i32, i32> = HashMap::new();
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
		if self.methods_count < 0 {
			// JAVA: new HashMap<>(methodsCount) throws for a negative initial capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal initial capacity: {}", self.methods_count);
		}
		// JAVA: `HashMap(int)` only sets a threshold and allocates its table on the first put, so the
		// untrusted count does not pre-size the map (a huge count must not allocate gigabytes up front).
		let mut map: HashMap<i32, i32> = HashMap::new();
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
		if self.params_ref_count < 0 {
			// JAVA: new HashMap<>(paramsRefCount) throws for a negative initial capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal initial capacity: {}", self.params_ref_count);
		}
		// JAVA: `HashMap(int)` only sets a threshold and allocates its table on the first put, so the
		// untrusted count does not pre-size the map (a huge count must not allocate gigabytes up front).
		let mut map: HashMap<i32, i32> = HashMap::new();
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
		if size < 0 {
			// JAVA: new ArrayList<>(size) throws for a negative capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", size);
		}
		let mut list: JList<Shared<dyn IAnnotation>> = array_list_with_capacity(size);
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
		if size < 0 {
			// JAVA: new ArrayList<>(size) throws for a negative capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", size);
		}
		let mut list: JList<JList<Shared<dyn IAnnotation>>> = array_list_with_capacity(size);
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
	// JAVA: `new LinkedHashMap<>(size)` (insertion order = dex declaration order). `HashMap(int)`
	// throws for a negative capacity and allocates its table only on the first put, so `size` (a
	// raw uleb128, untrusted) is not used to pre-size the map: it only sets Java's threshold.
	if size < 0 {
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal initial capacity: {}", size);
	}
	let mut values: LinkedHashMap<JStr, EncodedValue> = LinkedHashMap::default();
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
	Shared::new(JadxAnnotation::new(visibility, type_, values)).upcast(|a| a as _)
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

/// Java `new ArrayList<>(size)` for a non-negative `size`: the backing array is allocated eagerly,
/// and an allocation the heap cannot hold is `OutOfMemoryError` (not a process abort).
pub(crate) fn array_list_with_capacity<T>(size: i32) -> JList<T> {
	let mut v: Vec<T> = Vec::new();
	if v.try_reserve_exact(size as usize).is_err() {
		jthrow!(OUT_OF_MEMORY_ERROR, "Java heap space");
	}
	JList::from(v)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::plugins::input::dex::dex_reader::DexReader;
	use jadx_java::java::exceptions::java_try;

	/// A dex header (endian tag, and an empty map list after the data) followed by `data` at 0x70.
	fn reader(data: &[i32]) -> SectionReader {
		let mut bytes = vec![0u8; 0x70];
		bytes[..8].copy_from_slice(b"dex\n035\0");
		bytes[0x28..0x2C].copy_from_slice(&0x12345678i32.to_le_bytes());
		let map_list_off = 0x70 + 4 * data.len() as i32;
		bytes[0x34..0x38].copy_from_slice(&map_list_off.to_le_bytes());
		for v in data.iter().chain(&[0]) {
			bytes.extend_from_slice(&v.to_le_bytes());
		}
		let dex = DexReader::new(0, JStr::from("t.dex"), bytes, 0);
		SectionReader::new_dex_reader_int(&dex, 0)
	}

	fn iae(f: impl FnOnce()) -> String {
		let e = java_try(|| {
			f();
			Ok(())
		})
		.unwrap_err();
		assert!(e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION), "{}: {:?}", e.class.name, e.get_message().map(|m| m.to_string()));
		e.get_message().unwrap().to_string()
	}

	/// Negative counts from a corrupt annotations directory: Java's `new HashMap<>(n)` and
	/// `new ArrayList<>(n)` throw IllegalArgumentException with the JDK 25 messages.
	#[test]
	fn negative_counts_throw_like_java_collections() {
		// directory at 0x70: class annotations off, fields, methods, params; a list size -5 at 0x80
		let mk = || {
			let mut p = AnnotationsParser::new(reader(&[0, -1, -2, -3, -5]), reader(&[]));
			p.set_offset(0x70);
			p
		};
		assert_eq!(iae(|| drop(mk().read_fields_annotation_offset_map())), "Illegal initial capacity: -1");
		assert_eq!(iae(|| drop(mk().read_methods_annotation_offset_map())), "Illegal initial capacity: -2");
		assert_eq!(iae(|| drop(mk().read_method_params_ann_ref_offset_map())), "Illegal initial capacity: -3");
		assert_eq!(iae(|| drop(mk().read_annotation_list(0x80))), "Illegal Capacity: -5");
		assert_eq!(iae(|| drop(mk().read_annotation_ref_list(0x80))), "Illegal Capacity: -5");
	}

	/// A huge directory count (Java: `new HashMap<>(n)` allocates nothing up front) reads on and
	/// fails at the end of the data instead of pre-allocating a multi-GB table; a huge list size
	/// (Java: `new ArrayList<>(n)` allocates `Object[n]` eagerly) is `OutOfMemoryError`.
	#[test]
	fn huge_counts_do_not_preallocate() {
		let mk = || {
			let mut p = AnnotationsParser::new(reader(&[0, i32::MAX, 0, 0, i32::MAX]), reader(&[]));
			p.set_offset(0x70);
			p
		};
		let e = java_try(|| {
			drop(mk().read_fields_annotation_offset_map());
			Ok(())
		})
		.unwrap_err();
		assert!(!e.is_instance_of(&OUT_OF_MEMORY_ERROR), "{}", e.class.name);
		let e = java_try(|| {
			drop(array_list_with_capacity::<[u8; 1 << 20]>(i32::MAX));
			Ok(())
		})
		.unwrap_err();
		assert!(e.is_instance_of(&OUT_OF_MEMORY_ERROR), "{}", e.class.name);
		assert_eq!(e.get_message().unwrap().to_string(), "Java heap space");
	}

	/// `readAnnotation` with an element count of -1 (uleb128 `FF FF FF FF 0F`): Java's
	/// `new LinkedHashMap<>(size)` throws `Illegal initial capacity: -1` (JDK 25).
	#[test]
	fn negative_annotation_size_is_illegal_initial_capacity() {
		// at 0x70: type_idx uleb 0x00, size uleb FF FF FF FF 0F
		let words = [i32::from_le_bytes([0x00, 0xFF, 0xFF, 0xFF]), i32::from_le_bytes([0xFF, 0x0F, 0, 0])];
		let msg = iae(|| {
			let mut in_ = reader(&words);
			in_.abs_pos(0x70);
			let mut ext = reader(&[]);
			drop(read_annotation(&mut in_, &mut ext, false));
		});
		assert_eq!(msg, "Illegal initial capacity: -1");
	}
}
