// Ported from bundletool 1.18.3 app_dependencies.proto (com/android/bundle/AppDependenciesOuterClass.java)
//
// `com.android.bundle.AppDependenciesOuterClass` (`android.bundle`, proto2; PORTING.md resolved
// question 19n): the eleven messages of `app_dependencies.proto` (verbatim copy in
// `proto/app_dependencies.proto`) transcribed into static `MsgDef` tables of the schema-driven
// `protobuf` subset, plus one typed wrapper per message with the generated getters and the two
// `<Oneof>Case` enums. Fields are in declaration order (`Library.unity_library = 4` follows
// `maven_library = 1`, as in the compiled descriptor, `testdata/app_dependencies_descriptor.txt`
// printed from the 1.18.3 classes); TextFormat sorts by number. Rust names concatenate the Java
// nested class names (`Library.Digests` → `LibraryDigests`, `Library.LibraryOneofCase` →
// `LibraryLibraryOneofCase`).
//
// proto2: every singular field has explicit presence (`hasX()`, printed by TextFormat when set even
// to the default value), `string` fields are read with `readBytes` (no UTF-8 check; the getter
// replaces malformed input with U+FFFD) and repeated `int32` are unpacked on the wire (both forms
// parse). `repo_index` is a `google.protobuf.Int32Value` (`crate::ext::protobuf::wrappers`).
//
// jadx-aab-input calls `AppDependencies.parseFrom(InputStream)` + `toString()`
// (`ProtoAppDependenciesResContainerFactory`); every message of the file is still parsed in full.

use std::fmt;

use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::io::InputStream;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JResult, JStr};
use jadx_java::jthrow;

use crate::ext::protobuf::message::{FieldDef, FieldType, Msg, MsgDef, Syntax};
use crate::ext::protobuf::text_format;
use crate::ext::protobuf::wrappers::{Int32Value, INT32_VALUE};

/// Canonical-name prefix of the nested classes (`Enum.valueOf` messages).
const CANONICAL_PREFIX: &str = "com.android.bundle.AppDependenciesOuterClass.";

/// A generated `<Oneof>Case` enum: the members in declaration order, then `<ONEOF>_NOT_SET` (0).
macro_rules! oneof_case {
	(
		$(#[$meta:meta])*
		$name:ident, $java:literal,
		[$(($variant:ident, $cname:literal, $num:literal)),* $(,)?],
		($not_set:ident, $not_set_name:literal)
	) => {
		$(#[$meta])*
		#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
		pub enum $name {
			$($variant,)*
			$not_set,
		}

		impl $name {
			/// `values()`: the members in declaration order, then the `*_NOT_SET` constant.
			pub fn values() -> &'static [$name] {
				<$name as JavaEnum>::VALUES
			}

			/// `name()`.
			pub fn name(self) -> &'static str {
				match self {
					$($name::$variant => $cname,)*
					$name::$not_set => $not_set_name,
				}
			}

			/// `ordinal()`.
			pub fn ordinal(self) -> i32 {
				<$name as JavaEnum>::ordinal(self) as i32
			}

			/// `getNumber()`: the member's field number, `0` for `*_NOT_SET`.
			pub fn get_number(self) -> i32 {
				match self {
					$($name::$variant => $num,)*
					$name::$not_set => 0,
				}
			}

			/// `forNumber(int)` (also the deprecated `valueOf(int)`): `None` = `null`.
			pub fn for_number(value: i32) -> Option<$name> {
				match value {
					$($num => Some($name::$variant),)*
					0 => Some($name::$not_set),
					_ => None,
				}
			}

			/// `valueOf(String)` (`Enum.valueOf`): unwinds `IllegalArgumentException("No enum
			/// constant <canonical name>.<name>")` for an unknown name.
			pub fn value_of(name: &str) -> $name {
				match <$name as JavaEnum>::VALUES.iter().find(|e| e.name() == name) {
					Some(e) => *e,
					None => jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant {}{}.{}", CANONICAL_PREFIX, $java, name),
				}
			}
		}

		impl JavaEnum for $name {
			const VALUES: &'static [$name] = &[$($name::$variant,)* $name::$not_set];
			fn ordinal(self) -> usize {
				<$name as JavaEnum>::VALUES.iter().position(|e| *e == self).unwrap()
			}
		}

		/// `Enum.toString()` = `name()`.
		impl fmt::Display for $name {
			fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
				f.write_str(self.name())
			}
		}
	};
}

/// The typed wrapper of a message: struct over `Msg` plus the `parseFrom` / `toString` /
/// `getSerializedSize` / `getDefaultInstance` / `getDescriptor` members every generated class has.
macro_rules! proto_message {
	(
		$(#[$meta:meta])*
		$name:ident, $def:ident
	) => {
		$(#[$meta])*
		#[derive(Clone, Debug, PartialEq)]
		pub struct $name {
			msg: Msg,
		}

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

/// `hasX()` / `getX()` / `getXBytes()` of an optional proto2 `string`.
macro_rules! string_getters {
	($has:ident, $get:ident, $get_bytes:ident, $n:ident) => {
		pub fn $has(&self) -> bool {
			self.msg.has_field(Self::$n)
		}

		pub fn $get(&self) -> JStr {
			self.msg.get_string(Self::$n)
		}

		pub fn $get_bytes(&self) -> Vec<u8> {
			self.msg.get_bytes(Self::$n)
		}
	};
}

/// `hasX()` / `getX()` of a singular message field (the default instance when unset).
macro_rules! message_getters {
	($has:ident, $get:ident, $ty:ident, $n:ident) => {
		pub fn $has(&self) -> bool {
			self.msg.has_field(Self::$n)
		}

		pub fn $get(&self) -> $ty {
			$ty::from_msg(self.msg.get_message(Self::$n))
		}
	};
}

/// `getXList()` / `getXCount()` / `getX(int)` of a repeated message field.
macro_rules! repeated_message_getters {
	($get_list:ident, $get_count:ident, $get:ident, $ty:ident, $n:ident) => {
		pub fn $get_list(&self) -> Vec<$ty> {
			self.msg.get_message_list(Self::$n).into_iter().map($ty::from_msg).collect()
		}

		pub fn $get_count(&self) -> i32 {
			self.msg.get_repeated_count(Self::$n)
		}

		pub fn $get(&self, index: i32) -> $ty {
			$ty::from_msg(self.msg.get_message_at(Self::$n, index))
		}
	};
}

/// `getXList()` / `getXCount()` / `getX(int)` of a repeated `int32`.
macro_rules! repeated_int_getters {
	($get_list:ident, $get_count:ident, $get:ident, $n:ident) => {
		pub fn $get_list(&self) -> Vec<i32> {
			self.msg.get_int_list(Self::$n)
		}

		pub fn $get_count(&self) -> i32 {
			self.msg.get_repeated_count(Self::$n)
		}

		pub fn $get(&self, index: i32) -> i32 {
			self.msg.get_int_at(Self::$n, index)
		}
	};
}

const fn field(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: None }
}

const fn repeated(name: &'static str, number: i32, ty: FieldType) -> FieldDef {
	FieldDef { name, number, ty, repeated: true, oneof: None }
}

const fn oneof_member(name: &'static str, number: i32, ty: FieldType, oneof: usize) -> FieldDef {
	FieldDef { name, number, ty, repeated: false, oneof: Some(oneof) }
}

const fn msg(name: &'static str, fields: &'static [FieldDef], oneofs: &'static [&'static str]) -> MsgDef {
	MsgDef { name, syntax: Syntax::Proto2, fields, oneofs }
}

// ---------------------------------------------------------------------------------------------
// Descriptors (fields in declaration order)

/// `android.bundle.AppDependencies`.
pub static APP_DEPENDENCIES: MsgDef = msg(
	"android.bundle.AppDependencies",
	&[
		repeated("library", 1, FieldType::Message(&LIBRARY)),
		repeated("library_dependencies", 2, FieldType::Message(&LIBRARY_DEPENDENCIES)),
		repeated("module_dependencies", 3, FieldType::Message(&MODULE_DEPENDENCIES)),
		repeated("repositories", 4, FieldType::Message(&REPOSITORY)),
	],
	&[],
);

/// `android.bundle.LibraryDependencies`.
pub static LIBRARY_DEPENDENCIES: MsgDef = msg(
	"android.bundle.LibraryDependencies",
	&[field("library_index", 1, FieldType::Int32), repeated("library_dep_index", 2, FieldType::Int32)],
	&[],
);

/// `android.bundle.ModuleDependencies`.
pub static MODULE_DEPENDENCIES: MsgDef = msg(
	"android.bundle.ModuleDependencies",
	&[field("module_name", 1, FieldType::String), repeated("dependency_index", 2, FieldType::Int32)],
	&[],
);

/// `android.bundle.Library` (`oneof library_oneof`).
pub static LIBRARY: MsgDef = msg(
	"android.bundle.Library",
	&[
		oneof_member("maven_library", 1, FieldType::Message(&MAVEN_LIBRARY), 0),
		oneof_member("unity_library", 4, FieldType::Message(&UNITY_LIBRARY), 0),
		field("digests", 2, FieldType::Message(&LIBRARY_DIGESTS)),
		field("repo_index", 3, FieldType::Message(&INT32_VALUE)),
	],
	&["library_oneof"],
);

/// `android.bundle.Library.Digests`.
pub static LIBRARY_DIGESTS: MsgDef = msg("android.bundle.Library.Digests", &[field("sha256", 1, FieldType::Bytes)], &[]);

/// `android.bundle.MavenLibrary`.
pub static MAVEN_LIBRARY: MsgDef = msg(
	"android.bundle.MavenLibrary",
	&[
		field("group_id", 1, FieldType::String),
		field("artifact_id", 2, FieldType::String),
		field("packaging", 3, FieldType::String),
		field("classifier", 4, FieldType::String),
		field("version", 5, FieldType::String),
	],
	&[],
);

/// `android.bundle.UnityLibrary`.
pub static UNITY_LIBRARY: MsgDef = msg(
	"android.bundle.UnityLibrary",
	&[field("package_name", 1, FieldType::String), field("version", 2, FieldType::String)],
	&[],
);

/// `android.bundle.Repository` (`oneof repo_oneof`).
pub static REPOSITORY: MsgDef = msg(
	"android.bundle.Repository",
	&[
		oneof_member("maven_repo", 1, FieldType::Message(&MAVEN_REPO), 0),
		oneof_member("ivy_repo", 2, FieldType::Message(&IVY_REPO), 0),
		oneof_member("unity_repo", 3, FieldType::Message(&UNITY_REPO), 0),
	],
	&["repo_oneof"],
);

/// `android.bundle.MavenRepo`.
pub static MAVEN_REPO: MsgDef = msg("android.bundle.MavenRepo", &[field("url", 1, FieldType::String)], &[]);

/// `android.bundle.IvyRepo`.
pub static IVY_REPO: MsgDef = msg("android.bundle.IvyRepo", &[field("url", 1, FieldType::String)], &[]);

/// `android.bundle.UnityRepo`.
pub static UNITY_REPO: MsgDef = msg("android.bundle.UnityRepo", &[field("url", 1, FieldType::String)], &[]);

/// Every message of `app_dependencies.proto`, top-level types in declaration order with nested
/// types after their parent (`getMessageTypes()` + `getNestedTypes()`).
pub static ALL_MESSAGES: &[&MsgDef] = &[
	&APP_DEPENDENCIES,
	&LIBRARY_DEPENDENCIES,
	&MODULE_DEPENDENCIES,
	&LIBRARY,
	&LIBRARY_DIGESTS,
	&MAVEN_LIBRARY,
	&UNITY_LIBRARY,
	&REPOSITORY,
	&MAVEN_REPO,
	&IVY_REPO,
	&UNITY_REPO,
];

// ---------------------------------------------------------------------------------------------
// Oneof cases

oneof_case!(
	/// `AppDependenciesOuterClass.Library.LibraryOneofCase`.
	LibraryLibraryOneofCase, "Library.LibraryOneofCase", [
		(MavenLibrary, "MAVEN_LIBRARY", 1),
		(UnityLibrary, "UNITY_LIBRARY", 4),
], (LibraryoneofNotSet, "LIBRARYONEOF_NOT_SET"));

oneof_case!(
	/// `AppDependenciesOuterClass.Repository.RepoOneofCase`.
	RepositoryRepoOneofCase, "Repository.RepoOneofCase", [
		(MavenRepo, "MAVEN_REPO", 1),
		(IvyRepo, "IVY_REPO", 2),
		(UnityRepo, "UNITY_REPO", 3),
], (RepooneofNotSet, "REPOONEOF_NOT_SET"));

// ---------------------------------------------------------------------------------------------
// Messages

proto_message!(
	/// `AppDependenciesOuterClass.AppDependencies` (`android.bundle.AppDependencies`): the
	/// dependencies of an application.
	AppDependencies, APP_DEPENDENCIES
);

impl AppDependencies {
	pub const LIBRARY_FIELD_NUMBER: i32 = 1;
	pub const LIBRARY_DEPENDENCIES_FIELD_NUMBER: i32 = 2;
	pub const MODULE_DEPENDENCIES_FIELD_NUMBER: i32 = 3;
	pub const REPOSITORIES_FIELD_NUMBER: i32 = 4;

	repeated_message_getters!(get_library_list, get_library_count, get_library, Library, LIBRARY_FIELD_NUMBER);
	repeated_message_getters!(
		get_library_dependencies_list,
		get_library_dependencies_count,
		get_library_dependencies,
		LibraryDependencies,
		LIBRARY_DEPENDENCIES_FIELD_NUMBER
	);
	repeated_message_getters!(
		get_module_dependencies_list,
		get_module_dependencies_count,
		get_module_dependencies,
		ModuleDependencies,
		MODULE_DEPENDENCIES_FIELD_NUMBER
	);
	repeated_message_getters!(
		get_repositories_list,
		get_repositories_count,
		get_repositories,
		Repository,
		REPOSITORIES_FIELD_NUMBER
	);
}

proto_message!(
	/// `AppDependenciesOuterClass.LibraryDependencies` (`android.bundle.LibraryDependencies`).
	LibraryDependencies, LIBRARY_DEPENDENCIES
);

impl LibraryDependencies {
	pub const LIBRARY_INDEX_FIELD_NUMBER: i32 = 1;
	pub const LIBRARY_DEP_INDEX_FIELD_NUMBER: i32 = 2;

	pub fn has_library_index(&self) -> bool {
		self.msg.has_field(Self::LIBRARY_INDEX_FIELD_NUMBER)
	}

	pub fn get_library_index(&self) -> i32 {
		self.msg.get_int(Self::LIBRARY_INDEX_FIELD_NUMBER)
	}

	repeated_int_getters!(
		get_library_dep_index_list,
		get_library_dep_index_count,
		get_library_dep_index,
		LIBRARY_DEP_INDEX_FIELD_NUMBER
	);
}

proto_message!(
	/// `AppDependenciesOuterClass.ModuleDependencies` (`android.bundle.ModuleDependencies`).
	ModuleDependencies, MODULE_DEPENDENCIES
);

impl ModuleDependencies {
	pub const MODULE_NAME_FIELD_NUMBER: i32 = 1;
	pub const DEPENDENCY_INDEX_FIELD_NUMBER: i32 = 2;

	string_getters!(has_module_name, get_module_name, get_module_name_bytes, MODULE_NAME_FIELD_NUMBER);
	repeated_int_getters!(
		get_dependency_index_list,
		get_dependency_index_count,
		get_dependency_index,
		DEPENDENCY_INDEX_FIELD_NUMBER
	);
}

proto_message!(
	/// `AppDependenciesOuterClass.Library` (`android.bundle.Library`).
	Library, LIBRARY
);

impl Library {
	pub const MAVEN_LIBRARY_FIELD_NUMBER: i32 = 1;
	pub const UNITY_LIBRARY_FIELD_NUMBER: i32 = 4;
	pub const DIGESTS_FIELD_NUMBER: i32 = 2;
	pub const REPO_INDEX_FIELD_NUMBER: i32 = 3;

	/// `getLibraryOneofCase()`.
	pub fn get_library_oneof_case(&self) -> LibraryLibraryOneofCase {
		LibraryLibraryOneofCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}

	message_getters!(has_maven_library, get_maven_library, MavenLibrary, MAVEN_LIBRARY_FIELD_NUMBER);
	message_getters!(has_unity_library, get_unity_library, UnityLibrary, UNITY_LIBRARY_FIELD_NUMBER);
	message_getters!(has_digests, get_digests, LibraryDigests, DIGESTS_FIELD_NUMBER);
	message_getters!(has_repo_index, get_repo_index, Int32Value, REPO_INDEX_FIELD_NUMBER);
}

proto_message!(
	/// `AppDependenciesOuterClass.Library.Digests` (`android.bundle.Library.Digests`).
	LibraryDigests, LIBRARY_DIGESTS
);

impl LibraryDigests {
	pub const SHA256_FIELD_NUMBER: i32 = 1;

	pub fn has_sha256(&self) -> bool {
		self.msg.has_field(Self::SHA256_FIELD_NUMBER)
	}

	pub fn get_sha256(&self) -> Vec<u8> {
		self.msg.get_bytes(Self::SHA256_FIELD_NUMBER)
	}
}

proto_message!(
	/// `AppDependenciesOuterClass.MavenLibrary` (`android.bundle.MavenLibrary`).
	MavenLibrary, MAVEN_LIBRARY
);

impl MavenLibrary {
	pub const GROUP_ID_FIELD_NUMBER: i32 = 1;
	pub const ARTIFACT_ID_FIELD_NUMBER: i32 = 2;
	pub const PACKAGING_FIELD_NUMBER: i32 = 3;
	pub const CLASSIFIER_FIELD_NUMBER: i32 = 4;
	pub const VERSION_FIELD_NUMBER: i32 = 5;

	string_getters!(has_group_id, get_group_id, get_group_id_bytes, GROUP_ID_FIELD_NUMBER);
	string_getters!(has_artifact_id, get_artifact_id, get_artifact_id_bytes, ARTIFACT_ID_FIELD_NUMBER);
	string_getters!(has_packaging, get_packaging, get_packaging_bytes, PACKAGING_FIELD_NUMBER);
	string_getters!(has_classifier, get_classifier, get_classifier_bytes, CLASSIFIER_FIELD_NUMBER);
	string_getters!(has_version, get_version, get_version_bytes, VERSION_FIELD_NUMBER);
}

proto_message!(
	/// `AppDependenciesOuterClass.UnityLibrary` (`android.bundle.UnityLibrary`).
	UnityLibrary, UNITY_LIBRARY
);

impl UnityLibrary {
	pub const PACKAGE_NAME_FIELD_NUMBER: i32 = 1;
	pub const VERSION_FIELD_NUMBER: i32 = 2;

	string_getters!(has_package_name, get_package_name, get_package_name_bytes, PACKAGE_NAME_FIELD_NUMBER);
	string_getters!(has_version, get_version, get_version_bytes, VERSION_FIELD_NUMBER);
}

proto_message!(
	/// `AppDependenciesOuterClass.Repository` (`android.bundle.Repository`): a repository for
	/// resolving artifacts and metadata.
	Repository, REPOSITORY
);

impl Repository {
	pub const MAVEN_REPO_FIELD_NUMBER: i32 = 1;
	pub const IVY_REPO_FIELD_NUMBER: i32 = 2;
	pub const UNITY_REPO_FIELD_NUMBER: i32 = 3;

	/// `getRepoOneofCase()`.
	pub fn get_repo_oneof_case(&self) -> RepositoryRepoOneofCase {
		RepositoryRepoOneofCase::for_number(self.msg.get_oneof_case(0)).unwrap()
	}

	message_getters!(has_maven_repo, get_maven_repo, MavenRepo, MAVEN_REPO_FIELD_NUMBER);
	message_getters!(has_ivy_repo, get_ivy_repo, IvyRepo, IVY_REPO_FIELD_NUMBER);
	message_getters!(has_unity_repo, get_unity_repo, UnityRepo, UNITY_REPO_FIELD_NUMBER);
}

proto_message!(
	/// `AppDependenciesOuterClass.MavenRepo` (`android.bundle.MavenRepo`).
	MavenRepo, MAVEN_REPO
);

impl MavenRepo {
	pub const URL_FIELD_NUMBER: i32 = 1;

	string_getters!(has_url, get_url, get_url_bytes, URL_FIELD_NUMBER);
}

proto_message!(
	/// `AppDependenciesOuterClass.IvyRepo` (`android.bundle.IvyRepo`).
	IvyRepo, IVY_REPO
);

impl IvyRepo {
	pub const URL_FIELD_NUMBER: i32 = 1;

	string_getters!(has_url, get_url, get_url_bytes, URL_FIELD_NUMBER);
}

proto_message!(
	/// `AppDependenciesOuterClass.UnityRepo` (`android.bundle.UnityRepo`).
	UnityRepo, UNITY_REPO
);

impl UnityRepo {
	pub const URL_FIELD_NUMBER: i32 = 1;

	string_getters!(has_url, get_url, get_url_bytes, URL_FIELD_NUMBER);
}

#[cfg(test)]
mod tests {
	//! Fixtures printed by `testdata/AppDependenciesGen.java` with the real bundletool 1.18.3
	//! classes on protobuf-java 3.25.3: the descriptor dump (`app_dependencies_descriptor.txt`)
	//! and, for each case of `app_dependencies_cases.txt`, `parseFrom(byte[])` (checked equal to
	//! `parseFrom(InputStream)`) with every getter, `getSerializedSize()` and `toString()`
	//! (`app_dependencies_expected.txt`). `google.protobuf.Int32Value` is dumped as
	//! `<full name>[<getSerializedSize()>]`; its content is in the `toString()` part.
	use super::*;

	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::io::ByteArrayInputStream;

	const DESCRIPTOR: &str = include_str!("testdata/app_dependencies_descriptor.txt");
	const CASES: &str = include_str!("testdata/app_dependencies_cases.txt");
	const EXPECTED: &str = include_str!("testdata/app_dependencies_expected.txt");

	/// `AppDependenciesGen.hex`: space-separated hex bytes, `XX*N` = byte repeated N times.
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

	/// Optional proto2 string: `name?<has>="<value>"/<bytes length>`.
	fn string_field(name: &str, has: bool, s: JStr, bytes: Vec<u8>) -> String {
		format!("{}?{}={}/{}", name, has, q(&s.to_string()), bytes.len())
	}

	fn bytes_field(name: &str, has: bool, b: Vec<u8>) -> String {
		let h: String = b.iter().map(|b| format!("{:02x}", b)).collect();
		format!("{}?{}=0x{}", name, has, h)
	}

	fn int_field(name: &str, has: bool, v: i32) -> String {
		format!("{}?{}={}", name, has, v)
	}

	/// A singular message: `name?<has>[=<dump>]` (unset reads as an empty default instance).
	fn message_field(name: &str, has: bool, msg: &Msg, dump: impl FnOnce() -> String) -> String {
		if has {
			format!("{}?true={}", name, dump())
		} else {
			assert_eq!(msg.get_serialized_size(), 0, "{}", name);
			format!("{}?false", name)
		}
	}

	fn rep(name: &str, count: i32, len: usize, items: Vec<String>) -> String {
		assert_eq!(len as i32, count, "{}", name);
		format!("{}#{}=[{}]", name, count, items.join(","))
	}

	fn rep_msgs<T: PartialEq + std::fmt::Debug>(
		name: &str,
		list: Vec<T>,
		count: i32,
		get: impl Fn(i32) -> T,
		dump: fn(&T) -> String,
	) -> String {
		let items = (0..count)
			.map(|i| {
				let e = get(i);
				assert_eq!(e, list[i as usize]);
				dump(&e)
			})
			.collect();
		rep(name, count, list.len(), items)
	}

	fn rep_ints(name: &str, list: Vec<i32>, count: i32, get: impl Fn(i32) -> i32) -> String {
		let items = (0..count)
			.map(|i| {
				let e = get(i);
				assert_eq!(e, list[i as usize]);
				e.to_string()
			})
			.collect();
		rep(name, count, list.len(), items)
	}

	fn dump_app_dependencies(m: &AppDependencies) -> String {
		format!(
			"AppDependencies{{{},{},{},{}}}",
			rep_msgs("library", m.get_library_list(), m.get_library_count(), |i| m.get_library(i), dump_library),
			rep_msgs(
				"library_dependencies",
				m.get_library_dependencies_list(),
				m.get_library_dependencies_count(),
				|i| m.get_library_dependencies(i),
				dump_library_dependencies
			),
			rep_msgs(
				"module_dependencies",
				m.get_module_dependencies_list(),
				m.get_module_dependencies_count(),
				|i| m.get_module_dependencies(i),
				dump_module_dependencies
			),
			rep_msgs(
				"repositories",
				m.get_repositories_list(),
				m.get_repositories_count(),
				|i| m.get_repositories(i),
				dump_repository
			),
		)
	}

	fn dump_library_dependencies(m: &LibraryDependencies) -> String {
		format!(
			"LibraryDependencies{{{},{}}}",
			int_field("library_index", m.has_library_index(), m.get_library_index()),
			rep_ints(
				"library_dep_index",
				m.get_library_dep_index_list(),
				m.get_library_dep_index_count(),
				|i| m.get_library_dep_index(i)
			)
		)
	}

	fn dump_module_dependencies(m: &ModuleDependencies) -> String {
		format!(
			"ModuleDependencies{{{},{}}}",
			string_field("module_name", m.has_module_name(), m.get_module_name(), m.get_module_name_bytes()),
			rep_ints(
				"dependency_index",
				m.get_dependency_index_list(),
				m.get_dependency_index_count(),
				|i| m.get_dependency_index(i)
			)
		)
	}

	fn dump_library(m: &Library) -> String {
		let maven = m.get_maven_library();
		let unity = m.get_unity_library();
		let digests = m.get_digests();
		let repo = m.get_repo_index();
		let case = m.get_library_oneof_case();
		format!(
			"Library{{{},{},{},{},case:library_oneof={}/{}}}",
			message_field("maven_library", m.has_maven_library(), maven.msg(), || dump_maven_library(&maven)),
			message_field("unity_library", m.has_unity_library(), unity.msg(), || dump_unity_library(&unity)),
			message_field("digests", m.has_digests(), digests.msg(), || dump_library_digests(&digests)),
			message_field("repo_index", m.has_repo_index(), repo.msg(), || {
				format!("{}[{}]", repo.msg().def().name, repo.get_serialized_size())
			}),
			case.name(),
			case.get_number()
		)
	}

	fn dump_library_digests(m: &LibraryDigests) -> String {
		format!("Digests{{{}}}", bytes_field("sha256", m.has_sha256(), m.get_sha256()))
	}

	fn dump_maven_library(m: &MavenLibrary) -> String {
		format!(
			"MavenLibrary{{{},{},{},{},{}}}",
			string_field("group_id", m.has_group_id(), m.get_group_id(), m.get_group_id_bytes()),
			string_field("artifact_id", m.has_artifact_id(), m.get_artifact_id(), m.get_artifact_id_bytes()),
			string_field("packaging", m.has_packaging(), m.get_packaging(), m.get_packaging_bytes()),
			string_field("classifier", m.has_classifier(), m.get_classifier(), m.get_classifier_bytes()),
			string_field("version", m.has_version(), m.get_version(), m.get_version_bytes()),
		)
	}

	fn dump_unity_library(m: &UnityLibrary) -> String {
		format!(
			"UnityLibrary{{{},{}}}",
			string_field("package_name", m.has_package_name(), m.get_package_name(), m.get_package_name_bytes()),
			string_field("version", m.has_version(), m.get_version(), m.get_version_bytes()),
		)
	}

	fn dump_repository(m: &Repository) -> String {
		let maven = m.get_maven_repo();
		let ivy = m.get_ivy_repo();
		let unity = m.get_unity_repo();
		let case = m.get_repo_oneof_case();
		format!(
			"Repository{{{},{},{},case:repo_oneof={}/{}}}",
			message_field("maven_repo", m.has_maven_repo(), maven.msg(), || dump_maven_repo(&maven)),
			message_field("ivy_repo", m.has_ivy_repo(), ivy.msg(), || dump_ivy_repo(&ivy)),
			message_field("unity_repo", m.has_unity_repo(), unity.msg(), || dump_unity_repo(&unity)),
			case.name(),
			case.get_number()
		)
	}

	fn dump_maven_repo(m: &MavenRepo) -> String {
		format!("MavenRepo{{{}}}", string_field("url", m.has_url(), m.get_url(), m.get_url_bytes()))
	}

	fn dump_ivy_repo(m: &IvyRepo) -> String {
		format!("IvyRepo{{{}}}", string_field("url", m.has_url(), m.get_url(), m.get_url_bytes()))
	}

	fn dump_unity_repo(m: &UnityRepo) -> String {
		format!("UnityRepo{{{}}}", string_field("url", m.has_url(), m.get_url(), m.get_url_bytes()))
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
			"AppDependencies" => run_as!(AppDependencies, data, dump_app_dependencies),
			"LibraryDependencies" => run_as!(LibraryDependencies, data, dump_library_dependencies),
			"ModuleDependencies" => run_as!(ModuleDependencies, data, dump_module_dependencies),
			"Library" => run_as!(Library, data, dump_library),
			"Library.Digests" => run_as!(LibraryDigests, data, dump_library_digests),
			"MavenLibrary" => run_as!(MavenLibrary, data, dump_maven_library),
			"UnityLibrary" => run_as!(UnityLibrary, data, dump_unity_library),
			"Repository" => run_as!(Repository, data, dump_repository),
			"MavenRepo" => run_as!(MavenRepo, data, dump_maven_repo),
			"IvyRepo" => run_as!(IvyRepo, data, dump_ivy_repo),
			"UnityRepo" => run_as!(UnityRepo, data, dump_unity_repo),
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
			assert_eq!(m.syntax, Syntax::Proto2);
			msgs.push_str(&format!("message {} oneofs=[{}]\n", m.name, m.oneofs.join(", ")));
			for f in m.fields {
				let ty = match f.ty {
					FieldType::Int32 => "INT32".to_string(),
					FieldType::String => "STRING".to_string(),
					FieldType::Bytes => "BYTES".to_string(),
					FieldType::Message(d) => format!("MESSAGE:{}", d.name),
					_ => panic!("unexpected field type in app_dependencies.proto"),
				};
				msgs.push_str(&format!(
					"  {}={} {}{}{}\n",
					f.name,
					f.number,
					ty,
					if f.repeated { " repeated" } else { "" },
					f.oneof.map(|o| format!(" oneof={}", o)).unwrap_or_default()
				));
			}
		}
		assert_eq!(msgs, DESCRIPTOR);
	}

	/// Texts printed by the real 1.18.3 classes on protobuf-java 3.25.3.
	#[test]
	fn wrappers() {
		let d = AppDependencies::get_default_instance();
		assert_eq!(d, AppDependencies::parse_from_bytes(&[]).unwrap());
		assert!(std::ptr::eq(AppDependencies::get_descriptor(), &APP_DEPENDENCIES));
		assert_eq!(d.to_jstring().to_string(), "");
		assert_eq!(d.get_library_count(), 0);

		// Repeated message `getX(index)` out of range: the backing list's message.
		let e = java_try(|| Ok(d.get_library(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index: 0");
		let m = AppDependencies::parse_from_bytes(&hex("22 00")).unwrap();
		let e = java_try(|| Ok(m.get_repositories(1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index 1 out of bounds for length 1");

		// Repeated int32 `getX(index)` out of range: `IntArrayList`.
		let ld = LibraryDependencies::parse_from_bytes(&hex("10 05")).unwrap();
		let e = java_try(|| Ok(ld.get_library_dep_index(1))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index:1, Size:1");
		let e = java_try(|| Ok(LibraryDependencies::get_default_instance().get_library_dep_index(0))).unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IndexOutOfBoundsException: Index:0, Size:0");

		// Unset oneof / message fields read as default instances.
		assert_eq!(m.get_repositories(0).get_repo_oneof_case(), RepositoryRepoOneofCase::RepooneofNotSet);
		let lib = Library::get_default_instance();
		assert!(!lib.has_repo_index());
		assert_eq!(lib.get_repo_index(), Int32Value::get_default_instance());
		assert!(std::ptr::eq(lib.get_digests().msg().def(), &LIBRARY_DIGESTS));
		assert_eq!(LibraryDigests::from(Msg::default_instance(&LIBRARY_DIGESTS)), lib.get_digests());

		// `<Oneof>Case` enums.
		assert_eq!(
			LibraryLibraryOneofCase::values(),
			&[
				LibraryLibraryOneofCase::MavenLibrary,
				LibraryLibraryOneofCase::UnityLibrary,
				LibraryLibraryOneofCase::LibraryoneofNotSet
			]
		);
		assert_eq!(LibraryLibraryOneofCase::for_number(4), Some(LibraryLibraryOneofCase::UnityLibrary));
		assert_eq!(LibraryLibraryOneofCase::for_number(2), None);
		assert_eq!(LibraryLibraryOneofCase::UnityLibrary.ordinal(), 1);
		assert_eq!(LibraryLibraryOneofCase::LibraryoneofNotSet.to_string(), "LIBRARYONEOF_NOT_SET");
		assert_eq!(RepositoryRepoOneofCase::value_of("IVY_REPO"), RepositoryRepoOneofCase::IvyRepo);
		assert_eq!(RepositoryRepoOneofCase::RepooneofNotSet.get_number(), 0);
		let e = java_try(|| Ok(RepositoryRepoOneofCase::value_of("X"))).unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: No enum constant com.android.bundle.AppDependenciesOuterClass.Repository.RepoOneofCase.X"
		);
	}
}
