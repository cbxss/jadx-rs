// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/utils/SelectFromDuplicates.java

use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ClassId;
use crate::java::jstr::JStr;
use crate::java::list::JList;

/// Java `public class SelectFromDuplicates` (static utility; no instances).
///
/// Select best class from list of classes with same full name.
/// Current implementation: use class with source file as 'classesN.dex' where N is minimal.

/// Java `process(List<ClassNode> dupClsList)`.
///
/// `ClassNode` is a root-scope arena node addressed by `ClassId`; `getInputFileName()` reads root
/// data, so the function takes `root` first (static method touching root data).
pub fn process(root: &RootNode, dup_cls_list: &JList<ClassId>) -> Option<ClassId> {
	let mut best_cls: Option<ClassId> = None;
	let mut best_cls_index: i32 = -1;
	for &cls_node in dup_cls_list.iter() {
		let mut select_current = false;
		if best_cls.is_none() {
			select_current = true;
		} else {
			let cls_index = get_classes_index(
				<ClassNode as IDexNode>::get_input_file_name(root, cls_node).as_ref(),
			);
			if cls_index != -1 {
				if best_cls_index != -1 {
					// if both are valid, the lower index has precedence
					if cls_index < best_cls_index {
						select_current = true;
					}
				} else {
					// valid dex names have precedence
					select_current = true;
				}
			}
		}
		if select_current {
			best_cls = Some(cls_node);
			best_cls_index = get_classes_index(
				<ClassNode as IDexNode>::get_input_file_name(root, cls_node).as_ref(),
			);
		}
	}
	best_cls
}

/// Get N from classesN.dex
///
/// `source` is `ClassNode.getInputFileName()`, which may be null (`None`).
///
/// @return -1 if source is not valid dex name
fn get_classes_index(source: Option<&JStr>) -> i32 {
	if source.is_some_and(|s| *s == *"classes.dex") {
		return 1;
	}
	// JAVA: try { ... } catch (Exception e) { LOG.debug(...); return -1; }
	// `matcher(null)` throws NullPointerException, caught below.
	let Some(source) = source else {
		tracing::debug!("Failed to parse source classes index");
		return -1;
	};
	// JAVA: CLASSES_DEX_PATTERN.matcher(source).matches() with
	// Pattern "classes([1-9]\\d*)\\.dex" (no java::regex in the shared core: hand-matched, `\d` = ASCII [0-9]).
	let source_units = source.as_utf16();
	let Some(num) = match_classes_dex(&source_units) else {
		return -1;
	};
	// JAVA: num.equals("1")
	if num.len() == 1 && num[0] == b'1' as u16 {
		return -1;
	}
	// JAVA: Integer.parseInt(num); NumberFormatException (overflow) is caught below
	let mut value: i32 = 0;
	for &unit in num {
		let digit = (unit - b'0' as u16) as i32;
		value = match value.checked_mul(10).and_then(|v| v.checked_add(digit)) {
			Some(v) => v,
			None => {
				tracing::debug!("Failed to parse source classes index");
				return -1;
			}
		};
	}
	value
}

/// Full match of `classes([1-9]\d*)\.dex` on UTF-16 units; returns the group 1 units.
fn match_classes_dex(units: &[u16]) -> Option<&[u16]> {
	const PREFIX: &[u8] = b"classes";
	const SUFFIX: &[u8] = b".dex";
	if units.len() < PREFIX.len() + SUFFIX.len() + 1 {
		return None;
	}
	let (head, rest) = units.split_at(PREFIX.len());
	if !eq_ascii(head, PREFIX) {
		return None;
	}
	let (num, tail) = rest.split_at(rest.len() - SUFFIX.len());
	if !eq_ascii(tail, SUFFIX) {
		return None;
	}
	match num.split_first() {
		Some((&first, digits))
			if (b'1' as u16..=b'9' as u16).contains(&first)
				&& digits.iter().all(|&u| (b'0' as u16..=b'9' as u16).contains(&u)) =>
		{
			Some(num)
		}
		_ => None,
	}
}

fn eq_ascii(units: &[u16], ascii: &[u8]) -> bool {
	units.len() == ascii.len() && units.iter().zip(ascii).all(|(&u, &b)| u == b as u16)
}
