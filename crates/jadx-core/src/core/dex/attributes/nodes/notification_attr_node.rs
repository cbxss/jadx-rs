// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/NotificationAttrNode.java

//! Java `public abstract class NotificationAttrNode extends LineAttrNode implements ICodeNode`.
//!
//! Abstract base of `ClassNode`, `FieldNode` and `MethodNode`. Like `LineAttrNode`, it is an
//! embeddable base struct: subclasses hold a `notification_attr_node: NotificationAttrNode` field and
//! reach these members through it (e.g. `root.arenas.methods[mth].notification_attr_node
//! .add_debug_comment(..)`). It declares no fields of its own. TYPES.tsv scope `value`.
//!
//! The base has no ID and no `root` of its own. Members that Java reaches through `this.root()`
//! take `root` as a parameter. Members that hand `this` to `ErrorsCounter` need the node's identity
//! (`IDexNode::Id`) and are associated functions taking `root` plus `this` (PORTING.md "Calling
//! convention"), like the `IDexNode` members.

use crate::api::comments_level::CommentsLevel;
use crate::api::data::comment_style::CommentStyle;
use crate::core::codegen::utils::code_comment::CodeComment;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_node::forward_attribute_node;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::jadx_comments_attr::add_i_attribute_node_comments_level_string;
use crate::core::dex::attributes::nodes::line_attr_node::LineAttrNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::errors_counter::{self, ErrorNodeRef};
use crate::core::utils::utils::get_stack_trace_throwable;
use crate::java::exceptions::JavaThrowable;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public abstract class NotificationAttrNode extends LineAttrNode implements ICodeNode`.
pub struct NotificationAttrNode {
	/// Java `extends LineAttrNode` (embedded base; `IAttributeNode` is forwarded through it).
	pub(crate) line_attr_node: LineAttrNode,
}

impl Default for NotificationAttrNode {
	fn default() -> Self {
		NotificationAttrNode::new()
	}
}

impl NotificationAttrNode {
	/// Java implicit constructor of the abstract class (`super()` chain). Subclass constructors call it
	/// as their `super(..)`.
	pub fn new() -> NotificationAttrNode {
		NotificationAttrNode {
			line_attr_node: LineAttrNode::new(),
		}
	}

	/// Java `public boolean checkCommentsLevel(CommentsLevel required)`:
	/// `return required.filter(this.root().getArgs().getCommentsLevel());`
	pub fn check_comments_level(&self, root: &RootNode, required: CommentsLevel) -> bool {
		required.filter(root.get_args().get_comments_level())
	}

	/// Java `public void addError(String errStr, Throwable e)`:
	/// `ErrorsCounter.error(this, errStr, e);`
	/// `this` is the node's identity (`IDexNode::Id` of ClassId/MethodId/FieldId/PackageId, carried as
	/// `ErrorNodeRef`); `ErrorsCounter.error` stores it and adds the `JADX_ERROR` attribute itself.
	pub fn add_error(root: &mut RootNode, this: impl Into<ErrorNodeRef>, err_str: JStr, e: JavaThrowable) {
		jadx_java::jframe!("jadx.core.dex.attributes.nodes.NotificationAttrNode", "addError", "NotificationAttrNode.java", 19; "error");
		errors_counter::error(root, this, err_str, Some(e));
	}

	/// Java `public void addWarn(String warn)`:
	/// `ErrorsCounter.warning(this, warn); JadxCommentsAttr.add(this, CommentsLevel.WARN, warn);
	/// this.add(AFlag.INCONSISTENT_CODE);`
	///
	/// The node is re-fetched from `root` by its ID for the last two steps (Java `this`).
	pub fn add_warn(root: &mut RootNode, this: impl Into<ErrorNodeRef>, warn: JStr) {
		let node: ErrorNodeRef = this.into();
		errors_counter::warning(root, node, warn.clone());
		add_warn_comment_and_flag(root, node, warn);
	}

	/// Java `public void addCodeComment(String comment)`:
	/// `addAttr(AType.CODE_COMMENTS, new CodeComment(comment, CommentStyle.LINE));`
	pub fn add_code_comment_string(&mut self, comment: JStr) {
		self.add_attr_i_jadx_attr_type_t(
			&a_type::CODE_COMMENTS,
			CodeComment::new_string_comment_style(Some(comment), Some(CommentStyle::LINE)),
		);
	}

	/// Java `public void addCodeComment(String comment, CommentStyle style)`:
	/// `addAttr(AType.CODE_COMMENTS, new CodeComment(comment, style));`
	pub fn add_code_comment_string_comment_style(&mut self, comment: JStr, style: CommentStyle) {
		self.add_attr_i_jadx_attr_type_t(
			&a_type::CODE_COMMENTS,
			CodeComment::new_string_comment_style(Some(comment), Some(style)),
		);
	}

	/// Java `public void addWarnComment(String warn)`:
	/// `JadxCommentsAttr.add(this, CommentsLevel.WARN, warn);`
	pub fn add_warn_comment_string(&mut self, warn: JStr) {
		add_i_attribute_node_comments_level_string(self, CommentsLevel::WARN, warn);
	}

	/// Java `public void addWarnComment(String warn, Throwable exc)`:
	/// `String commentStr = warn + root().getArgs().getCodeNewLineStr() + Utils.getStackTrace(exc);`
	/// `JadxCommentsAttr.add(this, CommentsLevel.WARN, commentStr);`
	///
	/// Borrow shape: `root` must not alias the node that holds `self` (a forwarder for an arena node
	/// copies the new-line string out first, or passes a separate root reference).
	pub fn add_warn_comment_string_throwable(&mut self, root: &RootNode, warn: JStr, exc: JavaThrowable) {
		let mut sb = JStrBuilder::new();
		sb.append(&warn);
		sb.append(root.get_args().get_code_new_line_str());
		sb.append(&get_stack_trace_throwable(&exc));
		let comment_str = sb.build();
		add_i_attribute_node_comments_level_string(self, CommentsLevel::WARN, comment_str);
	}

	/// Java `public void addInfoComment(String commentStr)`:
	/// `JadxCommentsAttr.add(this, CommentsLevel.INFO, commentStr);`
	pub fn add_info_comment(&mut self, comment_str: JStr) {
		add_i_attribute_node_comments_level_string(self, CommentsLevel::INFO, comment_str);
	}

	/// Java `public void addDebugComment(String commentStr)`:
	/// `JadxCommentsAttr.add(this, CommentsLevel.DEBUG, commentStr);`
	pub fn add_debug_comment(&mut self, comment_str: JStr) {
		add_i_attribute_node_comments_level_string(self, CommentsLevel::DEBUG, comment_str);
	}

	/// Java `public CommentsLevel getCommentsLevel()`:
	/// `return this.root().getArgs().getCommentsLevel();`
	pub fn get_comments_level(&self, root: &RootNode) -> CommentsLevel {
		root.get_args().get_comments_level()
	}
}

/// Second and third steps of Java `addWarn(String warn)` on the node `this`:
/// `JadxCommentsAttr.add(this, CommentsLevel.WARN, warn); this.add(AFlag.INCONSISTENT_CODE);`.
/// The arena node is fetched from `root` by its ID, so Java's `this` observes the same object.
fn add_warn_comment_and_flag(root: &mut RootNode, this: ErrorNodeRef, warn: JStr) {
	match this {
		ErrorNodeRef::Class(id) => {
			let node = &mut root.arenas.classes[id];
			add_i_attribute_node_comments_level_string(node, CommentsLevel::WARN, warn);
			node.add_a_flag(AFlag::INCONSISTENT_CODE);
		}
		ErrorNodeRef::Method(id) => {
			let node = &mut root.arenas.methods[id];
			add_i_attribute_node_comments_level_string(node, CommentsLevel::WARN, warn);
			node.add_a_flag(AFlag::INCONSISTENT_CODE);
		}
		ErrorNodeRef::Field(id) => {
			let node = &mut root.arenas.fields[id];
			add_i_attribute_node_comments_level_string(node, CommentsLevel::WARN, warn);
			node.add_a_flag(AFlag::INCONSISTENT_CODE);
		}
		ErrorNodeRef::Pkg(id) => {
			let node = &mut root.arenas.packages[id];
			add_i_attribute_node_comments_level_string(node, CommentsLevel::WARN, warn);
			node.add_a_flag(AFlag::INCONSISTENT_CODE);
		}
	}
}

// NotificationAttrNode extends LineAttrNode, which extends AttrNode, so IAttributeNode is inherited
// through the embedded base chain.
forward_attribute_node!(NotificationAttrNode, line_attr_node, attr_node);
