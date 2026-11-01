// Ported from jadx-core/src/main/java/jadx/api/data/impl/JadxCodeComment.java

use crate::api::data::comment_style::CommentStyle;
use crate::api::data::i_code_comment::ICodeComment;
use crate::api::data::i_java_code_ref::IJavaCodeRef;
use crate::api::data::i_java_node_ref::IJavaNodeRef;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public class JadxCodeComment implements ICodeComment`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override), so no
/// `PartialEq`; callers hold it as `Shared<dyn ICodeComment>` and compare with `ptr_eq`.
/// `IJavaNodeRef` / `IJavaCodeRef` are open-implementor traits with an empty Rust column in
/// TYPES.tsv; the fields own the trait object (`Box<dyn ..>`).
pub struct JadxCodeComment {
	/// OWNERSHIP.tsv: `Option<IJavaNodeRef>` (null only after the json-deserialization ctor).
	node_ref: Option<Box<dyn IJavaNodeRef>>,
	/// OWNERSHIP.tsv: `Option<IJavaCodeRef>` (`@Nullable`).
	code_ref: Option<Box<dyn IJavaCodeRef>>,
	/// OWNERSHIP.tsv: `Option<JStr>` (null only after the json-deserialization ctor).
	comment: Option<JStr>,
	/// Java initializer `= CommentStyle.LINE`.
	style: CommentStyle,
}

impl JadxCodeComment {
	/// Java `JadxCodeComment(IJavaNodeRef nodeRef, String comment)`.
	pub fn new_i_java_node_ref_string(node_ref: Box<dyn IJavaNodeRef>, comment: JStr) -> JadxCodeComment {
		JadxCodeComment::new_i_java_node_ref_i_java_code_ref_string(node_ref, None, comment)
	}

	/// Java `JadxCodeComment(IJavaNodeRef nodeRef, String comment, CommentStyle style)`.
	pub fn new_i_java_node_ref_string_comment_style(
		node_ref: Box<dyn IJavaNodeRef>,
		comment: JStr,
		style: CommentStyle,
	) -> JadxCodeComment {
		JadxCodeComment::new_i_java_node_ref_i_java_code_ref_string_comment_style(node_ref, None, comment, style)
	}

	/// Java `JadxCodeComment(IJavaNodeRef nodeRef, @Nullable IJavaCodeRef codeRef, String comment)`.
	pub fn new_i_java_node_ref_i_java_code_ref_string(
		node_ref: Box<dyn IJavaNodeRef>,
		code_ref: Option<Box<dyn IJavaCodeRef>>,
		comment: JStr,
	) -> JadxCodeComment {
		JadxCodeComment::new_i_java_node_ref_i_java_code_ref_string_comment_style(
			node_ref,
			code_ref,
			comment,
			CommentStyle::LINE,
		)
	}

	/// Java `JadxCodeComment(IJavaNodeRef nodeRef, @Nullable IJavaCodeRef codeRef, String comment,
	/// CommentStyle style)`.
	pub fn new_i_java_node_ref_i_java_code_ref_string_comment_style(
		node_ref: Box<dyn IJavaNodeRef>,
		code_ref: Option<Box<dyn IJavaCodeRef>>,
		comment: JStr,
		style: CommentStyle,
	) -> JadxCodeComment {
		JadxCodeComment {
			node_ref: Some(node_ref),
			code_ref,
			comment: Some(comment),
			style,
		}
	}

	/// Java `JadxCodeComment()` — for json deserialization.
	pub fn new() -> JadxCodeComment {
		JadxCodeComment {
			node_ref: None,
			code_ref: None,
			comment: None,
			style: CommentStyle::LINE,
		}
	}

	/// Java `getNodeRef()`. Returns null (`None`) after the json ctor, as Java does; the NPE is
	/// raised at use, in the `ICodeComment::get_node_ref` impl below.
	pub fn get_node_ref(&self) -> Option<&dyn IJavaNodeRef> {
		self.node_ref.as_deref()
	}

	/// Java `setNodeRef(IJavaNodeRef nodeRef)`.
	pub fn set_node_ref(&mut self, node_ref: Box<dyn IJavaNodeRef>) {
		self.node_ref = Some(node_ref);
	}

	/// Java `@Nullable getCodeRef()`.
	pub fn get_code_ref(&self) -> Option<&dyn IJavaCodeRef> {
		self.code_ref.as_deref()
	}

	/// Java `setCodeRef(@Nullable IJavaCodeRef codeRef)`.
	pub fn set_code_ref(&mut self, code_ref: Option<Box<dyn IJavaCodeRef>>) {
		self.code_ref = code_ref;
	}

	/// Java `getComment()`. Returns null (`None`) after the json ctor, as Java does; the NPE is
	/// raised at use, in the `ICodeComment::get_comment` impl below. (Java's
	/// `CodeComment(ICodeComment)`, CodeComment.java:16-17, stores a null comment without throwing;
	/// only the json ctor produces it, out of scope v1.)
	pub fn get_comment(&self) -> Option<JStr> {
		self.comment.clone()
	}

	/// Java `setComment(String comment)`.
	pub fn set_comment(&mut self, comment: JStr) {
		self.comment = Some(comment);
	}

	/// Java `getStyle()`.
	pub fn get_style(&self) -> CommentStyle {
		self.style
	}

	/// Java `setStyle(CommentStyle style)`.
	pub fn set_style(&mut self, style: CommentStyle) {
		self.style = style;
	}

	/// Java `compareTo(@NotNull ICodeComment other)`.
	pub fn compare_to(&self, other: &dyn ICodeComment) -> i32 {
		// Java calls the interface getters (`this.getNodeRef()` etc.), which NPE on null at use.
		let cmp_node_ref = ICodeComment::get_node_ref(self).compare_to(other.get_node_ref());
		if cmp_node_ref != 0 {
			return cmp_node_ref;
		}
		if let (Some(this_code_ref), Some(other_code_ref)) = (self.get_code_ref(), other.get_code_ref()) {
			return this_code_ref.compare_to(other_code_ref);
		}
		// Java `String.compareTo`; only the sign is consumed (Comparable sorting).
		ICodeComment::get_comment(self).java_cmp(&other.get_comment()) as i32
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("JadxCodeComment{");
		match &self.node_ref {
			None => {
				sb.append_str("null");
			}
			Some(node_ref) => {
				sb.append(&node_ref.to_jstring());
			}
		}
		sb.append_str(", ref=");
		match &self.code_ref {
			None => {
				sb.append_str("null");
			}
			Some(code_ref) => {
				sb.append(&code_ref.to_jstring());
			}
		}
		sb.append_str(", comment='");
		match &self.comment {
			None => {
				sb.append_str("null");
			}
			Some(comment) => {
				sb.append(comment);
			}
		}
		sb.append_char(b'\'' as u16);
		sb.append_str(", style=");
		sb.append(&self.style.to_jstring());
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

impl ICodeComment for JadxCodeComment {
	fn get_node_ref(&self) -> &dyn IJavaNodeRef {
		// Java returns null after the json ctor; callers NPE on use.
		JadxCodeComment::get_node_ref(self).expect("NPE: JadxCodeComment.nodeRef is null")
	}

	fn get_code_ref(&self) -> Option<&dyn IJavaCodeRef> {
		JadxCodeComment::get_code_ref(self)
	}

	fn get_comment(&self) -> JStr {
		// Java returns null after the json ctor; callers NPE on use.
		JadxCodeComment::get_comment(self).expect("NPE: JadxCodeComment.comment is null")
	}

	fn get_style(&self) -> CommentStyle {
		JadxCodeComment::get_style(self)
	}

	fn compare_to(&self, other: &dyn ICodeComment) -> i32 {
		JadxCodeComment::compare_to(self, other)
	}
}
