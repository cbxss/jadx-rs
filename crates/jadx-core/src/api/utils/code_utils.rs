// Ported from jadx-core/src/main/java/jadx/api/utils/CodeUtils.java

use crate::api::i_code_info::ICodeInfo;
use crate::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_metadata::ICodeMetadata;
use crate::api::metadata::impl_::code_metadata_storage::CodeMetadataStorage;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::MethodId;
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public class CodeUtils`: static helpers only, so every method is a free function.

/// Java `static String getLineForPos(String code, int pos)`.
pub fn get_line_for_pos(code: &JStr, pos: i32) -> JStr {
	let start = get_line_start_for_pos(code, pos);
	let end = get_line_end_for_pos(code, pos);
	code.substring(start, end)
}

/// Java `static int getLineStartForPos(String code, int pos)`.
pub fn get_line_start_for_pos(code: &JStr, pos: i32) -> i32 {
	let start = get_new_line_pos_before(code, pos);
	if start == -1 { 0 } else { start.wrapping_add(1) }
}

/// Java `static int getLineEndForPos(String code, int pos)`.
pub fn get_line_end_for_pos(code: &JStr, pos: i32) -> i32 {
	let end = get_new_line_pos_after(code, pos);
	if end == -1 { code.len_utf16() as i32 } else { end }
}

/// Java `static int getNewLinePosAfter(String code, int startPos)`.
pub fn get_new_line_pos_after(code: &JStr, start_pos: i32) -> i32 {
	let pos = index_of_char_from(code, b'\n' as u16, start_pos);
	if pos != -1 {
		// check for '\r\n'
		let prev = pos.wrapping_sub(1);
		// JAVA: charAt(-1) throws StringIndexOutOfBoundsException; char_at panics the same way
		if code.char_at(prev) == b'\r' as u16 {
			return prev;
		}
	}
	pos
}

/// Java `static int getNewLinePosBefore(String code, int startPos)`.
pub fn get_new_line_pos_before(code: &JStr, start_pos: i32) -> i32 {
	last_index_of_char_from(code, b'\n' as u16, start_pos)
}

/// Java `static int getLineNumForPos(String code, int pos, String newLine)`.
pub fn get_line_num_for_pos(code: &JStr, pos: i32, new_line: &JStr) -> i32 {
	let new_line_len = new_line.len_utf16() as i32;
	let mut line: i32 = 1;
	let mut prev: i32 = 0;
	loop {
		let next = code.index_of_from(new_line, prev);
		if next >= pos {
			return line;
		}
		prev = next.wrapping_add(new_line_len);
		line = line.wrapping_add(1);
	}
}

/// Cut method code (including comments and annotations) from class code.
///
/// Java `static String extractMethodCode(MethodNode mth, ICodeInfo codeInfo)`.
/// Returns method code or empty string if metadata is not available.
/// `MethodNode` is root-scope (`MethodId`), so this takes `root`.
pub fn extract_method_code(root: &RootNode, mth: MethodId, code_info: &dyn ICodeInfo) -> JStr {
	let end = get_method_end(root, mth, code_info);
	if end == -1 {
		return JStr::from("");
	}
	let start = get_method_start(root, mth, code_info);
	if end < start {
		return JStr::from("");
	}
	code_info.get_code_str().substring(start, end)
}

/// Search first empty line before method definition to include comments and annotations.
///
/// Java `private static int getMethodStart(MethodNode mth, ICodeInfo codeInfo)`.
fn get_method_start(root: &RootNode, mth: MethodId, code_info: &dyn ICodeInfo) -> i32 {
	let pos = root.arenas.methods[mth].get_def_position();
	// Java `mth.root()` is the same root.
	let new_line_str: JStr = root.get_args().get_code_new_line_str().clone();
	let empty_line = new_line_str.concat(&new_line_str);
	let empty_line_pos = last_index_of_from(&code_info.get_code_str(), &empty_line, pos);
	if empty_line_pos == -1 { pos } else { empty_line_pos.wrapping_add(empty_line.len_utf16() as i32) }
}

/// Search method end position in provided class code info.
///
/// Java `static int getMethodEnd(MethodNode mth, ICodeInfo codeInfo)`.
/// Returns end pos or -1 if metadata not available.
pub fn get_method_end(root: &RootNode, mth: MethodId, code_info: &dyn ICodeInfo) -> i32 {
	if !code_info.has_metadata() {
		return -1;
	}
	// skip nested nodes DEF/END until first unpaired END annotation (end of this method)
	let start_pos = root.arenas.methods[mth].get_def_position().wrapping_add(1);
	let metadata: Shared<dyn ICodeMetadata> = code_info.get_code_metadata();
	// `searchDown` is generic (`where Self: Sized`); CodeMetadataStorage is the only
	// ICodeMetadata implementor, so dispatch statically on it.
	let storage: Shared<CodeMetadataStorage> = metadata
		.downcast::<CodeMetadataStorage>(metadata_as_any)
		.expect("ClassCastException: ICodeMetadata is not a CodeMetadataStorage");
	// Java anonymous BiFunction with field `int nested = 0;`
	let mut nested: i32 = 0;
	let end: Option<i32> = storage.get().search_down(start_pos, |pos: i32, ann: Shared<dyn ICodeAnnotation>| -> Option<i32> {
		let ann_type = ann.get().get_ann_type();
		match ann_type {
			AnnType::DECLARATION => {
				let decl = ann
					.downcast::<NodeDeclareRef>(|a| a)
					.expect("ClassCastException: annotation is not jadx.api.metadata.annotations.NodeDeclareRef");
				let node_ann_type = decl.get().get_node().get_ann_type();
				match node_ann_type {
					AnnType::CLASS | AnnType::METHOD => {
						nested = nested.wrapping_add(1);
					}
					_ => {}
				}
			}

			AnnType::END => {
				if nested == 0 {
					return Some(pos);
				}
				nested = nested.wrapping_sub(1);
			}
			_ => {}
		}
		None
	});
	match end {
		None => -1,
		Some(end) => end,
	}
}

/// Not a Java member: `Shared::downcast` type-id check; the as_any closure is never called.
fn metadata_as_any<'a>(_: &'a (dyn ICodeMetadata + 'static)) -> &'a dyn std::any::Any {
	unreachable!("Shared::downcast never calls as_any")
}

/// Java `String.indexOf(int ch, int fromIndex)` for a BMP char.
// TODO(guide gap): belongs in crate::java::JStr (`index_of_char_from`); exact JDK semantics.
fn index_of_char_from(s: &JStr, c: u16, from: i32) -> i32 {
	// PORTING.md §32 D5: read through the unit view (no widened copy).
	let units = s.units();
	let start = from.max(0) as usize;
	if start >= units.len() {
		return -1;
	}
	units.slice(start, units.len()).position(c).map_or(-1, |i| (start + i) as i32)
}

/// Java `String.lastIndexOf(int ch, int fromIndex)` for a BMP char.
// TODO(guide gap): belongs in crate::java::JStr (`last_index_of_char_from`); exact JDK semantics.
fn last_index_of_char_from(s: &JStr, c: u16, from: i32) -> i32 {
	// PORTING.md §32 D5: read through the unit view (no widened copy).
	let units = s.units();
	if from < 0 || units.is_empty() {
		return -1;
	}
	let last = (from as usize).min(units.len() - 1);
	units.slice(0, last + 1).rposition(c).map_or(-1, |i| i as i32)
}

/// Java `String.lastIndexOf(String str, int fromIndex)`.
// TODO(guide gap): belongs in crate::java::JStr (`last_index_of_from`); exact JDK semantics.
fn last_index_of_from(s: &JStr, target: &JStr, from: i32) -> i32 {
	// PORTING.md §32 D5: read through the unit view (no widened copy).
	let (h, n) = (s.units(), target.units());
	if n.len() > h.len() || from < 0 {
		return -1;
	}
	let right_most = h.len() - n.len();
	let start = (from as usize).min(right_most);
	(0..=start).rev().find(|&i| h.slice(i, i + n.len()) == n).map_or(-1, |i| i as i32)
}
