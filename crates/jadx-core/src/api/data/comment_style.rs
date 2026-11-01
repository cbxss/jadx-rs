// Ported from jadx-core/src/main/java/jadx/api/data/CommentStyle.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum CommentStyle`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum CommentStyle {
	LINE,
	BLOCK,
	BLOCK_CONDENSED,
	JAVADOC,
	JAVADOC_CONDENSED,
}

impl CommentStyle {
	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			CommentStyle::LINE => "LINE",
			CommentStyle::BLOCK => "BLOCK",
			CommentStyle::BLOCK_CONDENSED => "BLOCK_CONDENSED",
			CommentStyle::JAVADOC => "JAVADOC",
			CommentStyle::JAVADOC_CONDENSED => "JAVADOC_CONDENSED",
		}
	}

	/// Constructor argument `start` (OWNERSHIP.tsv field `start: JStr`), stored as a per-variant
	/// constant instead of a field; `get_start` wraps it in a `JStr`.
	fn start_str(self) -> &'static str {
		match self {
			CommentStyle::LINE => "// ",
			CommentStyle::BLOCK => "/*\n * ",
			CommentStyle::BLOCK_CONDENSED => "/* ",
			CommentStyle::JAVADOC => "/**\n * ",
			CommentStyle::JAVADOC_CONDENSED => "/** ",
		}
	}

	/// Constructor argument `onNewLine` (OWNERSHIP.tsv field `onNewLine: JStr`), stored as a
	/// per-variant constant instead of a field; `get_on_new_line` wraps it in a `JStr`.
	fn on_new_line_str(self) -> &'static str {
		match self {
			CommentStyle::LINE => "// ",
			CommentStyle::BLOCK => " * ",
			CommentStyle::BLOCK_CONDENSED => " * ",
			CommentStyle::JAVADOC => " * ",
			CommentStyle::JAVADOC_CONDENSED => " * ",
		}
	}

	/// Constructor argument `end` (OWNERSHIP.tsv field `end: JStr`), stored as a per-variant
	/// constant instead of a field; `get_end` wraps it in a `JStr`.
	fn end_str(self) -> &'static str {
		match self {
			CommentStyle::LINE => "",
			CommentStyle::BLOCK => "\n */",
			CommentStyle::BLOCK_CONDENSED => " */",
			CommentStyle::JAVADOC => "\n */",
			CommentStyle::JAVADOC_CONDENSED => " */",
		}
	}

	/// Java `public String getStart()`.
	pub fn get_start(self) -> JStr {
		JStr::from(self.start_str())
	}

	/// Java `public String getOnNewLine()`.
	pub fn get_on_new_line(self) -> JStr {
		JStr::from(self.on_new_line_str())
	}

	/// Java `public String getEnd()`.
	pub fn get_end(self) -> JStr {
		JStr::from(self.end_str())
	}

	/// Java `Enum.toString()` (not overridden in CommentStyle, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java implicit `public static CommentStyle valueOf(String name)` (case-sensitive match on
	/// the constant names). Java throws `IllegalArgumentException` for an unknown name; this
	/// returns `None` instead, which is the shape the Gson enum adapter (`null` for unknown) needs.
	pub fn value_of(name: &JStr) -> Option<CommentStyle> {
		<CommentStyle as JavaEnum>::VALUES
			.iter()
			.copied()
			.find(|e| *name == *e.name())
	}
}

crate::java_to_string_no_cx!(CommentStyle);

impl JavaEnum for CommentStyle {
	/// Java `CommentStyle.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		CommentStyle::LINE,
		CommentStyle::BLOCK,
		CommentStyle::BLOCK_CONDENSED,
		CommentStyle::JAVADOC,
		CommentStyle::JAVADOC_CONDENSED,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}
