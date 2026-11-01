// Ported from jadx-core/src/main/java/jadx/api/impl/AnnotatedCodeInfo.java

// NOTE (guide gap): `CodeMetadataStorage.build(..)` is a static method of an unported-in-this-batch
// class; it is called as the free function `code_metadata_storage::build` (PORTING.md rule: static
// methods are free functions). `ICodeInfo` / `ICodeMetadata` are interfaces with identity equality
// and empty Rust columns, so they are `Shared<dyn ..>` handles (PORTING.md rule 9).
// `ICodeMetadata.EMPTY` (interface static constant) is the accessor `i_code_metadata::empty()`,
// which returns the one shared singleton so `hasMetadata`'s `!=` identity test is preserved.
use crate::api::i_code_info::ICodeInfo;
use crate::api::metadata::i_code_annotation::ICodeAnnotation;
use crate::api::metadata::i_code_metadata::{self, ICodeMetadata};
use crate::api::metadata::impl_::code_metadata_storage;
use crate::ir::Shared;
use std::collections::BTreeMap;
use crate::java::util::HashMap;
use crate::java::JStr;

/// Java `public class AnnotatedCodeInfo implements ICodeInfo`.
///
/// Value class with no subclasses. Java's `==`/`!=` on `ICodeInfo` values is identity, so
/// instances are held as `Shared<dyn ICodeInfo>` by their users (`AnnotatedCodeWriter`,
/// `CodeMetadataAdapter`), not stored in a struct field here.
pub struct AnnotatedCodeInfo {
	/// Java `private final String code`.
	code: JStr,
	/// Java `private final ICodeMetadata metadata`. Interface with identity equality, so it is a
	/// shared handle (`CodeMetadataStorage.build` returns a fresh or singleton object).
	metadata: Shared<dyn ICodeMetadata>,
}

impl AnnotatedCodeInfo {
	/// Java `public AnnotatedCodeInfo(String code, Map<Integer, Integer> lineMapping,
	/// Map<Integer, ICodeAnnotation> annotations)`.
	///
	/// Java passes the maps to `CodeMetadataStorage.build`, which keeps `lineMapping` by reference
	/// (`this.lines = lines`), so the maps are taken by value (ownership moves into the storage).
	pub fn new(
		code: JStr,
		line_mapping: BTreeMap<i32, i32>,
		annotations: HashMap<i32, Shared<dyn ICodeAnnotation>>,
	) -> AnnotatedCodeInfo {
		let metadata = code_metadata_storage::build(line_mapping, annotations);
		AnnotatedCodeInfo { code, metadata }
	}

	/// Java `public String toString()`: returns the code text.
	pub fn to_jstring(&self) -> JStr {
		self.code.clone()
	}
}

crate::java_to_string_no_cx!(AnnotatedCodeInfo);

impl ICodeInfo for AnnotatedCodeInfo {
	/// Java `@Override public String getCodeStr()`.
	fn get_code_str(&self) -> JStr {
		self.code.clone()
	}

	/// Java `@Override public ICodeMetadata getCodeMetadata()`: returns the stored object, so the
	/// handle is cloned (same object, Java aliasing).
	fn get_code_metadata(&self) -> Shared<dyn ICodeMetadata> {
		self.metadata.clone()
	}

	/// Java `@Override public boolean hasMetadata()`: `metadata != ICodeMetadata.EMPTY`.
	fn has_metadata(&self) -> bool {
		// JAVA: metadata != ICodeMetadata.EMPTY (identity test against the interface singleton)
		!self.metadata.ptr_eq(&i_code_metadata::empty())
	}
}
