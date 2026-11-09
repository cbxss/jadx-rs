// Ported from jadx-core/src/main/java/jadx/core/codegen/utils/CodeGenUtils.java

//! Java `public class CodeGenUtils` (static utility class; private constructor not ported).
//!
//! Every Java static method is a free function. `ICodeWriter` parameters are `&mut dyn ICodeWriter`
//! (open trait; callers reach a `Shared<dyn ICodeWriter>` through `get()`).
//!
//! `NotificationAttrNode` parameters: Java passes a `ClassNode` / `MethodNode` / `FieldNode`. In this
//! port `NotificationAttrNode` is the embedded base struct of those root-arena nodes, so callers pass
//! `&root.arenas.<x>s[id].notification_attr_node`. Its `checkCommentsLevel` / `getCommentsLevel`
//! read `this.root()`, so these functions take `root: &RootNode` first (shared borrows of the same
//! `RootNode` coexist). Parameters typed `ClassNode` in Java are `ClassId` plus `root`.

use std::any::TypeId;

use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;

use crate::api::comments_level::CommentsLevel;
use crate::api::data::comment_style::CommentStyle;
use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::utils::code_comment::CodeComment;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::jadx_comments_attr::JadxCommentsAttr;
use crate::core::dex::attributes::nodes::jadx_error::JadxError;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassId, CodeVarId};
use crate::java::exceptions::JavaThrowable;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public static void addErrorsAndComments(ICodeWriter code, NotificationAttrNode node)`.
pub fn add_errors_and_comments(root: &RootNode, code: &mut dyn ICodeWriter, node: &NotificationAttrNode) {
	add_comments(root, code, node);
	add_errors(root, code, node);
}

/// Java `public static void addErrors(ICodeWriter code, NotificationAttrNode node)`.
pub fn add_errors(root: &RootNode, code: &mut dyn ICodeWriter, node: &NotificationAttrNode) {
	if !node.check_comments_level(root, CommentsLevel::ERROR) {
		return;
	}
	// Java `getAll` returns `Collections.emptyList()` when absent -> `None` (PORTING.md rule 6).
	let errors = node.get_all::<JadxError>(&a_type::JADX_ERROR);
	if let Some(errors) = errors {
		// The guard is held while writing: the lambda only touches `code`, never the node's attributes.
		let guard = errors.get();
		let list = guard.get_list();
		if !list.is_empty() {
			// `.distinct()`: keep the first occurrence by Java `equals` (`JadxError` PartialEq).
			let mut distinct: Vec<&JadxError> = Vec::new();
			for err in list.iter() {
				if !distinct.iter().any(|d| **d == *err) {
					distinct.push(err);
				}
			}
			// `.sorted()`: natural order (`Comparable<JadxError>`), stable.
			distinct.sort_by(|a, b| a.cmp(b));
			for err in distinct {
				add_error(code, err.get_error(), err.get_cause());
			}
		}
	}
}

/// Java `public static void addError(ICodeWriter code, String errMsg, Throwable cause)`.
pub fn add_error(code: &mut dyn ICodeWriter, err_msg: &JStr, cause: Option<&JavaThrowable>) {
	code.start_line_string(&JStr::from("/*  JADX ERROR: ")).add_string(err_msg);
	if let Some(cause) = cause {
		code.inc_indent();
		crate::core::utils::utils::append_stack_trace(code, cause);
		code.dec_indent();
	}
	code.add_string(&JStr::from("*/"));
}

/// Java `public static void addComments(ICodeWriter code, NotificationAttrNode node)`.
pub fn add_comments(root: &RootNode, code: &mut dyn ICodeWriter, node: &NotificationAttrNode) {
	let comments_attr = node.get::<JadxCommentsAttr>(&a_type::JADX_COMMENTS);
	if let Some(comments_attr) = comments_attr {
		let comments = comments_attr.get().format_and_filter(node.get_comments_level(root));
		for comment in comments.iter() {
			code.start_line_string(&JStr::from("/* "))
				.add_multi_line(comment)
				.add_string(&JStr::from(" */"));
		}
	}
	add_code_comments_i_code_writer_notification_attr_node_i_attribute_node(root, code, node, Some(node));
}

/// Java `public static void addCodeComments(ICodeWriter code, NotificationAttrNode parent,
/// @Nullable IAttributeNode node)`.
///
/// `node` is any attribute node (instruction, region, class/method/field node); generic because
/// `IAttributeNode::get_all` needs `Self: Sized`. `'static` is required for the `instanceof
/// ICodeNode` check in the private overload.
pub fn add_code_comments_i_code_writer_notification_attr_node_i_attribute_node<N: IAttributeNode + 'static>(
	root: &RootNode,
	code: &mut dyn ICodeWriter,
	parent: &NotificationAttrNode,
	node: Option<&N>,
) {
	let node = match node {
		None => return,
		Some(node) => node,
	};
	if parent.check_comments_level(root, CommentsLevel::USER_ONLY) {
		add_code_comments_i_code_writer_i_attribute_node(code, Some(node));
	}
}

/// Java `node instanceof ICodeNode`: the `ICodeNode` implementors are `NotificationAttrNode` and its
/// subclasses `ClassNode`, `MethodNode`, `FieldNode` (TYPES.tsv). The node is passed as its concrete
/// Rust struct, so the check is on the static type.
fn is_i_code_node<N: 'static>() -> bool {
	let t = TypeId::of::<N>();
	t == TypeId::of::<NotificationAttrNode>()
		|| t == TypeId::of::<ClassNode>()
		|| t == TypeId::of::<MethodNode>()
		|| t == TypeId::of::<FieldNode>()
}

/// Java `private static void addCodeComments(ICodeWriter code, @Nullable IAttributeNode node)`.
fn add_code_comments_i_code_writer_i_attribute_node<N: IAttributeNode + 'static>(
	code: &mut dyn ICodeWriter,
	node: Option<&N>,
) {
	let node = match node {
		None => return,
		Some(node) => node,
	};
	let start_new_line = is_i_code_node::<N>(); // add on same line for instructions
	// Java iterates `getAll` (empty list when absent). The guard is held while writing: the body only
	// touches `code`.
	if let Some(comments) = node.get_all::<CodeComment>(&a_type::CODE_COMMENTS) {
		let guard = comments.get();
		for comment in guard.get_list().iter() {
			add_code_comment(code, comment, start_new_line);
		}
	}
}

/// Java `private static void addCodeComment(ICodeWriter code, CodeComment comment, boolean startNewLine)`.
fn add_code_comment(code: &mut dyn ICodeWriter, comment: &CodeComment, start_new_line: bool) {
	if start_new_line {
		code.start_line();
	} else {
		code.add_char(' ' as u16);
	}
	// Java dereferences style (`style.getStart()`) and comment (`NEW_LINE_PATTERN.split(str)`): a null
	// one throws NullPointerException there.
	let style = comment.get_style().expect("NPE: CodeComment.getStyle() is null");
	let comment_str = comment.get_comment().expect("NPE: CodeComment.getComment() is null");
	add_comment_with_style_i_code_writer_comment_style_string(code, style, &comment_str);
}

/// Java `public static void addJadxNodeComment(ICodeWriter code, NotificationAttrNode node,
/// CommentsLevel level, BiConsumer<ICodeWriter, String> commentFunc)`.
pub fn add_jadx_node_comment(
	root: &RootNode,
	code: &mut dyn ICodeWriter,
	node: &NotificationAttrNode,
	level: CommentsLevel,
	comment_func: &mut dyn FnMut(&mut dyn ICodeWriter, &JStr),
) {
	if node.check_comments_level(root, level) {
		code.start_line();
		add_comment_with_style_i_code_writer_comment_style_bi_consumer(
			code,
			CommentStyle::BLOCK_CONDENSED,
			&mut |comment_code: &mut dyn ICodeWriter, new_line_prefix: &JStr| {
				comment_code
					.add_string(&JStr::from("JADX "))
					.add_string(&JStr::from(level.name()))
					.add_string(&JStr::from(": "));
				comment_func(comment_code, new_line_prefix);
			},
		);
	}
}

/// Java `public static void addJadxComment(ICodeWriter code, CommentsLevel level, String commentStr)`.
pub fn add_jadx_comment(code: &mut dyn ICodeWriter, level: CommentsLevel, comment_str: &JStr) {
	code.start_line();
	let mut sb = JStrBuilder::new();
	sb.append_str("JADX ").append_str(level.name()).append_str(": ").append(comment_str);
	add_comment_with_style_i_code_writer_comment_style_string(code, CommentStyle::BLOCK_CONDENSED, &sb.build());
}

/// Java `private static void addCommentWithStyle(ICodeWriter code, CommentStyle style, String commentStr)`.
fn add_comment_with_style_i_code_writer_comment_style_string(
	code: &mut dyn ICodeWriter,
	style: CommentStyle,
	comment_str: &JStr,
) {
	append_multi_line_string(code, &JStr::from(""), &style.get_start());
	append_multi_line_string(code, &style.get_on_new_line(), comment_str);
	append_multi_line_string(code, &JStr::from(""), &style.get_end());
}

/// Insert comment with function, use second arg as new line prefix
///
/// Java `private static void addCommentWithStyle(ICodeWriter code, CommentStyle style,
/// BiConsumer<ICodeWriter, String> commentFunc)`.
fn add_comment_with_style_i_code_writer_comment_style_bi_consumer(
	code: &mut dyn ICodeWriter,
	style: CommentStyle,
	comment_func: &mut dyn FnMut(&mut dyn ICodeWriter, &JStr),
) {
	append_multi_line_string(code, &JStr::from(""), &style.get_start());
	comment_func(code, &style.get_on_new_line());
	append_multi_line_string(code, &JStr::from(""), &style.get_end());
}

/// Java `private static final Pattern NEW_LINE_PATTERN = Pattern.compile("\\R");` used as
/// `NEW_LINE_PATTERN.split(str)`.
///
/// `\R` is `\u000D\u000A|[\u000A\u000B\u000C\u000D\u0085  ]` (CRLF tried first).
/// `Pattern.split(input)` (limit 0): no match -> `[input]`; otherwise the pieces between matches,
/// with trailing empty strings removed (so `"\n"` yields an empty array). `\R` never matches
/// zero-width, so no leading-empty special case applies.
fn new_line_pattern_split(str: &JStr) -> Vec<JStr> {
	// PORTING.md §32 D5: read through the unit view.
	let units = str.units();
	let len = units.len();
	let mut result: Vec<JStr> = Vec::new();
	let mut index = 0usize;
	let mut i = 0usize;
	let mut matched = false;
	while i < len {
		let c = units.at(i);
		let match_len = if c == 0x000D && i + 1 < len && units.at(i + 1) == 0x000A {
			2
		} else if matches!(c, 0x000A | 0x000B | 0x000C | 0x000D | 0x0085 | 0x2028 | 0x2029) {
			1
		} else {
			0
		};
		if match_len > 0 {
			matched = true;
			result.push(units.slice(index, i).to_jstr());
			i += match_len;
			index = i;
		} else {
			i += 1;
		}
	}
	if !matched {
		return vec![str.clone()];
	}
	result.push(units.slice(index, len).to_jstr());
	// limit == 0: remove trailing empty strings
	while let Some(last) = result.last() {
		if last.is_empty() {
			result.pop();
		} else {
			break;
		}
	}
	result
}

/// Java `private static void appendMultiLineString(ICodeWriter code, String onNewLine, String str)`.
fn append_multi_line_string(code: &mut dyn ICodeWriter, on_new_line: &JStr, str: &JStr) {
	let lines = new_line_pattern_split(str);
	let lines_count = lines.len();
	if lines_count == 0 {
		return;
	}
	code.add_string(&lines[0]);
	for i in 1..lines_count {
		code.start_line_string(on_new_line);
		code.add_string(&lines[i]);
	}
}

/// Java `public static void addClassRenamedComment(ICodeWriter code, ClassNode cls)`.
pub fn add_class_renamed_comment(root: &RootNode, code: &mut dyn ICodeWriter, cls: ClassId) {
	let class_info = ClassNode::get_class_info(root, cls);
	if ClassInfo::has_alias(root, class_info) {
		let orig_name = ClassInfo::get_type(root, class_info).get_object();
		add_renamed_comment(root, code, &root.arenas.classes[cls].notification_attr_node, &orig_name);
	}
}

/// Java `public static void addRenamedComment(ICodeWriter code, NotificationAttrNode node, String origName)`.
pub fn add_renamed_comment(root: &RootNode, code: &mut dyn ICodeWriter, node: &NotificationAttrNode, orig_name: &JStr) {
	add_jadx_node_comment(
		root,
		code,
		node,
		CommentsLevel::INFO,
		&mut |comment_code: &mut dyn ICodeWriter, _new_line_prefix: &JStr| {
			comment_code.add_string(&JStr::from("renamed from: ")).add_string(orig_name);
			let rename_reason_attr = node.get::<RenameReasonAttr>(&a_type::RENAME_REASON);
			if let Some(rename_reason_attr) = rename_reason_attr {
				// Java `add(String)` with a null description appends "null" via the writer's
				// StringBuilder.
				let description = match rename_reason_attr.get().get_description() {
					Some(d) => d.clone(),
					None => JStr::from("null"),
				};
				comment_code.add_string(&JStr::from(", reason: ")).add_string(&description);
			}
		},
	);
}

/// Java `public static void addSourceFileInfo(ICodeWriter code, ClassNode node)`.
pub fn add_source_file_info(root: &RootNode, code: &mut dyn ICodeWriter, node: ClassId) {
	if !root.arenas.classes[node].notification_attr_node.check_comments_level(root, CommentsLevel::INFO) {
		return;
	}
	let source_file_attr = root.arenas.classes[node].get::<SourceFileAttr>(&jadx_attr_type::SOURCE_FILE);
	if let Some(source_file_attr) = source_file_attr {
		let source_file_attr_guard = source_file_attr.get();
		let file_name = source_file_attr_guard.get_file_name();
		let top_cls_name = ClassInfo::get_short_name(
			root,
			ClassNode::get_class_info(root, ClassNode::get_top_parent_class(root, node)),
		);
		// Java `topClsName.contains(fileName)` NPEs on a null fileName (CodeGenUtils.java:164-165).
		let file_name: JStr = file_name
			.expect("NPE: CodeGenUtils.addSourceFileInfo: topClsName.contains(fileName)")
			.clone();
		if top_cls_name.contains(&file_name) {
			// ignore similar name
			return;
		}
		let mut sb = JStrBuilder::new();
		sb.append_str("compiled from: ").append(&file_name);
		add_jadx_comment(code, CommentsLevel::INFO, &sb.build());
	}
}

/// Java `public static void addInputFileInfo(ICodeWriter code, ClassNode cls)`.
pub fn add_input_file_info(root: &RootNode, code: &mut dyn ICodeWriter, cls: ClassId) {
	if root.arenas.classes[cls].notification_attr_node.check_comments_level(root, CommentsLevel::INFO)
		&& ClassNode::get_cls_data(root, cls).is_some()
	{
		let input_file_name = ClassNode::get_cls_data(root, cls)
			.expect("NPE: getClsData()")
			.get()
			.get_input_file_name();
		// JAVA: `inputFileName != null` unreachable — IClassData.getInputFileName() returns non-null
		// (i_class_data.rs); branch shape kept.
		let input_file_name = Some(input_file_name);
		if let Some(input_file_name) = input_file_name {
			let decl_cls = ClassNode::get_declaring_class(root, cls);
			if let Some(decl_cls) = decl_cls {
				if let Some(decl_data) = ClassNode::get_cls_data(root, decl_cls) {
					if input_file_name == decl_data.get().get_input_file_name() {
						// don't add same comment for inner classes
						return;
					}
				}
			}
			let mut sb = JStrBuilder::new();
			sb.append_str("loaded from: ").append(&input_file_name);
			add_jadx_comment(code, CommentsLevel::INFO, &sb.build());
		}
	}
}

/// Java `public static CodeVar getCodeVar(RegisterArg arg)`. Returns `None` where Java returns null
/// (no SSA var).
pub fn get_code_var(cx: &Ctx<'_>, arg: ArgId) -> Option<CodeVarId> {
	let svar = RegisterArg::get_s_var(cx, arg);
	if let Some(svar) = svar {
		return Some(SSAVar::get_code_var(cx, svar));
	}
	None
}
