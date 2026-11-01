// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/model/SMAP.kt

use std::cmp::max;
use std::sync::LazyLock;

use jadx_java::java::{JList, JStr};
use jadx_java::shared::{Shared, WeakShared};

use crate::plugins::kotlin::smap::model::source_info::SourceInfo;

/// Kotlin top-level `const val KOTLIN_STRATA_NAME = "Kotlin"`.
pub static KOTLIN_STRATA_NAME: LazyLock<JStr> = LazyLock::new(|| JStr::from("Kotlin"));
/// Kotlin top-level `const val KOTLIN_DEBUG_STRATA_NAME = "KotlinDebug"`.
pub static KOTLIN_DEBUG_STRATA_NAME: LazyLock<JStr> = LazyLock::new(|| JStr::from("KotlinDebug"));

/**
 * Represents SMAP as a structure that is contained in `SourceDebugExtension` attribute of a class.
 * This structure is immutable, we can only query for a result.
 */
// JAVA: `FileMapping` / `RangeMapping` are `Shared` handles: a `RangeMapping` sits both in its
// file's `lineMappings` and in `SMAP.intervals` and its `var range` is mutated through either
// alias; `RangeMapping.parent` is a back-reference to the owning `FileMapping` (resolved question 13).
pub struct SMAP {
	file_mappings: JList<Shared<FileMapping>>,
	// assuming disjoint line mappings (otherwise binary search can't be used anyway)
	intervals: JList<Shared<RangeMapping>>,
}

// JAVA: `companion object { const val ... }` String constants. PORTING.md 19c: a String `const val`
// follows the `static final String` pattern; Rust has no associated statics, so they are
// module-level statics of this file (`SMAP.FILE_SECTION` -> `smap::FILE_SECTION`).
/// Kotlin `const val FILE_SECTION = "*F"`.
pub static FILE_SECTION: LazyLock<JStr> = LazyLock::new(|| JStr::from("*F"));
/// Kotlin `const val LINE_SECTION = "*L"`.
pub static LINE_SECTION: LazyLock<JStr> = LazyLock::new(|| JStr::from("*L"));
/// Kotlin `const val STRATA_SECTION = "*S"`.
pub static STRATA_SECTION: LazyLock<JStr> = LazyLock::new(|| JStr::from("*S"));
/// Kotlin `const val END = "*E"`.
pub static END: LazyLock<JStr> = LazyLock::new(|| JStr::from("*E"));

impl SMAP {
	pub fn new(file_mappings: JList<Shared<FileMapping>>) -> SMAP {
		// JAVA: `fileMappings.flatMap { it.lineMappings }.sortedBy { it.dest }` — eager flatMap into a
		// new list, then a stable sort by `dest` (`dest` is a `val`).
		let mut intervals: Vec<Shared<RangeMapping>> = Vec::new();
		for fm in file_mappings.iter() {
			for m in fm.get_ref().line_mappings.iter() {
				intervals.push(m.clone());
			}
		}
		intervals.sort_by_key(|m| m.get_ref().dest);
		SMAP { file_mappings, intervals: JList::from(intervals) }
	}

	// JAVA: `val fileMappings` -> JVM accessor `getFileMappings()` (PORTING.md 19b).
	pub fn get_file_mappings(&self) -> &JList<Shared<FileMapping>> {
		&self.file_mappings
	}

	pub fn find_range(&self, line_number: i32) -> Option<Shared<RangeMapping>> {
		// JAVA: Kotlin `List.binarySearch(comparison)` (PORTING.md 19k):
		// `low = 0; high = size - 1; while (low <= high) { mid = (low + high) ushr 1; ... }`,
		// miss -> `-(low + 1)`.
		let index: i32 = {
			let mut low: i32 = 0;
			let mut high: i32 = (self.intervals.len() as i32).wrapping_sub(1);
			let mut found: Option<i32> = None;
			while low <= high {
				let mid = (low.wrapping_add(high) as u32 >> 1) as i32;
				let cmp = {
					let it = self.intervals[mid as usize].get_ref();
					if it.contains(line_number) { 0 } else { it.dest.wrapping_sub(line_number) }
				};
				if cmp < 0 {
					low = mid.wrapping_add(1);
				} else if cmp > 0 {
					high = mid.wrapping_sub(1);
				} else {
					found = Some(mid);
					break;
				}
			}
			match found {
				Some(mid) => mid,
				None => low.wrapping_add(1).wrapping_neg(),
			}
		};
		if index < 0 { None } else { Some(self.intervals[index as usize].clone()) }
	}
}

pub struct FileMapping {
	name: JStr,
	path: JStr,
	line_mappings: JList<Shared<RangeMapping>>,
}

impl FileMapping {
	// JAVA: the parser stores each `FileMapping` in a map and calls `mapNewInterval` on it, and every
	// `RangeMapping` points back to it, so it is built as a `Shared` handle.
	pub fn new(name: JStr, path: JStr) -> Shared<FileMapping> {
		Shared::new(FileMapping {
			name,
			path,
			// JAVA: `arrayListOf<RangeMapping>()`
			line_mappings: JList::new(),
		})
	}

	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	pub fn get_path(&self) -> &JStr {
		&self.path
	}

	pub fn get_line_mappings(&self) -> &JList<Shared<RangeMapping>> {
		&self.line_mappings
	}

	pub fn to_source_info(&self) -> SourceInfo {
		// JAVA: `lineMappings.fold(0) { result, mapping -> max(result, mapping.source + mapping.range - 1) }`
		let mut result: i32 = 0;
		for mapping in self.line_mappings.iter() {
			let mapping = mapping.get_ref();
			result = max(result, mapping.source.wrapping_add(mapping.range).wrapping_sub(1));
		}
		SourceInfo::new(Some(self.name.clone()), self.path.clone(), result)
	}

	pub fn map_new_line_number(
		this: &Shared<FileMapping>,
		source: i32,
		current_index: i32,
		call_site: Option<SourcePosition>,
	) -> i32 {
		// Save some space in the SMAP by reusing (or extending if it's the last one) the existing range.
		// TODO some *other* range may already cover `source`; probably too slow to check them all though.
		//   Maybe keep the list ordered by `source` and use binary search to locate the closest range on the left?
		// JAVA: `a?.takeIf { .. } ?: b?.takeIf { .. } ?: mapNewInterval(..)` — each right side is
		// evaluated only when the left one is null.
		let last = this.get_ref().line_mappings.last().cloned();
		let mut mapping =
			last.filter(|it| Self::can_reuse_for(&it.get_ref(), source, current_index, call_site.as_ref()));
		if mapping.is_none() {
			let first = this.get_ref().line_mappings.first().cloned();
			mapping =
				first.filter(|it| Self::can_reuse_for(&it.get_ref(), source, current_index, call_site.as_ref()));
		}
		let mapping = match mapping {
			Some(m) => m,
			None => Self::map_new_interval(this, source, current_index.wrapping_add(1), 1, call_site),
		};
		{
			let mut m = mapping.get();
			m.range = max(m.range, source.wrapping_sub(m.source).wrapping_add(1));
		}
		let m = mapping.get_ref();
		m.map_source_to_dest(source)
	}

	// JAVA: private member extension `fun RangeMapping.canReuseFor(..)` -> private associated fn with
	// the receiver first (PORTING.md 19m); `x in 0 until n` -> `0 <= x && x < n` (19g).
	fn can_reuse_for(
		this: &RangeMapping,
		new_source: i32,
		global_max_dest: i32,
		new_call_site: Option<&SourcePosition>,
	) -> bool {
		this.call_site.as_ref() == new_call_site && {
			let d = new_source.wrapping_sub(this.source);
			let end = this.range.wrapping_add(if this.contains(global_max_dest) { 10 } else { 0 });
			0 <= d && d < end
		}
	}

	// JAVA: Kotlin default argument `callSite: SourcePosition? = null` (no `@JvmOverloads`) -> one fn
	// taking the `Option`. Kotlin member `mapNewInterval` -> associated fn taking the owning handle
	// (`this: &Shared<FileMapping>`), because `RangeMapping.parent` needs `this.downgrade()`; callers
	// write `FileMapping::map_new_interval(&file, ..)`, not `file.get().map_new_interval(..)`.
	pub fn map_new_interval(
		this: &Shared<FileMapping>,
		source: i32,
		dest: i32,
		range: i32,
		call_site: Option<SourcePosition>,
	) -> Shared<RangeMapping> {
		// JAVA: `RangeMapping(.., parent = this).also { lineMappings.add(it) }`
		let it = Shared::new(RangeMapping::new(source, dest, range, call_site, this));
		this.get().line_mappings.add(it.clone());
		it
	}
}

/// Kotlin `data class RangeMapping(val source: Int, val dest: Int, var range: Int,
/// val callSite: SourcePosition?, val parent: FileMapping)`.
// JAVA: `parent` is a back-reference to the `FileMapping` whose `lineMappings` holds this mapping, so
// it is a `WeakShared` (resolved question 13); the owning `SMAP` / parser keeps the file alive while
// mappings are queried. Generated `equals` compares `parent` by identity (`FileMapping` is a plain
// class) -> `ptr_eq`. `hashCode` / `toString` / `copy` are never reached (PORTING.md 19d).
pub struct RangeMapping {
	source: i32,
	dest: i32,
	range: i32,
	call_site: Option<SourcePosition>,
	parent: WeakShared<FileMapping>,
}

impl PartialEq for RangeMapping {
	fn eq(&self, other: &RangeMapping) -> bool {
		self.source == other.source
			&& self.dest == other.dest
			&& self.range == other.range
			&& self.call_site == other.call_site
			&& self.parent.ptr_eq(&other.parent)
	}
}

impl Eq for RangeMapping {}

impl RangeMapping {
	pub fn new(
		source: i32,
		dest: i32,
		range: i32,
		call_site: Option<SourcePosition>,
		parent: &Shared<FileMapping>,
	) -> RangeMapping {
		RangeMapping { source, dest, range, call_site, parent: parent.downgrade() }
	}

	pub fn get_source(&self) -> i32 {
		self.source
	}

	pub fn get_dest(&self) -> i32 {
		self.dest
	}

	pub fn get_range(&self) -> i32 {
		self.range
	}

	// JAVA: `var range` -> `setRange()`.
	pub fn set_range(&mut self, range: i32) {
		self.range = range;
	}

	pub fn get_call_site(&self) -> Option<&SourcePosition> {
		self.call_site.as_ref()
	}

	pub fn get_parent(&self) -> Shared<FileMapping> {
		self.parent.upgrade()
	}

	// JAVA: `operator fun contains(destLine: Int)` (`x in mapping`).
	pub fn contains(&self, dest_line: i32) -> bool {
		self.dest <= dest_line && dest_line < self.dest.wrapping_add(self.range)
	}

	pub fn has_mapping_for_source(&self, source_line: i32) -> bool {
		self.source <= source_line && source_line < self.source.wrapping_add(self.range)
	}

	pub fn map_dest_to_source(&self, dest_line: i32) -> SourcePosition {
		let parent = self.parent.upgrade();
		let parent = parent.get_ref();
		SourcePosition::new(
			self.source.wrapping_add(dest_line.wrapping_sub(self.dest)),
			parent.name.clone(),
			parent.path.clone(),
		)
	}

	pub fn map_source_to_dest(&self, source_line: i32) -> i32 {
		self.dest.wrapping_add(source_line.wrapping_sub(self.source))
	}
}

// JAVA: top-level extension property `val RangeMapping.toRange: IntRange get() = dest until dest + range`
// -> free fn with the receiver first; `IntRange` -> `(start, end_exclusive)` (PORTING.md 19m).
pub fn to_range(this: &RangeMapping) -> (i32, i32) {
	(this.dest, this.dest.wrapping_add(this.range))
}

/// Kotlin `data class SourcePosition(val line: Int, val file: String, val path: String)`.
// JAVA: generated `equals` over (line, file, path) -> derived `PartialEq` / `Eq` (`callSite ==
// newCallSite`). `hashCode` / `toString` / `copy` are never reached (PORTING.md 19d).
#[derive(Clone, PartialEq, Eq)]
pub struct SourcePosition {
	line: i32,
	file: JStr,
	path: JStr,
}

impl SourcePosition {
	pub fn new(line: i32, file: JStr, path: JStr) -> SourcePosition {
		SourcePosition { line, file, path }
	}

	pub fn get_line(&self) -> i32 {
		self.line
	}

	pub fn get_file(&self) -> &JStr {
		&self.file
	}

	pub fn get_path(&self) -> &JStr {
		&self.path
	}
}
