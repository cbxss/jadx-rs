// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/DexReader.java

// NOTE (guide gap): `jadx_java::java` has no `nio` module yet (`java.nio.ByteBuffer`). Same shape
// as `jadx-core/.../binary_xml_strings.rs`: `jadx_java::java::nio::ByteBuffer` with
// `ByteBuffer::wrap(Vec<u8>)`, `.array()` and the little-endian reads. Phase 4 reports the
// missing module.
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_java::java::nio::ByteBuffer;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;
use jadx_java::jarc::JArc;

use crate::plugins::input::dex::sections::annotations::annotations_parser::AnnotationsParser;
use crate::plugins::input::dex::sections::dex_class_data::DexClassData;
use crate::plugins::input::dex::sections::dex_header::DexHeader;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// Java `public class DexReader`.
///
/// Fields (OWNERSHIP.tsv, all `final`): `uniqId: i32`, `inputFileName: JStr`, `buf: ByteBuffer`,
/// `header: DexHeader` (owned; `None` only while the constructor reads it, resolved question 13c).
///
/// `Clone`: `SectionReader` holds a `DexReader` value (OWNERSHIP.tsv); the clone shares the `buf`
/// storage and copies the final fields.
///
/// Layout (PORTING.md 25 L4): every field is final and nothing mutates a `DexReader`, so the
/// fields sit in one shared immutable block and a clone is a pointer copy (8 B instead of
/// 136 B). Each method's code reader holds a `SectionReader` that holds a `DexReader`, so this
/// is per method. Values read through a clone are the same as through a field-by-field copy.
#[derive(Clone)]
pub struct DexReader {
	fields: JArc<DexReaderFields>,
}

/// The final fields of `DexReader` (see the type docs).
struct DexReaderFields {
	uniq_id: i32,
	input_file_name: JStr,
	buf: ByteBuffer,
	header: Option<DexHeader>,
}

const _: () = assert!(std::mem::size_of::<DexReader>() == 8);

impl DexReader {
	/// Java `public DexReader(int uniqId, String inputFileName, byte[] content, int offset)`.
	/// Single constructor, so it is `new` (no `DexReader` row in OVERLOADS.tsv).
	pub fn new(uniq_id: i32, input_file_name: JStr, content: Vec<u8>, offset: i32) -> DexReader {
		DexReader::new_from_buffer(uniq_id, input_file_name, ByteBuffer::wrap(content), offset)
	}

	/// Not Java (PORTING.md §33 E1): the constructor over an existing buffer, which must look like
	/// `ByteBuffer.wrap(content)` (position 0, limit = capacity = content length, BIG_ENDIAN), e.g.
	/// a read-only view of an uncompressed dex entry in the mapped APK. Readers of one container
	/// share the buffer, as Java's sub-DEX readers share one `content` array.
	pub fn new_from_buffer(uniq_id: i32, input_file_name: JStr, buf: ByteBuffer, offset: i32) -> DexReader {
		// JAVA: this.header = new DexHeader(new SectionReader(this, offset));
		// `header` is `None` until assigned (resolved question 13c): the `SectionReader` clone taken
		// here has no header, and `DexHeader`'s constructor only reads bytes through it.
		let reader = DexReader {
			fields: JArc::new(DexReaderFields { uniq_id, input_file_name, buf, header: None }),
		};
		let header = DexHeader::new(&mut SectionReader::new_dex_reader_int(&reader, offset));
		// `this.header = ...`: the reader under construction gets its header; the clone taken
		// above keeps `None`, as before.
		let f = &reader.fields;
		DexReader {
			fields: JArc::new(DexReaderFields {
				uniq_id: f.uniq_id,
				input_file_name: f.input_file_name.clone(),
				buf: f.buf.clone(),
				header: Some(header),
			}),
		}
	}

	/// Java `public void visitClasses(Consumer<IClassData> consumer)`.
	pub fn visit_classes(&self, consumer: &mut dyn FnMut(Shared<dyn IClassData>)) {
		let count = self.get_header().get_class_defs_size();
		if count == 0 {
			return;
		}
		let class_defs_off = self.get_header().get_class_defs_off();
		// JAVA: SectionReader in = new SectionReader(this, classDefsOff);
		// `in` is aliased: `classData` keeps the same object and sees the `shiftOffset` below.
		let in_ = Shared::new(SectionReader::new_dex_reader_int(self, class_defs_off));
		// JAVA: new AnnotationsParser(in.copy(), in.copy());
		// One guard for both copies: a second `in_.get()` while the first guard lives deadlocks.
		let annotations_parser = {
			let in_ref = in_.get();
			AnnotationsParser::new(in_ref.copy(), in_ref.copy())
		};
		// JAVA: DexClassData classData = new DexClassData(in, annotationsParser);
		let class_data: Shared<dyn IClassData> =
			Shared::new(DexClassData::new(in_.clone(), annotations_parser)).upcast(|a| a as _);
		for _ in 0..count {
			// JAVA: consumer.accept(classData);
			consumer(class_data.clone());
			// JAVA: in.shiftOffset(DexClassData.SIZE);
			in_.get().shift_offset(DexClassData::SIZE);
		}
	}

	/// Java `public ByteBuffer getBuf()`.
	pub fn get_buf(&self) -> &ByteBuffer {
		&self.fields.buf
	}

	/// Java `public DexHeader getHeader()`.
	pub fn get_header(&self) -> &DexHeader {
		self.fields.header.as_ref().expect("DexReader.header read before assignment")
	}

	/// Java `public String getInputFileName()`.
	pub fn get_input_file_name(&self) -> &JStr {
		&self.fields.input_file_name
	}

	/// Java `public int getUniqId()`.
	pub fn get_uniq_id(&self) -> i32 {
		self.fields.uniq_id
	}

	/// Java `public String toString()`: `return inputFileName;`.
	pub fn to_jstring(&self) -> JStr {
		self.fields.input_file_name.clone()
	}
}
