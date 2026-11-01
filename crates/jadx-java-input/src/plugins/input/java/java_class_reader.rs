// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaClassReader.java

use std::fmt;

use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaClassReader`.
///
/// Fields (OWNERSHIP.tsv, all `final`): `id: i32`, `fileName: JStr`, `data: Box<[i8]>`.
///
/// `Clone`: `JavaClassData` and `ConstPoolReader` hold a `JavaClassReader` value (OWNERSHIP.tsv);
/// all fields are final and never written, so a copy reads exactly what Java's shared reference
/// reads.
#[derive(Clone)]
pub struct JavaClassReader {
	id: i32,
	file_name: JStr,
	data: Box<[i8]>,
}

impl JavaClassReader {
	/// Java `public JavaClassReader(int id, String fileName, byte[] data)`.
	/// Single constructor, so it is `new` (no `JavaClassReader` row in OVERLOADS.tsv).
	pub fn new(id: i32, file_name: JStr, data: Box<[i8]>) -> JavaClassReader {
		JavaClassReader { id, file_name, data }
	}

	/// Java `public IClassData loadClassData()`.
	pub fn load_class_data(&self) -> Shared<dyn IClassData> {
		// JAVA: return new JavaClassData(this);
		// `JavaClassData.clsReader` is a `JavaClassReader` value (OWNERSHIP.tsv): pass a clone.
		// `JavaClassData::new` already returns the `Shared` handle (built with `new_cyclic`).
		JavaClassData::new(self.clone()).upcast(|a| a as _)
	}

	/// Java `public int getId()`.
	pub fn get_id(&self) -> i32 {
		self.id
	}

	/// Java `public String getFileName()`.
	pub fn get_file_name(&self) -> &JStr {
		&self.file_name
	}

	/// Java `public byte[] getData()`.
	pub fn get_data(&self) -> &[i8] {
		&self.data
	}

	/// Java `public String toString()`: `return fileName;`.
	pub fn to_jstring(&self) -> JStr {
		self.file_name.clone()
	}
}

jadx_core::java_to_string_no_cx!(JavaClassReader);

impl fmt::Display for JavaClassReader {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}
