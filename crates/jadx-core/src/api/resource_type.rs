// Ported from jadx-core/src/main/java/jadx/api/ResourceType.java

use std::sync::LazyLock;

use crate::api::resources::resource_content_type::ResourceContentType;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::jstr::JStr;
use crate::java::util::{HashMap, JavaEnum};

/// Java `public enum ResourceType`. Constructor arguments (`contentType`, `exts`) are kept in the
/// accessors `get_content_type` / `get_exts`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResourceType {
	CODE,
	XML,
	ARSC,
	APK,
	FONT,
	IMG,
	ARCHIVE,
	VIDEOS,
	SOUNDS,
	JSON,
	TEXT,
	HTML,
	LIB,
	MANIFEST,
	UNKNOWN_BIN,
	UNKNOWN,
}

impl JavaEnum for ResourceType {
	const VALUES: &'static [Self] = &[
		ResourceType::CODE,
		ResourceType::XML,
		ResourceType::ARSC,
		ResourceType::APK,
		ResourceType::FONT,
		ResourceType::IMG,
		ResourceType::ARCHIVE,
		ResourceType::VIDEOS,
		ResourceType::SOUNDS,
		ResourceType::JSON,
		ResourceType::TEXT,
		ResourceType::HTML,
		ResourceType::LIB,
		ResourceType::MANIFEST,
		ResourceType::UNKNOWN_BIN,
		ResourceType::UNKNOWN,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ResourceType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ResourceType::CODE => "CODE",
			ResourceType::XML => "XML",
			ResourceType::ARSC => "ARSC",
			ResourceType::APK => "APK",
			ResourceType::FONT => "FONT",
			ResourceType::IMG => "IMG",
			ResourceType::ARCHIVE => "ARCHIVE",
			ResourceType::VIDEOS => "VIDEOS",
			ResourceType::SOUNDS => "SOUNDS",
			ResourceType::JSON => "JSON",
			ResourceType::TEXT => "TEXT",
			ResourceType::HTML => "HTML",
			ResourceType::LIB => "LIB",
			ResourceType::MANIFEST => "MANIFEST",
			ResourceType::UNKNOWN_BIN => "UNKNOWN_BIN",
			ResourceType::UNKNOWN => "UNKNOWN",
		}
	}

	/// Java `Enum.toString()` (not overridden in ResourceType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Constructor argument `contentType` of each constant.
	pub fn get_content_type(self) -> ResourceContentType {
		match self {
			ResourceType::CODE => ResourceContentType::CONTENT_BINARY,
			ResourceType::XML => ResourceContentType::CONTENT_TEXT,
			ResourceType::ARSC => ResourceContentType::CONTENT_TEXT,
			ResourceType::APK => ResourceContentType::CONTENT_BINARY,
			ResourceType::FONT => ResourceContentType::CONTENT_BINARY,
			ResourceType::IMG => ResourceContentType::CONTENT_BINARY,
			ResourceType::ARCHIVE => ResourceContentType::CONTENT_BINARY,
			ResourceType::VIDEOS => ResourceContentType::CONTENT_BINARY,
			ResourceType::SOUNDS => ResourceContentType::CONTENT_BINARY,
			ResourceType::JSON => ResourceContentType::CONTENT_TEXT,
			ResourceType::TEXT => ResourceContentType::CONTENT_TEXT,
			ResourceType::HTML => ResourceContentType::CONTENT_TEXT,
			ResourceType::LIB => ResourceContentType::CONTENT_BINARY,
			ResourceType::MANIFEST => ResourceContentType::CONTENT_TEXT,
			ResourceType::UNKNOWN_BIN => ResourceContentType::CONTENT_BINARY,
			ResourceType::UNKNOWN => ResourceContentType::CONTENT_UNKNOWN,
		}
	}

	/// Constructor varargs `exts` of each constant, as literals (Java `String...`).
	fn ext_literals(self) -> &'static [&'static str] {
		match self {
			ResourceType::CODE => &[".dex", ".jar", ".class"],
			ResourceType::XML => &[".xml"],
			ResourceType::ARSC => &[".arsc"],
			ResourceType::APK => &[".apk", ".apkm", ".apks"],
			ResourceType::FONT => &[".ttf", ".ttc", ".otf"],
			ResourceType::IMG => &[".png", ".gif", ".jpg", ".jpeg", ".webp", ".bmp", ".tiff"],
			ResourceType::ARCHIVE => &[
				".zip", ".rar", ".7zip", ".7z", ".arj", ".tar", ".gzip", ".bzip", ".bzip2", ".cab", ".cpio", ".ar", ".gz", ".tgz", ".bz2",
			],
			ResourceType::VIDEOS => &[".mp4", ".mkv", ".webm", ".avi", ".flv", ".3gp"],
			ResourceType::SOUNDS => &[".aac", ".ogg", ".opus", ".mp3", ".wav", ".wma", ".mid", ".midi"],
			ResourceType::JSON => &[".json"],
			ResourceType::TEXT => &[".txt", ".ini", ".conf", ".yaml", ".properties", ".js", ".java", ".kt", ".md"],
			ResourceType::HTML => &[".html", ".htm"],
			ResourceType::LIB => &[".so"],
			ResourceType::MANIFEST => &[],
			ResourceType::UNKNOWN_BIN => &[".bin"],
			ResourceType::UNKNOWN => &[],
		}
	}

	/// `getExts()`: the `exts` array of this constant (Java `String[]`, held by the enum).
	pub fn get_exts(self) -> &'static [JStr] {
		&EXTS[self.ordinal()]
	}
}

/// `exts` arrays by ordinal (JStr is not const-constructible, so built on first use).
static EXTS: LazyLock<Vec<Box<[JStr]>>> = LazyLock::new(|| {
	ResourceType::VALUES
		.iter()
		.map(|t| t.ext_literals().iter().map(|s| JStr::from(*s)).collect::<Vec<JStr>>().into_boxed_slice())
		.collect()
});

/// `private static final Map<String, ResourceType> EXT_MAP`, filled by the enum's `static {}`
/// block. Duplicate extensions throw `JadxRuntimeException` on first use.
static EXT_MAP: LazyLock<HashMap<JStr, ResourceType>> = LazyLock::new(|| {
	let mut ext_map: HashMap<JStr, ResourceType> = HashMap::new();
	for &r#type in ResourceType::VALUES {
		for ext in r#type.get_exts() {
			let prev = ext_map.insert(ext.clone(), r#type);
			if prev.is_some() {
				crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Duplicate extension in ResourceType: {}", ext);
			}
		}
	}
	ext_map
});

impl ResourceType {
	/// Java `public static ResourceType getFileType(String fileName)`.
	pub fn get_file_type(file_name: &JStr) -> ResourceType {
		if file_name.ends_with(&JStr::from("/resources.pb")) {
			return ResourceType::ARSC;
		}
		let dot = file_name.last_index_of_char(b'.' as u16);
		if dot != -1 {
			let ext: JStr = todo!(
				"ResourceType.java:68: needs crate::java::jstr::JStr::to_lower_case_root() (String.toLowerCase(Locale.ROOT)) applied to file_name.substring_from(dot); not in jadx-java jstr.rs"
			);
			if let Some(res_type) = EXT_MAP.get(&ext).copied() {
				if res_type == ResourceType::XML && *file_name == "AndroidManifest.xml" {
					return ResourceType::MANIFEST;
				}
				return res_type;
			}
		}
		ResourceType::UNKNOWN
	}
}
