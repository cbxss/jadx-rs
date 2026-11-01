// Ported from jadx-core/src/main/java/jadx/api/metadata/annotations/NodeEnd.java

use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::java::jstr::JStr;

/// Java `public class NodeEnd implements ICodeAnnotation` (class or method body end marker).
///
/// Value scope with identity equality (TYPES.tsv). Java's only instance is the `VALUE` singleton
/// and its constructor is private, so the private field keeps `NodeEnd` constructible only through
/// `NodeEnd::VALUE`. Stored as an annotation it is a `Shared<dyn ICodeAnnotation>` (PORTING.md
/// rule 9). Identity here is kind-based: every `NodeEnd` is the same value (`AnnType::END`, text
/// `"END"`). `VALUE` is a `const`, so each use is a fresh copy and ptr identity between two
/// attachments is not preserved. No Java site compares `NodeEnd` with `==` (callers only attach it
/// or read it back), so this is not observable.
#[derive(Clone, Copy, Debug)]
pub struct NodeEnd {
	_private: (),
}

impl NodeEnd {
	/// Java `public static final NodeEnd VALUE = new NodeEnd();`
	pub const VALUE: NodeEnd = NodeEnd { _private: () };

	/// Java `toString()`: returns the literal `"END"`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from("END")
	}
}

impl ICodeAnnotation for NodeEnd {
	/// Java `getAnnType()`.
	fn get_ann_type(&self) -> AnnType {
		AnnType::END
	}

	/// Java `getClass().getName()`.
	fn java_class_name(&self) -> &'static str {
		"jadx.api.metadata.annotations.NodeEnd"
	}
}

crate::java_to_string_no_cx!(NodeEnd);
