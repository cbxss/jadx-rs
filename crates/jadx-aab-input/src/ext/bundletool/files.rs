// Ported from bundletool 1.18.3 files.proto (com/android/bundle/Files.java)
//
// `com.android.bundle.Files` (`android.bundle`, proto3; PORTING.md resolved question 19n): the six
// messages of `files.proto` (verbatim copy in `proto/files.proto`) transcribed into static `MsgDef`
// tables of the schema-driven `protobuf` subset, plus one typed wrapper per message with the
// generated getters. Field order is the declaration order (`TargetedApexImage.build_info_path = 3`
// precedes `targeting = 2`), as in the compiled descriptor (`testdata/files_descriptor.txt`, printed
// from the 1.18.3 classes); TextFormat sorts by number. The `targeting` fields are messages of
// `targeting.proto` (`super::targeting`).
//
// jadx-aab-input uses `Assets` and `NativeLibraries` (`parse_from_input_stream` + `to_jstring`, the
// `ProtoAssetsConfigResContainerFactory` / `ProtoNativeConfigResContainerFactory` text).

use jadx_java::java::io::InputStream;
use jadx_java::java::{JResult, JStr};

use super::targeting::{
	ApexImageTargeting, AssetsDirectoryTargeting, NativeDirectoryTargeting, APEX_IMAGE_TARGETING,
	ASSETS_DIRECTORY_TARGETING, NATIVE_DIRECTORY_TARGETING,
};
use crate::ext::protobuf::message::{FieldDef, FieldType, Msg, MsgDef, Syntax};
use crate::ext::protobuf::text_format;

/// The members every generated message class shares.
macro_rules! message_common {
	($name:ident, $def:ident) => {
		impl $name {
			/// Wraps a parsed message of this type (a `getX()` of a containing message).
			pub fn from_msg(msg: Msg) -> $name {
				assert!(
					std::ptr::eq(msg.def(), &$def),
					"protobuf: {} is not {}",
					msg.def().name,
					$def.name
				);
				$name { msg }
			}

			/// The underlying schema-driven message.
			pub fn msg(&self) -> &Msg {
				&self.msg
			}

			/// `getDescriptor()`.
			pub fn get_descriptor() -> &'static MsgDef {
				&$def
			}

			/// `getDefaultInstance()`.
			pub fn get_default_instance() -> $name {
				$name { msg: Msg::default_instance(&$def) }
			}

			/// `parseFrom(byte[])`.
			pub fn parse_from_bytes(data: &[u8]) -> JResult<$name> {
				Ok($name { msg: Msg::parse_from_bytes(&$def, data)? })
			}

			/// `parseFrom(InputStream)`.
			pub fn parse_from_input_stream(input: &mut dyn InputStream) -> JResult<$name> {
				Ok($name { msg: Msg::parse_from_input_stream(&$def, input)? })
			}

			/// `toString()` = `TextFormat.printer().printToString(this)`.
			pub fn to_jstring(&self) -> JStr {
				text_format::print_to_string(&self.msg)
			}

			/// `getSerializedSize()`.
			pub fn get_serialized_size(&self) -> i32 {
				self.msg.get_serialized_size()
			}
		}

		impl From<Msg> for $name {
			fn from(msg: Msg) -> $name {
				$name::from_msg(msg)
			}
		}
	};
}

const fn field(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: None }
}

const fn repeated(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: true, oneof: None }
}

// ---------------------------------------------------------------------------------------------
// Descriptors (fields in declaration order)

/// `android.bundle.Assets`.
pub static ASSETS: MsgDef = MsgDef {
	name: "android.bundle.Assets",
	syntax: Syntax::Proto3,
	fields: &[repeated("directory", 1, FieldType::Message(&TARGETED_ASSETS_DIRECTORY))],
	oneofs: &[],
};

/// `android.bundle.NativeLibraries`.
pub static NATIVE_LIBRARIES: MsgDef = MsgDef {
	name: "android.bundle.NativeLibraries",
	syntax: Syntax::Proto3,
	fields: &[repeated("directory", 1, FieldType::Message(&TARGETED_NATIVE_DIRECTORY))],
	oneofs: &[],
};

/// `android.bundle.ApexImages` (`reserved 2`).
pub static APEX_IMAGES: MsgDef = MsgDef {
	name: "android.bundle.ApexImages",
	syntax: Syntax::Proto3,
	fields: &[repeated("image", 1, FieldType::Message(&TARGETED_APEX_IMAGE))],
	oneofs: &[],
};

/// `android.bundle.TargetedAssetsDirectory`.
pub static TARGETED_ASSETS_DIRECTORY: MsgDef = MsgDef {
	name: "android.bundle.TargetedAssetsDirectory",
	syntax: Syntax::Proto3,
	fields: &[
		field("path", 1, FieldType::String),
		field("targeting", 2, FieldType::Message(&ASSETS_DIRECTORY_TARGETING)),
	],
	oneofs: &[],
};

/// `android.bundle.TargetedNativeDirectory`.
pub static TARGETED_NATIVE_DIRECTORY: MsgDef = MsgDef {
	name: "android.bundle.TargetedNativeDirectory",
	syntax: Syntax::Proto3,
	fields: &[
		field("path", 1, FieldType::String),
		field("targeting", 2, FieldType::Message(&NATIVE_DIRECTORY_TARGETING)),
	],
	oneofs: &[],
};

/// `android.bundle.TargetedApexImage`.
pub static TARGETED_APEX_IMAGE: MsgDef = MsgDef {
	name: "android.bundle.TargetedApexImage",
	syntax: Syntax::Proto3,
	fields: &[
		field("path", 1, FieldType::String),
		field("build_info_path", 3, FieldType::String),
		field("targeting", 2, FieldType::Message(&APEX_IMAGE_TARGETING)),
	],
	oneofs: &[],
};

/// Every message of `files.proto`, in declaration order (`Files.getDescriptor().getMessageTypes()`).
pub static ALL_MESSAGES: &[&MsgDef] = &[
	&ASSETS,
	&NATIVE_LIBRARIES,
	&APEX_IMAGES,
	&TARGETED_ASSETS_DIRECTORY,
	&TARGETED_NATIVE_DIRECTORY,
	&TARGETED_APEX_IMAGE,
];

// ---------------------------------------------------------------------------------------------
// Messages

/// `com.android.bundle.Files.Assets` (`android.bundle.Assets`): the assets in the App Bundle.
#[derive(Clone, Debug, PartialEq)]
pub struct Assets {
	msg: Msg,
}

message_common!(Assets, ASSETS);

impl Assets {
	pub const DIRECTORY_FIELD_NUMBER: i32 = 1;

	pub fn get_directory_list(&self) -> Vec<TargetedAssetsDirectory> {
		self.msg.get_message_list(Self::DIRECTORY_FIELD_NUMBER).into_iter().map(TargetedAssetsDirectory::from_msg).collect()
	}

	pub fn get_directory_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::DIRECTORY_FIELD_NUMBER)
	}

	pub fn get_directory(&self, index: i32) -> TargetedAssetsDirectory {
		TargetedAssetsDirectory::from_msg(self.msg.get_message_at(Self::DIRECTORY_FIELD_NUMBER, index))
	}
}

/// `com.android.bundle.Files.NativeLibraries` (`android.bundle.NativeLibraries`): the native
/// libraries in the App Bundle.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeLibraries {
	msg: Msg,
}

message_common!(NativeLibraries, NATIVE_LIBRARIES);

impl NativeLibraries {
	pub const DIRECTORY_FIELD_NUMBER: i32 = 1;

	pub fn get_directory_list(&self) -> Vec<TargetedNativeDirectory> {
		self.msg.get_message_list(Self::DIRECTORY_FIELD_NUMBER).into_iter().map(TargetedNativeDirectory::from_msg).collect()
	}

	pub fn get_directory_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::DIRECTORY_FIELD_NUMBER)
	}

	pub fn get_directory(&self, index: i32) -> TargetedNativeDirectory {
		TargetedNativeDirectory::from_msg(self.msg.get_message_at(Self::DIRECTORY_FIELD_NUMBER, index))
	}
}

/// `com.android.bundle.Files.ApexImages` (`android.bundle.ApexImages`): the APEX images in the App
/// Bundle.
#[derive(Clone, Debug, PartialEq)]
pub struct ApexImages {
	msg: Msg,
}

message_common!(ApexImages, APEX_IMAGES);

impl ApexImages {
	pub const IMAGE_FIELD_NUMBER: i32 = 1;

	pub fn get_image_list(&self) -> Vec<TargetedApexImage> {
		self.msg.get_message_list(Self::IMAGE_FIELD_NUMBER).into_iter().map(TargetedApexImage::from_msg).collect()
	}

	pub fn get_image_count(&self) -> i32 {
		self.msg.get_repeated_count(Self::IMAGE_FIELD_NUMBER)
	}

	pub fn get_image(&self, index: i32) -> TargetedApexImage {
		TargetedApexImage::from_msg(self.msg.get_message_at(Self::IMAGE_FIELD_NUMBER, index))
	}
}

/// `com.android.bundle.Files.TargetedAssetsDirectory` (`android.bundle.TargetedAssetsDirectory`).
#[derive(Clone, Debug, PartialEq)]
pub struct TargetedAssetsDirectory {
	msg: Msg,
}

message_common!(TargetedAssetsDirectory, TARGETED_ASSETS_DIRECTORY);

impl TargetedAssetsDirectory {
	pub const PATH_FIELD_NUMBER: i32 = 1;
	pub const TARGETING_FIELD_NUMBER: i32 = 2;

	pub fn get_path(&self) -> JStr {
		self.msg.get_string(Self::PATH_FIELD_NUMBER)
	}

	pub fn get_path_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PATH_FIELD_NUMBER)
	}

	pub fn has_targeting(&self) -> bool {
		self.msg.has_field(Self::TARGETING_FIELD_NUMBER)
	}

	pub fn get_targeting(&self) -> AssetsDirectoryTargeting {
		AssetsDirectoryTargeting::from_msg(self.msg.get_message(Self::TARGETING_FIELD_NUMBER))
	}
}

/// `com.android.bundle.Files.TargetedNativeDirectory` (`android.bundle.TargetedNativeDirectory`).
#[derive(Clone, Debug, PartialEq)]
pub struct TargetedNativeDirectory {
	msg: Msg,
}

message_common!(TargetedNativeDirectory, TARGETED_NATIVE_DIRECTORY);

impl TargetedNativeDirectory {
	pub const PATH_FIELD_NUMBER: i32 = 1;
	pub const TARGETING_FIELD_NUMBER: i32 = 2;

	pub fn get_path(&self) -> JStr {
		self.msg.get_string(Self::PATH_FIELD_NUMBER)
	}

	pub fn get_path_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PATH_FIELD_NUMBER)
	}

	pub fn has_targeting(&self) -> bool {
		self.msg.has_field(Self::TARGETING_FIELD_NUMBER)
	}

	pub fn get_targeting(&self) -> NativeDirectoryTargeting {
		NativeDirectoryTargeting::from_msg(self.msg.get_message(Self::TARGETING_FIELD_NUMBER))
	}
}

/// `com.android.bundle.Files.TargetedApexImage` (`android.bundle.TargetedApexImage`).
#[derive(Clone, Debug, PartialEq)]
pub struct TargetedApexImage {
	msg: Msg,
}

message_common!(TargetedApexImage, TARGETED_APEX_IMAGE);

impl TargetedApexImage {
	pub const PATH_FIELD_NUMBER: i32 = 1;
	pub const BUILD_INFO_PATH_FIELD_NUMBER: i32 = 3;
	pub const TARGETING_FIELD_NUMBER: i32 = 2;

	pub fn get_path(&self) -> JStr {
		self.msg.get_string(Self::PATH_FIELD_NUMBER)
	}

	pub fn get_path_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::PATH_FIELD_NUMBER)
	}

	pub fn get_build_info_path(&self) -> JStr {
		self.msg.get_string(Self::BUILD_INFO_PATH_FIELD_NUMBER)
	}

	pub fn get_build_info_path_bytes(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::BUILD_INFO_PATH_FIELD_NUMBER)
	}

	pub fn has_targeting(&self) -> bool {
		self.msg.has_field(Self::TARGETING_FIELD_NUMBER)
	}

	pub fn get_targeting(&self) -> ApexImageTargeting {
		ApexImageTargeting::from_msg(self.msg.get_message(Self::TARGETING_FIELD_NUMBER))
	}
}

#[cfg(test)]
mod tests {
	//! Fixtures printed by `testdata/FilesGen.java` with the real bundletool 1.18.3 classes on
	//! protobuf-java 3.25.3: the descriptor dump (`files_descriptor.txt`) and, for each case of
	//! `files_cases.txt`, `parseFrom(byte[])` (checked equal to `parseFrom(InputStream)`) with every
	//! getter, `getSerializedSize()` and `toString()` (`files_expected.txt`). Messages of
	//! `targeting.proto` are dumped as `<full name>[<getSerializedSize()>]`; their content is in the
	//! `toString()` part.
	use super::*;

	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::io::ByteArrayInputStream;

	const DESCRIPTOR: &str = include_str!("testdata/files_descriptor.txt");
	const CASES: &str = include_str!("testdata/files_cases.txt");
	const EXPECTED: &str = include_str!("testdata/files_expected.txt");

	/// `FilesGen.hex`: space-separated hex bytes, `XX*N` = byte repeated N times.
	fn hex(h: &str) -> Vec<u8> {
		let mut out = Vec::new();
		for t in h.split_whitespace() {
			let (b, n) = match t.split_once('*') {
				Some((b, n)) => (b, n.parse::<usize>().unwrap()),
				None => (t, 1),
			};
			let b = u8::from_str_radix(b, 16).unwrap();
			out.extend(std::iter::repeat(b).take(n));
		}
		out
	}

	fn q(s: &str) -> String {
		format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\0', "\\0"))
	}

	fn string_field(name: &str, s: JStr, bytes: Vec<u8>) -> String {
		format!("{}={}/{}", name, q(&s.to_string()), bytes.len())
	}

	fn rep(name: &str, count: i32, len: usize, items: Vec<String>) -> String {
		assert_eq!(len as i32, count, "{}", name);
		format!("{}#{}=[{}]", name, count, items.join(","))
	}

	/// A message of another file: `<full name>[<getSerializedSize()>]`.
	fn foreign(name: &str, has: bool, msg: &Msg) -> String {
		if has {
			format!("{}?true={}[{}]", name, msg.def().name, msg.get_serialized_size())
		} else {
			assert_eq!(msg.get_serialized_size(), 0, "{}", name);
			format!("{}?false", name)
		}
	}

	fn dump_assets(m: &Assets) -> String {
		let list = m.get_directory_list();
		let items = (0..m.get_directory_count())
			.map(|i| {
				let e = m.get_directory(i);
				assert_eq!(e, list[i as usize]);
				dump_targeted_assets_directory(&e)
			})
			.collect();
		format!("Assets{{{}}}", rep("directory", m.get_directory_count(), list.len(), items))
	}

	fn dump_native_libraries(m: &NativeLibraries) -> String {
		let list = m.get_directory_list();
		let items = (0..m.get_directory_count())
			.map(|i| {
				let e = m.get_directory(i);
				assert_eq!(e, list[i as usize]);
				dump_targeted_native_directory(&e)
			})
			.collect();
		format!("NativeLibraries{{{}}}", rep("directory", m.get_directory_count(), list.len(), items))
	}

	fn dump_apex_images(m: &ApexImages) -> String {
		let list = m.get_image_list();
		let items = (0..m.get_image_count())
			.map(|i| {
				let e = m.get_image(i);
				assert_eq!(e, list[i as usize]);
				dump_targeted_apex_image(&e)
			})
			.collect();
		format!("ApexImages{{{}}}", rep("image", m.get_image_count(), list.len(), items))
	}

	fn dump_targeted_assets_directory(m: &TargetedAssetsDirectory) -> String {
		format!(
			"TargetedAssetsDirectory{{{},{}}}",
			string_field("path", m.get_path(), m.get_path_bytes()),
			foreign("targeting", m.has_targeting(), m.get_targeting().msg())
		)
	}

	fn dump_targeted_native_directory(m: &TargetedNativeDirectory) -> String {
		format!(
			"TargetedNativeDirectory{{{},{}}}",
			string_field("path", m.get_path(), m.get_path_bytes()),
			foreign("targeting", m.has_targeting(), m.get_targeting().msg())
		)
	}

	fn dump_targeted_apex_image(m: &TargetedApexImage) -> String {
		format!(
			"TargetedApexImage{{{},{},{}}}",
			string_field("path", m.get_path(), m.get_path_bytes()),
			string_field("build_info_path", m.get_build_info_path(), m.get_build_info_path_bytes()),
			foreign("targeting", m.has_targeting(), m.get_targeting().msg())
		)
	}

	fn run<T>(
		data: &[u8],
		from_bytes: fn(&[u8]) -> JResult<T>,
		from_stream: fn(&mut dyn InputStream) -> JResult<T>,
		size: fn(&T) -> i32,
		to_string: fn(&T) -> JStr,
		dump: fn(&T) -> String,
	) -> String {
		let mut input = ByteArrayInputStream::new(data.iter().map(|&b| b as i8).collect());
		let print = |r: JResult<T>| match r {
			Ok(m) => format!("OK {} {} {}", size(&m), dump(&m), to_string(&m)),
			Err(e) => format!("ERR {}", e),
		};
		let streamed = print(from_stream(&mut input));
		let parsed = print(from_bytes(data));
		assert_eq!(streamed, parsed, "parseFrom(InputStream)");
		parsed
	}

	macro_rules! run_as {
		($t:ident, $data:expr, $dump:ident) => {
			run::<$t>($data, $t::parse_from_bytes, $t::parse_from_input_stream, $t::get_serialized_size, $t::to_jstring, $dump)
		};
	}

	fn run_case(ty: &str, data: &[u8]) -> String {
		match ty {
			"Assets" => run_as!(Assets, data, dump_assets),
			"NativeLibraries" => run_as!(NativeLibraries, data, dump_native_libraries),
			"ApexImages" => run_as!(ApexImages, data, dump_apex_images),
			"TargetedAssetsDirectory" => run_as!(TargetedAssetsDirectory, data, dump_targeted_assets_directory),
			"TargetedNativeDirectory" => run_as!(TargetedNativeDirectory, data, dump_targeted_native_directory),
			"TargetedApexImage" => run_as!(TargetedApexImage, data, dump_targeted_apex_image),
			_ => panic!("unknown type {}", ty),
		}
	}

	#[test]
	fn cases_match_bundletool() {
		let cases: Vec<&str> = CASES.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
		let expected: Vec<&str> = EXPECTED.lines().collect();
		assert_eq!(cases.len(), expected.len());
		for (case, exp) in cases.iter().zip(expected) {
			let (ty, h) = case.split_once('|').unwrap();
			let got = run_case(ty.trim(), &hex(h)).replace('\\', "\\\\").replace('\n', "\\n");
			assert_eq!(got, exp, "[{}]", case);
		}
	}

	/// The tables describe exactly the compiled descriptors of the 1.18.3 classes.
	#[test]
	fn descriptor_matches_bundletool() {
		let mut msgs = String::new();
		for m in ALL_MESSAGES {
			assert_eq!(m.syntax, Syntax::Proto3);
			assert!(m.oneofs.is_empty());
			msgs.push_str(&format!("message {} oneofs=[]\n", m.name));
			for f in m.fields {
				let ty = match f.ty {
					FieldType::String => "STRING".to_string(),
					FieldType::Message(d) => format!("MESSAGE:{}", d.name),
					_ => panic!("unexpected field type in files.proto"),
				};
				assert!(f.oneof.is_none());
				msgs.push_str(&format!(
					"  {}={} {}{}\n",
					f.name,
					f.number,
					ty,
					if f.repeated { " repeated" } else { "" }
				));
			}
		}
		assert_eq!(msgs, DESCRIPTOR);
	}

	/// Texts printed by the real 1.18.3 classes on protobuf-java 3.25.3.
	#[test]
	fn wrappers() {
		let d = Assets::get_default_instance();
		assert_eq!(d, Assets::parse_from_bytes(&[]).unwrap());
		assert!(std::ptr::eq(Assets::get_descriptor(), &ASSETS));
		assert_eq!(d.to_jstring().to_string(), "");
		assert_eq!(d.get_directory_count(), 0);

		// Repeated message `getX(index)` out of range: the backing list's message.
		let e = java_try(|| Ok(d.get_directory(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
		let m = NativeLibraries::parse_from_bytes(&hex("0a 00")).unwrap();
		let e = java_try(|| Ok(m.get_directory(1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index 1 out of bounds for length 1");
		let e = java_try(|| Ok(m.get_directory(-1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index -1 out of bounds for length 1");

		// An unset targeting is the default instance of the targeting.proto message.
		let dir = m.get_directory(0);
		assert!(!dir.has_targeting());
		assert!(std::ptr::eq(dir.get_targeting().msg().def(), &NATIVE_DIRECTORY_TARGETING));
		assert_eq!(dir.get_targeting().msg(), NativeDirectoryTargeting::get_default_instance().msg());

		let img = TargetedApexImage::from(Msg::default_instance(&TARGETED_APEX_IMAGE));
		assert_eq!(img, TargetedApexImage::get_default_instance());
		assert_eq!(img.get_build_info_path().to_string(), "");
	}
}
