// Hand-written shared code for jadx-kotlin-metadata: KotlinClassMetadata (sealed: Class, FileFacade, SyntheticClass, MultiFileClassFacade, MultiFileClassPart, Unknown) + readLenient
//
// kotlin.metadata.jvm `KotlinClassMetadata.readLenient` / `readStrict` (`JvmReadUtils.readMetadataImpl`,
// kotlin-metadata-jvm 2.3.10): the version check (`checkMetadataVersionForRead`, outside the
// wrapping), dispatch on `kind` with eager decoding, and `wrapIntoMetadataExceptionWhenNeeded`
// (an `IllegalArgumentException` passes through, anything else becomes an
// `InconsistentKotlinMetadataException` with the original as cause). Only `Class` keeps its
// decoded content; the other kinds are decoded (so they fail the same way) and dropped.

use jadx_java::java::exceptions::{throw, JavaThrowable, ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION};
use jadx_java::java::{JResult, JStr};

use super::jvm::{self, JvmMetadataVersion};
use super::km::{self, KmClass};
use super::metadata::Metadata;
use super::proto;

/// `kotlin.metadata.InconsistentKotlinMetadataException` (an `IllegalArgumentException`).
pub static INCONSISTENT_KOTLIN_METADATA_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "kotlin.metadata.InconsistentKotlinMetadataException", parent: Some(&ILLEGAL_ARGUMENT_EXCEPTION) };

/// `InconsistentKotlinMetadataException(message)`.
pub fn inconsistent(message: &str) -> JavaThrowable {
	JavaThrowable::new(&INCONSISTENT_KOTLIN_METADATA_EXCEPTION, message)
}

/// `KotlinClassMetadata` (sealed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KotlinClassMetadata {
	Class(KotlinClassMetadataClass),
	FileFacade,
	SyntheticClass,
	MultiFileClassFacade,
	MultiFileClassPart,
	Unknown,
}

/// `KotlinClassMetadata.Class`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KotlinClassMetadataClass {
	pub km_class: KmClass,
}

impl KotlinClassMetadataClass {
	pub fn get_km_class(&self) -> &KmClass {
		&self.km_class
	}
}

pub const CLASS_KIND: i32 = 1;
pub const FILE_FACADE_KIND: i32 = 2;
pub const SYNTHETIC_CLASS_KIND: i32 = 3;
pub const MULTI_FILE_CLASS_FACADE_KIND: i32 = 4;
pub const MULTI_FILE_CLASS_PART_KIND: i32 = 5;

impl KotlinClassMetadata {
	/// `KotlinClassMetadata.readLenient(m)`; malformed / unsupported data unwinds with
	/// `ILLEGAL_ARGUMENT_EXCEPTION` and Kotlin's message (and cause) — never `Result`.
	pub fn read_lenient(annotation_data: Metadata) -> KotlinClassMetadata {
		read_metadata_impl(&annotation_data, true).unwrap_or_else(|e| throw(e))
	}

	/// `KotlinClassMetadata.readStrict(m)`; same failures as `read_lenient`, plus versions newer
	/// than the library supports.
	pub fn read_strict(annotation_data: Metadata) -> KotlinClassMetadata {
		read_metadata_impl(&annotation_data, false).unwrap_or_else(|e| throw(e))
	}
}

// ---------------------------------------------------------------------------------------------
// org.jetbrains.kotlin.metadata.deserialization.MetadataVersion / BinaryVersion

/// `BinaryVersion.UNKNOWN`.
const UNKNOWN: i32 = -1;
/// `BinaryVersion.MAX_LENGTH`.
const MAX_LENGTH: usize = 1024;
/// `MetadataVersion.INSTANCE` (2.3.0) and `INSTANCE_NEXT` (2.4.0).
const INSTANCE: (i32, i32, i32) = (2, 3, 0);
const INSTANCE_NEXT: (i32, i32, i32) = (2, 4, 0);

/// Compiler `MetadataVersion(versionArray, isStrictSemantics)`.
struct CompilerMetadataVersion<'a> {
	numbers: &'a [i32],
	major: i32,
	minor: i32,
	patch: i32,
	is_strict_semantics: bool,
}

impl<'a> CompilerMetadataVersion<'a> {
	fn new(numbers: &'a [i32], is_strict_semantics: bool) -> JResult<CompilerMetadataVersion<'a>> {
		if numbers.len() > 3 && numbers.len() > MAX_LENGTH {
			return Err(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				format!("BinaryVersion with length more than {} are not supported. Provided length {}.", MAX_LENGTH, numbers.len()),
			));
		}
		let at = |i: usize| numbers.get(i).copied().unwrap_or(UNKNOWN);
		Ok(CompilerMetadataVersion { numbers, major: at(0), minor: at(1), patch: at(2), is_strict_semantics })
	}

	fn is_at_least(&self, major: i32, minor: i32, patch: i32) -> bool {
		if self.major > major {
			return true;
		}
		if self.major < major {
			return false;
		}
		if self.minor > minor {
			return true;
		}
		if self.minor < minor {
			return false;
		}
		self.patch >= patch
	}

	/// `newerThan(other)`: major, then minor only.
	fn newer_than(&self, other: (i32, i32, i32)) -> bool {
		if self.major > other.0 {
			return true;
		}
		if self.major < other.0 {
			return false;
		}
		self.minor > other.1
	}

	fn is_compatible_with_current_compiler_version(&self) -> bool {
		let limit = if self.is_strict_semantics { INSTANCE } else { INSTANCE_NEXT };
		// NOTE: 1.0 is a pre-Kotlin-1.0 metadata version, with which the current compiler is incompatible
		if self.major == 1 && self.minor == 0 {
			return false;
		}
		// The same for 0.*
		if self.major == 0 {
			return false;
		}
		!self.newer_than(limit)
	}

	/// `BinaryVersion.toString()`.
	fn to_jstring(&self) -> String {
		let versions: Vec<String> = self.numbers.iter().take_while(|n| **n != UNKNOWN).map(|n| n.to_string()).collect();
		if versions.is_empty() { "unknown".to_string() } else { versions.join(".") }
	}
}

fn version_to_string(v: (i32, i32, i32)) -> String {
	format!("{}.{}.{}", v.0, v.1, v.2)
}

/// `JvmReadUtils.checkMetadataVersionForRead(annotationData, lenient)`.
fn check_metadata_version_for_read(annotation_data: &Metadata, lenient: bool) -> JResult<()> {
	if annotation_data.metadata_version.is_empty() {
		return Err(JavaThrowable::new(
			&ILLEGAL_ARGUMENT_EXCEPTION,
			"Provided Metadata instance does not have metadataVersion in it and therefore is malformed and cannot be read.",
		));
	}
	// see JvmAnnotationNames.METADATA_STRICT_VERSION_SEMANTICS_FLAG
	let jvm_metadata_version =
		CompilerMetadataVersion::new(&annotation_data.metadata_version, (annotation_data.extra_int & (1 << 3)) != 0)?;
	throw_if_not_compatible(&jvm_metadata_version, lenient)
}

/// `JvmReadUtils.throwIfNotCompatible(jvmMetadataVersion, lenient)`.
fn throw_if_not_compatible(v: &CompilerMetadataVersion<'_>, lenient: bool) -> JResult<()> {
	let is_at_least_110 = v.is_at_least(1, 1, 0);
	let is_compatible = if lenient { is_at_least_110 } else { v.is_compatible_with_current_compiler_version() };
	if !is_compatible {
		// Kotlin 1.0 produces classfiles with metadataVersion = 1.1.0, while 1.0.0 represents
		// unsupported pre-1.0 Kotlin (see MetadataVersion.kt:39)
		let postfix = if !is_at_least_110 {
			"while minimum supported version is 1.1.0 (Kotlin 1.0).".to_string()
		} else {
			format!(
				"while maximum supported version is {}. To support newer versions, update the kotlin-metadata-jvm library.",
				version_to_string(if v.is_strict_semantics { INSTANCE } else { INSTANCE_NEXT })
			)
		};
		return Err(JavaThrowable::new(
			&ILLEGAL_ARGUMENT_EXCEPTION,
			format!("Provided Metadata instance has version {}, {}", v.to_jstring(), postfix),
		));
	}
	Ok(())
}

/// `JvmReadUtils.isLessThan14(annotationData)`.
fn is_less_than_14(annotation_data: &Metadata) -> JResult<bool> {
	Ok(JvmMetadataVersion::from_int_array(&annotation_data.metadata_version)? < JvmMetadataVersion { major: 1, minor: 4, patch: 0 })
}

/// `Metadata.requireNotEmpty()`.
fn require_not_empty(annotation_data: &Metadata) -> JResult<&[JStr]> {
	if annotation_data.data1.is_empty() {
		return Err(inconsistent("Metadata is missing: kotlin.Metadata.data1 must not be an empty array"));
	}
	Ok(&annotation_data.data1)
}

/// `JvmReadUtils.readKmClass(annotationData)`.
fn read_km_class(annotation_data: &Metadata) -> JResult<KmClass> {
	let (strings, proto) = jvm::read_data_from(require_not_empty(annotation_data)?, &annotation_data.data2, &proto::CLASS)?;
	let less_than_14 = is_less_than_14(annotation_data)?;
	km::to_km_class(&proto, &strings, less_than_14)
}

/// `JvmReadUtils.readKmPackage(annotationData)`.
fn read_km_package(annotation_data: &Metadata) -> JResult<()> {
	let (strings, proto) = jvm::read_data_from(require_not_empty(annotation_data)?, &annotation_data.data2, &proto::PACKAGE)?;
	let less_than_14 = is_less_than_14(annotation_data)?;
	km::to_km_package(&proto, &strings, less_than_14)
}

/// `JvmReadUtils.readKmLambda(annotationData)`.
fn read_km_lambda(annotation_data: &Metadata) -> JResult<()> {
	if annotation_data.data1.is_empty() {
		return Ok(());
	}
	let (strings, proto) = jvm::read_data_from(&annotation_data.data1, &annotation_data.data2, &proto::FUNCTION)?;
	let less_than_14 = is_less_than_14(annotation_data)?;
	km::to_km_lambda(&proto, &strings, less_than_14)
}

/// The kind dispatch inside `wrapIntoMetadataExceptionWhenNeeded`; each constructor ends with
/// `JvmMetadataVersion(annotationData.metadataVersion)`.
fn read_kind(annotation_data: &Metadata) -> JResult<KotlinClassMetadata> {
	let version = || JvmMetadataVersion::from_int_array(&annotation_data.metadata_version);
	Ok(match annotation_data.kind {
		CLASS_KIND => {
			let km_class = read_km_class(annotation_data)?;
			version()?;
			KotlinClassMetadata::Class(KotlinClassMetadataClass { km_class })
		}
		FILE_FACADE_KIND => {
			read_km_package(annotation_data)?;
			version()?;
			KotlinClassMetadata::FileFacade
		}
		SYNTHETIC_CLASS_KIND => {
			read_km_lambda(annotation_data)?;
			version()?;
			KotlinClassMetadata::SyntheticClass
		}
		MULTI_FILE_CLASS_FACADE_KIND => {
			version()?;
			KotlinClassMetadata::MultiFileClassFacade
		}
		MULTI_FILE_CLASS_PART_KIND => {
			read_km_package(annotation_data)?;
			version()?;
			KotlinClassMetadata::MultiFileClassPart
		}
		_ => {
			version()?;
			KotlinClassMetadata::Unknown
		}
	})
}

/// `JvmReadUtils.readMetadataImpl(annotationData, lenient)`.
pub fn read_metadata_impl(annotation_data: &Metadata, lenient: bool) -> JResult<KotlinClassMetadata> {
	check_metadata_version_for_read(annotation_data, lenient)?;
	// wrapIntoMetadataExceptionWhenNeeded
	read_kind(annotation_data).map_err(|e| {
		if e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION) {
			// rethrow IAE as it is already correct exception type
			e
		} else {
			// other exceptions, like IOOBE or InvalidProtocolBufferException from proto parser
			inconsistent("Exception occurred when reading Kotlin metadata").with_cause(e)
		}
	})
}
