// Ported from jadx-core/src/main/java/jadx/core/utils/FileSignature.java

use crate::ir::Shared;
use crate::java::exceptions::{throw, JavaThrowable, RUNTIME_EXCEPTION};
use crate::java::jstr::JStr;

/// `public class FileSignature`. TYPES.tsv equality is `identity` (Java `==`), so the class is a
/// `Shared`-backed handle like `AccessInfo` and `PackageInfo`; Java never overrides `equals`/`hashCode`.
pub struct FileSignature(Shared<FileSignatureData>);

struct FileSignatureData {
	/// `private final byte[] signatureBytes;`
	signature_bytes: Box<[i8]>,
	/// `private final String fileType;`
	file_type: JStr,
}

impl FileSignature {
	/// `public FileSignature(String fileType, String signatureHex)`
	pub fn new(file_type: JStr, signature_hex: JStr) -> FileSignature {
		// JAVA: String[] parts = signatureHex.split(" ");
		// Semantics needed: String.split(" ") drops trailing empty fields, keeps a leading empty
		// field, and "" -> [""].
		let parts: Vec<JStr> = todo!(
			"FileSignature.java:9: needs crate::java::JStr::split(\" \") (String.split with a literal single-space regex; trailing empty strings removed, leading empty kept, \"\" -> [\"\"])"
		);
		// JAVA: this.signatureBytes = new byte[parts.length];
		let mut signature_bytes: Vec<i8> = vec![0; parts.len()];
		for i in 0..parts.len() {
			// JAVA: if (parts[i].length() != 2) throw new RuntimeException(signatureHex);
			if parts[i].len_utf16() != 2 {
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, signature_hex.clone()));
			}
			// JAVA: if (!parts[i].equals("??")) { this.signatureBytes[i] = (byte) Integer.parseInt(parts[i], 16); }
			if parts[i] != JStr::from("??") {
				// Semantics needed: Integer.parseInt(s, 16) accepts an optional leading '+' or '-';
				// NumberFormatException message is `For input string: "<s>" under radix 16`.
				let parsed: i32 = todo!(
					"FileSignature.java:16: needs crate::java::Integer::parse_int(s, 16) (Integer.parseInt with radix 16; optional leading sign; NumberFormatException \"For input string: \\\"<s>\\\" under radix 16\")"
				);
				signature_bytes[i] = parsed as i8;
			}
		}
		FileSignature(Shared::new(FileSignatureData {
			signature_bytes: signature_bytes.into_boxed_slice(),
			file_type,
		}))
	}

	/// `public String getFileType()`
	pub fn get_file_type(&self) -> JStr {
		self.0.get().file_type.clone()
	}
}

/// `public static boolean matches(FileSignature sig, byte[] data)`
pub fn matches(sig: &FileSignature, data: &[i8]) -> bool {
	let s = sig.0.get();
	if data.len() < s.signature_bytes.len() {
		return false;
	}
	for i in 0..s.signature_bytes.len() {
		let b = s.signature_bytes[i];
		if b != data[i] {
			return false;
		}
	}
	true
}
