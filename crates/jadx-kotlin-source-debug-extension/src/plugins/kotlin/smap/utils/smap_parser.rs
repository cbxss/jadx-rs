// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/utils/SMAPParser.kt

use jadx_java::java::exceptions::{self, NO_SUCH_ELEMENT_EXCEPTION};
use jadx_java::java::jstr::{kt_substring_after, kt_substring_before};
use jadx_java::java::lang::Integer;
use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::{JList, JStr, JStrBuilder, JavaThrowable};
use jadx_java::shared::Shared;

use crate::plugins::kotlin::smap::model::smap::{
	FileMapping, SourcePosition, END, FILE_SECTION, KOTLIN_DEBUG_STRATA_NAME, KOTLIN_STRATA_NAME, LINE_SECTION,
	SMAP, STRATA_SECTION,
};

// JAVA: `object SMAPParser` -> module-level free functions (PORTING.md 19c).

pub fn parse_or_null(mapping_info: &JStr) -> Option<SMAP> {
	if !mapping_info.is_empty() {
		// JAVA: the inner `parseStratum(.., KOTLIN_DEBUG_STRATA_NAME, null)` argument is evaluated first.
		let call_sites = parse_stratum(mapping_info, &KOTLIN_DEBUG_STRATA_NAME, None);
		parse_stratum(mapping_info, &KOTLIN_STRATA_NAME, call_sites)
	} else {
		None
	}
}

// JAVA: `private class SMAPTokenizer(..) : Iterator<String>` -> private struct with Kotlin's
// `hasNext()` / `next()`; not a Rust `Iterator`, because the parse loops call `next()` inside the
// `for (line in iterator)` body (written as `while has_next() { next() }`).
struct SMAPTokenizer {
	text: JStr,
	header_string: JStr,
	pos: i32,
	current_line: Option<JStr>,
}

impl SMAPTokenizer {
	fn new(text: JStr, header_string: JStr) -> SMAPTokenizer {
		let mut this = SMAPTokenizer { text, header_string, pos: 0, current_line: None };
		// JAVA: init {}
		this.advance();
		while this.current_line.is_some() && this.current_line.as_ref() != Some(&this.header_string) {
			this.advance();
		}
		if this.current_line.as_ref() == Some(&this.header_string) {
			this.advance();
		}
		this
	}

	fn advance(&mut self) {
		let len = self.text.len_utf16() as i32;
		if self.pos >= len {
			self.current_line = None;
			return;
		}
		let from_pos = self.pos;
		while self.pos < len && self.text.char_at(self.pos) != b'\n' as u16 && self.text.char_at(self.pos) != b'\r' as u16 {
			self.pos += 1;
		}
		self.current_line = Some(self.text.substring(from_pos, self.pos));
		self.pos += 1;
	}

	fn has_next(&self) -> bool {
		self.current_line.is_some()
	}

	#[allow(clippy::should_implement_trait)]
	fn next(&mut self) -> JStr {
		// JAVA: `currentLine ?: throw NoSuchElementException()`
		let Some(res) = self.current_line.clone() else {
			exceptions::throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION));
		};
		self.advance();
		res
	}
}

fn parse_stratum(mapping_info: &JStr, stratum: &JStr, call_sites: Option<SMAP>) -> Option<SMAP> {
	// JAVA: `linkedMapOf<Int, FileMapping>()`
	let mut file_mappings: LinkedHashMap<i32, Shared<FileMapping>> = LinkedHashMap::default();
	let mut header = JStrBuilder::new();
	header.append(&STRATA_SECTION).append_str(" ").append(stratum);
	let mut iterator = SMAPTokenizer::new(mapping_info.clone(), header.build());
	// JSR-045 allows the line section to come before the file section, but we don't generate SMAPs like this.
	if !iterator.has_next() || iterator.next() != *FILE_SECTION {
		return None;
	}

	let plus_prefix = JStr::from("+ ");
	while iterator.has_next() {
		let line = iterator.next();
		if line == *LINE_SECTION {
			break;
		} else if line == *FILE_SECTION || line == *END || line.starts_with(&STRATA_SECTION) {
			return None;
		}

		let index_and_file_internal_name =
			if line.starts_with(&plus_prefix) { line.substring_from(2) } else { line.clone() };
		let file_index = Integer::parse_int(&kt_substring_before(&index_and_file_internal_name, b' ' as u16));
		let file_name = kt_substring_after(&index_and_file_internal_name, b' ' as u16);
		let path = if line.starts_with(&plus_prefix) { iterator.next() } else { file_name.clone() };
		// JAVA: `fileMappings[fileIndex] = FileMapping(fileName, path)` (put keeps an existing key's position)
		file_mappings.insert(file_index, FileMapping::new(file_name, path));
	}

	let colon = JStr::from(":");
	let comma = JStr::from(",");
	while iterator.has_next() {
		let line = iterator.next();
		if line == *LINE_SECTION || line == *FILE_SECTION {
			return None;
		} else if line == *END || line.starts_with(&STRATA_SECTION) {
			break;
		}

		// <source>#<file>,<sourceRange>:<dest>,<destMultiplier>
		let file_separator = line.index_of_char(b'#' as u16);
		if file_separator < 0 {
			return None;
		}
		let dest_separator = line.index_of_from(&colon, file_separator);
		if dest_separator < 0 {
			return None;
		}
		// JAVA: `.let { if (it !in fileSeparator..destSeparator) destSeparator else it }`
		let source_range_separator = {
			let it = line.index_of_char(b',' as u16);
			if !(file_separator <= it && it <= dest_separator) { dest_separator } else { it }
		};
		let dest_multiplier_separator = {
			let it = line.index_of_from(&comma, dest_separator);
			if it < 0 { line.len_utf16() as i32 } else { it }
		};

		let Some(file) = file_mappings
			.get(&Integer::parse_int(&line.substring(file_separator + 1, source_range_separator)))
			.cloned()
		else {
			return None;
		};
		let source = Integer::parse_int(&line.substring(0, file_separator));
		let dest = Integer::parse_int(&line.substring(dest_separator + 1, dest_multiplier_separator));
		let range = if dest_multiplier_separator != line.len_utf16() as i32 {
			// These two fields have a different meaning, but for compatibility we treat them the same. See `SMAPBuilder`.
			Integer::parse_int(&line.substring_from(dest_multiplier_separator + 1))
		} else if source_range_separator != dest_separator {
			Integer::parse_int(&line.substring(source_range_separator + 1, dest_separator))
		} else {
			1
		};
		// Here we assume that each range in `Kotlin` is entirely within at most one range in `KotlinDebug`.
		// JAVA: `callSites?.findRange(dest)?.let { it.mapDestToSource(it.dest) }`; evaluated before the
		// `file` guard is taken (the call's argument, read from a different SMAP).
		let call_site: Option<SourcePosition> = call_sites.as_ref().and_then(|cs| cs.find_range(dest)).map(|it| {
			let it = it.get_ref();
			it.map_dest_to_source(it.get_dest())
		});
		FileMapping::map_new_interval(&file, source, dest, range, call_site);
	}

	// JAVA: `fileMappings.values.toList()` (Kotlin: size 0 -> emptyList(), 1 -> listOf(e), else ArrayList)
	let values: Vec<Shared<FileMapping>> = file_mappings.values().cloned().collect();
	let list = match values.len() {
		0 => JList::empty_list(),
		1 => JList::singleton_list(values.into_iter().next().expect("size 1")),
		_ => JList::from(values),
	};
	Some(SMAP::new(list))
}
