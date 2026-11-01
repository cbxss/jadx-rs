// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/SimpleDexData.java

use jadx_java::java::{JStr, JStrBuilder};

use super::i_dex_data::IDexData;

/// Java `public class SimpleDexData implements IDexData`.
///
/// Value class (TYPES.tsv scope `value`, equality `identity`). Both fields are `private final`
/// and never null (OWNERSHIP.tsv): `fileName: JStr`, `content: Box<[i8]>`.
pub struct SimpleDexData {
	file_name: JStr,
	content: Box<[i8]>,
}

impl SimpleDexData {
	/// Java `public SimpleDexData(String fileName, byte[] content)`.
	///
	/// `Objects.requireNonNull` on both parameters: unreachable, since the fields are non-null per
	/// OWNERSHIP.tsv (`SimpleDexData.fileName`, `SimpleDexData.content`).
	pub fn new(file_name: JStr, content: Box<[i8]>) -> SimpleDexData {
		// JAVA: Objects.requireNonNull(fileName) unreachable — OWNERSHIP.tsv SimpleDexData.fileName non-null
		// JAVA: Objects.requireNonNull(content) unreachable — OWNERSHIP.tsv SimpleDexData.content non-null
		SimpleDexData { file_name, content }
	}

	/// Java `toString()`: `"DexData{" + fileName + ", size=" + content.length + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("DexData{");
		sb.append(&self.file_name);
		sb.append_str(", size=");
		sb.append_str(&(self.content.len() as i32).to_string());
		sb.append_char('}' as u16);
		sb.build()
	}
}

impl IDexData for SimpleDexData {
	/// Java `getFileName()`: returns the `fileName` field.
	fn get_file_name(&self) -> JStr {
		self.file_name.clone()
	}

	/// Java `getContent()`: returns the internal `content` array (live view).
	fn get_content(&self) -> &[i8] {
		&self.content
	}
}
