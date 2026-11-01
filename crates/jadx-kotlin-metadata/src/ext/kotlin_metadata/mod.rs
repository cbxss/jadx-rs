//! Hand-written subset of kotlin-metadata-jvm 2.3.10 (`kotlin.metadata.*`, `kotlin.Metadata`)
//! read by jadx-kotlin-metadata (PORTING.md resolved question 19n).

pub mod bit_encoding;
pub mod flags;
pub mod jvm;
pub mod jvm_name_resolver;
pub mod km;
pub mod kotlin_class_metadata;
pub mod metadata;
pub mod proto;
pub mod protobuf;

pub use jvm::{JvmFieldSignature, JvmMetadataVersion, JvmMethodSignature};
pub use km::{KmClass, KmFunction, KmProperty, KmValueParameter};
pub use kotlin_class_metadata::{KotlinClassMetadata, KotlinClassMetadataClass, INCONSISTENT_KOTLIN_METADATA_EXCEPTION};
pub use metadata::Metadata;

#[cfg(test)]
mod tests;
