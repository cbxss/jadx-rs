// Ported from jadx-core/src/main/java/jadx/api/impl/SimpleCodeInfo.java

use crate::api::i_code_info::ICodeInfo;
use crate::api::metadata::i_code_metadata::{self, ICodeMetadata};
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public class SimpleCodeInfo implements ICodeInfo`.
///
/// TYPES.tsv: scope `value`, equality `identity`. The only field is `code` (`final String`, value
/// `JStr` per OWNERSHIP.tsv). Callers hold it as `Shared<dyn ICodeInfo>` (`ICodeInfo` has an empty
/// Rust column), so `SimpleCodeInfo::new(..)` returns the value and callers upcast it.
#[derive(Clone, Debug)]
pub struct SimpleCodeInfo {
	code: JStr,
}

impl SimpleCodeInfo {
	/// Java `public SimpleCodeInfo(String code)`.
	pub fn new(code: JStr) -> SimpleCodeInfo {
		SimpleCodeInfo { code }
	}

	/// Java `public String toString()`: returns the code.
	pub fn to_jstring(&self) -> JStr {
		self.code.clone()
	}
}

crate::java_to_string_no_cx!(SimpleCodeInfo);

impl ICodeInfo for SimpleCodeInfo {
	/// Java `public String getCodeStr()`.
	fn get_code_str(&self) -> JStr {
		self.code.clone()
	}

	/// Java `public ICodeMetadata getCodeMetadata()`: returns `ICodeMetadata.EMPTY`.
	/// Returns a handle to the shared singleton (identity matters for `AnnotatedCodeInfo`).
	fn get_code_metadata(&self) -> Shared<dyn ICodeMetadata> {
		i_code_metadata::EMPTY.clone()
	}

	/// Java `public boolean hasMetadata()`.
	fn has_metadata(&self) -> bool {
		false
	}
}
