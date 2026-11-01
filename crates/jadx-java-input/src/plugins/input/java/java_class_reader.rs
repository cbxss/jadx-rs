// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaClassReader.java

use std::sync::Arc;

use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaClassReader`.
///
/// Held as `Arc<JavaClassReader>`: every `JavaClassData` loaded from it keeps the same reader
/// (Java reference), and `data` is shared with the class data readers (Java shares the array).
#[derive(Debug)]
pub struct JavaClassReader {
	id: i32,
	file_name: JStr,
	data: Arc<[i8]>,
}

impl JavaClassReader {
	/// Java `public JavaClassReader(int id, String fileName, byte[] data)`.
	pub fn new(id: i32, file_name: JStr, data: Vec<i8>) -> Arc<JavaClassReader> {
		Arc::new(JavaClassReader { id, file_name, data: Arc::from(data) })
	}

	/// Java `public IClassData loadClassData()`.
	pub fn load_class_data(self: &Arc<Self>) -> Shared<dyn IClassData> {
		Shared::new(JavaClassData::new(self.clone())).upcast(|a| a as _)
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
	pub fn get_data(&self) -> &Arc<[i8]> {
		&self.data
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		self.file_name.clone()
	}
}
