// Ported from jadx-core/src/main/java/jadx/api/impl/SimpleCodeInfo.java

use std::cell::RefCell;

use crate::api::i_code_info::ICodeInfo;
use crate::api::metadata::i_code_metadata::{self, ICodeMetadata};
use crate::ir::Shared;
use crate::java::{ChunkedBuilder, JStr, JStrUnits};

/// Java `public class SimpleCodeInfo implements ICodeInfo`.
///
/// TYPES.tsv: scope `value`, equality `identity`. The only field is `code` (`final String`, value
/// `JStr` per OWNERSHIP.tsv). Callers hold it as `Shared<dyn ICodeInfo>` (`ICodeInfo` has an empty
/// Rust column), so `SimpleCodeInfo::new(..)` returns the value and callers upcast it.
#[derive(Clone)]
pub struct SimpleCodeInfo {
	code: RefCell<Code>,
}

/// The code; a very large one stays in the writer's pieces until somebody needs the string.
#[derive(Clone)]
enum Code {
	Str(JStr),
	Pieces(ChunkedBuilder),
}

impl SimpleCodeInfo {
	/// Java `public SimpleCodeInfo(String code)`.
	pub fn new(code: JStr) -> SimpleCodeInfo {
		SimpleCodeInfo { code: RefCell::new(Code::Str(code)) }
	}

	/// `new SimpleCodeInfo(code.toString())`.
	pub(crate) fn new_from_builder(code: ChunkedBuilder) -> SimpleCodeInfo {
		if code.is_chunked() {
			SimpleCodeInfo { code: RefCell::new(Code::Pieces(code)) }
		} else {
			SimpleCodeInfo::new(code.finish(0))
		}
	}

	/// Java `public String toString()`: returns the code.
	pub fn to_jstring(&self) -> JStr {
		self.get_code_str()
	}
}

crate::java_to_string_no_cx!(SimpleCodeInfo);

impl ICodeInfo for SimpleCodeInfo {
	/// Java `public String getCodeStr()`.
	fn get_code_str(&self) -> JStr {
		let mut code = self.code.borrow_mut();
		if let Code::Pieces(b) = &mut *code {
			let s = std::mem::take(b).finish(0);
			*code = Code::Str(s);
		}
		match &*code {
			Code::Str(s) => s.clone(),
			Code::Pieces(_) => unreachable!(),
		}
	}

	fn with_code_pieces(&self, f: &mut dyn FnMut(&[JStrUnits<'_>])) {
		match &*self.code.borrow() {
			Code::Str(s) => f(&[s.units()]),
			Code::Pieces(b) => f(&b.units()),
		}
	}

	/// Java `public ICodeMetadata getCodeMetadata()`: returns `ICodeMetadata.EMPTY`.
	/// Returns a handle to the shared singleton (identity matters for `AnnotatedCodeInfo`).
	fn get_code_metadata(&self) -> Shared<dyn ICodeMetadata> {
		i_code_metadata::empty()
	}

	/// Java `public boolean hasMetadata()`.
	fn has_metadata(&self) -> bool {
		false
	}
}
