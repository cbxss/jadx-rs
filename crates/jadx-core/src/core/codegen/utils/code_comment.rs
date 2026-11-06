// Ported from jadx-core/src/main/java/jadx/core/codegen/utils/CodeComment.java

use crate::api::data::comment_style::CommentStyle;
use crate::api::data::i_code_comment::ICodeComment;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public class CodeComment`. Value class; Java equality is identity (TYPES.tsv `value`,
/// `identity`), so neither `PartialEq` nor `Clone` is derived: Java has no `clone()` for this type,
/// and identity-sensitive callers hold it as `Shared<CodeComment>` (`ptr_eq`).
///
/// `comment` and `style` are `Option` because Java stores whatever `ICodeComment.getComment()` /
/// `getStyle()` return, and `JadxCodeComment`'s json-deserialization constructor leaves `comment`
/// null (and an explicit JSON `null` or `setStyle(null)` makes `style` null). Java then prints
/// them as `null`. Requires the matching `overrides.tsv` rows (PORTING.md rule 3).
#[derive(Debug)]
pub struct CodeComment {
	comment: Option<JStr>,
	style: Option<CommentStyle>,
}

impl CodeComment {
	/// Java `public CodeComment(String comment, CommentStyle style)`.
	pub fn new_string_comment_style(comment: Option<JStr>, style: Option<CommentStyle>) -> CodeComment {
		CodeComment { comment, style }
	}

	/// Java `public CodeComment(ICodeComment comment)`: `this(comment.getComment(), comment.getStyle())`.
	/// Stores a null comment or style as-is, like Java's constructor (no dereference). The Rust
	/// `ICodeComment` trait currently returns non-null `JStr` / `CommentStyle`, so both are wrapped
	/// in `Some`; if the trait gains `Option` returns, pass them through unchanged.
	pub fn new_i_code_comment(comment: &dyn ICodeComment) -> CodeComment {
		CodeComment::new_string_comment_style(Some(comment.get_comment()), Some(comment.get_style()))
	}

	/// Java `public String getComment()`.
	pub fn get_comment(&self) -> Option<JStr> {
		self.comment.clone()
	}

	/// Java `public CommentStyle getStyle()`.
	pub fn get_style(&self) -> Option<CommentStyle> {
		self.style
	}

	/// Java `@Override public String toString()`:
	/// `"CodeComment{" + style + ": '" + comment + "'}"`. `style` is concatenated via its
	/// `toString()`, which for `CommentStyle` is `name()`; a null operand prints as `null`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CodeComment{");
		match &self.style {
			Some(style) => {
				sb.append(&style.to_jstring());
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(": '");
		match &self.comment {
			Some(comment) => {
				sb.append(comment);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str("'}");
		sb.build()
	}
}

crate::java_to_string_no_cx!(CodeComment);

impl std::fmt::Display for CodeComment {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.to_jstring(), f)
	}
}

// PORTING.md 25 L1: holds no body ID (`AttrList` element).
crate::trace_none!(CodeComment);
