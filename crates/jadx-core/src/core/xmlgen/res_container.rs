// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ResContainer.java

use std::cmp::Ordering;

use crate::api::i_code_info::ICodeInfo;
use crate::api::resource_file::ResourceFile;
use crate::ir::Shared;
use crate::java::hash::JavaHash;
use crate::java::util::JavaEnum;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public enum DataType`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DataType {
	TEXT,
	DECODED_DATA,
	RES_LINK,
	RES_TABLE,
}

impl JavaEnum for DataType {
	const VALUES: &'static [Self] = &[DataType::TEXT, DataType::DECODED_DATA, DataType::RES_LINK, DataType::RES_TABLE];

	fn ordinal(self) -> usize {
		match self {
			DataType::TEXT => 0,
			DataType::DECODED_DATA => 1,
			DataType::RES_LINK => 2,
			DataType::RES_TABLE => 3,
		}
	}
}

impl DataType {
	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			DataType::TEXT => "TEXT",
			DataType::DECODED_DATA => "DECODED_DATA",
			DataType::RES_LINK => "RES_LINK",
			DataType::RES_TABLE => "RES_TABLE",
		}
	}

	/// Java `Enum.toString()` (= `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `private final Object data` (OWNERSHIP.tsv `OBJECT_TYPE`: one variant per stored type,
/// selected by `DataType`).
#[derive(Clone)]
pub enum ResData {
	/// `DataType.TEXT`: an `ICodeInfo`.
	Text(Shared<dyn ICodeInfo>),
	/// `DataType.DECODED_DATA`: a `byte[]`.
	Decoded(Box<[i8]>),
	/// `DataType.RES_LINK`: a `ResourceFile`.
	ResLink(ResourceFile),
	/// `DataType.RES_TABLE`: the root `ICodeInfo`.
	ResTable(Shared<dyn ICodeInfo>),
}

/// Java `public class ResContainer implements Comparable<ResContainer>`.
/// TYPES.tsv: value scope, `java` equality (by `name`).
#[derive(Clone)]
pub struct ResContainer {
	/// Java `private final DataType dataType`.
	data_type: DataType,
	/// Java `private final String name`.
	name: JStr,
	/// Java `private final Object data`.
	data: ResData,
	/// Java `private final List<ResContainer> subFiles`.
	sub_files: JList<ResContainer>,
}

/// Java `public static ResContainer textResource(String name, ICodeInfo content)`.
pub fn text_resource(name: JStr, content: Shared<dyn ICodeInfo>) -> ResContainer {
	ResContainer::new(name, JList::empty_list(), ResData::Text(content), DataType::TEXT)
}

/// Java `public static ResContainer decodedData(String name, byte[] data)`.
pub fn decoded_data(name: JStr, data: Box<[i8]>) -> ResContainer {
	ResContainer::new(name, JList::empty_list(), ResData::Decoded(data), DataType::DECODED_DATA)
}

/// Java `public static ResContainer resourceFileLink(ResourceFile resFile)`.
pub fn resource_file_link(res_file: ResourceFile) -> ResContainer {
	let name = res_file.get_deobf_name().clone();
	ResContainer::new(name, JList::empty_list(), ResData::ResLink(res_file), DataType::RES_LINK)
}

/// Java `public static ResContainer resourceTable(String name, List<ResContainer> subFiles,
/// ICodeInfo rootContent)`.
pub fn resource_table(name: JStr, sub_files: JList<ResContainer>, root_content: Shared<dyn ICodeInfo>) -> ResContainer {
	ResContainer::new(name, sub_files, ResData::ResTable(root_content), DataType::RES_TABLE)
}

impl ResContainer {
	/// Java `private ResContainer(String name, List<ResContainer> subFiles, Object data,
	/// DataType dataType)`. The `Objects.requireNonNull` checks are enforced by the non-`Option`
	/// parameter types.
	fn new(name: JStr, sub_files: JList<ResContainer>, data: ResData, data_type: DataType) -> ResContainer {
		ResContainer { name, sub_files, data, data_type }
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	/// Java `public String getFileName()`.
	pub fn get_file_name(&self) -> JStr {
		// JAVA: File.separatorChar
		let separator_char = std::path::MAIN_SEPARATOR as u16;
		self.name.replace(&JStr::from("/"), &JStr::from_utf16(&[separator_char]))
	}

	/// Java `public List<ResContainer> getSubFiles()`.
	pub fn get_sub_files(&self) -> &[ResContainer] {
		&self.sub_files
	}

	/// Java `public DataType getDataType()`.
	pub fn get_data_type(&self) -> DataType {
		self.data_type
	}

	/// Java `public ICodeInfo getText()`: `(ICodeInfo) data`.
	pub fn get_text(&self) -> Shared<dyn ICodeInfo> {
		match &self.data {
			ResData::Text(c) | ResData::ResTable(c) => c.clone(),
			_ => panic!("ClassCastException: ResContainer.data is not ICodeInfo"),
		}
	}

	/// Java `public byte[] getDecodedData()`: `(byte[]) data`.
	pub fn get_decoded_data(&self) -> &[i8] {
		match &self.data {
			ResData::Decoded(d) => d,
			_ => panic!("ClassCastException: ResContainer.data is not byte[]"),
		}
	}

	/// Java `public ResourceFile getResLink()`: `(ResourceFile) data`.
	pub fn get_res_link(&self) -> &ResourceFile {
		match &self.data {
			ResData::ResLink(r) => r,
			_ => panic!("ClassCastException: ResContainer.data is not ResourceFile"),
		}
	}

	/// Java `public int compareTo(ResContainer o)`.
	pub fn compare_to(&self, o: &ResContainer) -> Ordering {
		self.name.java_cmp(&o.name)
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Res{");
		sb.append(&self.name);
		sb.append_str(", type=");
		sb.append(&self.data_type.to_jstring());
		sb.append_str(", subFiles=");
		// JAVA: AbstractCollection.toString(): "[" + elements joined by ", " + "]"
		sb.append_char('[' as u16);
		for (i, sub) in self.sub_files.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(&sub.to_jstring());
		}
		sb.append_char(']' as u16);
		sb.append_char('}' as u16);
		sb.build()
	}
}

/// Java `public boolean equals(Object o)`: equal by `name`.
impl PartialEq for ResContainer {
	fn eq(&self, o: &Self) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		self.name == o.name
	}
}

impl Eq for ResContainer {}

/// Java `public int hashCode()`: `name.hashCode()`.
impl JavaHash for ResContainer {
	fn java_hash(&self) -> i32 {
		self.name.java_hash()
	}
}

impl PartialOrd for ResContainer {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

/// Java `Comparable<ResContainer>`.
impl Ord for ResContainer {
	fn cmp(&self, other: &Self) -> Ordering {
		self.compare_to(other)
	}
}

crate::java_to_string_no_cx!(ResContainer);
