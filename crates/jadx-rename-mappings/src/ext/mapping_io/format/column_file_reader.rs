// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/ColumnFileReader.java
//! `ColumnFileReader` (`@ApiStatus.Internal`): the column tokenizer behind every text mapping
//! reader (tiny v1/v2, Enigma, SRG/XSRG, JAM, CSRG/TSRG/TSRG2, Recaf Simple, JOBF, ProGuard).
//!
//! Java's `Reader` is the shared-core `BufferedReader` (the readers receive
//! `&mut BufferedReader<'_>` from `MappingReader`, or own one from `Files.newBufferedReader`).
//! The column buffer is a UTF-16 `char[]` (`Vec<u16>`) grown/compacted exactly like 0.8.0's
//! (`Arrays.copyOf` / `System.arraycopy`), so positions, line numbers and marks behave the same.
//! The private `NO_MATCH` identity sentinel (`new String()`) is the `Read::NoMatch` variant.
//! Overloads are named by OwnershipGen's rule (`nextCol()` → `next_col`, `nextCol(String)` →
//! `next_col_string`, `nextCol(boolean)` → `next_col_boolean`, `reset()` / `reset(int)` →
//! `reset` / `reset_int`).

use jadx_java::java::exceptions::{java_try, throw, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, NUMBER_FORMAT_EXCEPTION};
use jadx_java::java::io::{BufferedReader, Closeable};
use jadx_java::java::lang::Integer;
use jadx_java::java::{JResult, JStr, JavaThrowable};

use crate::ext::mapping_io::format::tiny::tiny2_util;

const LF: u16 = b'\n' as u16;
const CR: u16 = b'\r' as u16;
const BACKSLASH: u16 = b'\\' as u16;

/// Result of the private `read`: `NO_MATCH` (compared by identity in Java) or a column value.
enum Read {
	NoMatch,
	Str(Option<JStr>),
}

pub struct ColumnFileReader<'r, 'i> {
	reader: &'r mut BufferedReader<'i>,
	indentation_char: u16,
	column_separator: u16,
	buffer: Vec<u16>,
	buffer_pos: i32,
	buffer_limit: i32,
	line_number: i32,
	bof: bool,
	eol: bool,
	eof: bool,
	mark_idx: i32,
	marked_buffer_positions: Vec<i32>,
	marked_line_numbers: Vec<i32>,
	marked_bofs: Vec<bool>,
	marked_eols: Vec<bool>,
	marked_eofs: Vec<bool>,
}

impl<'r, 'i> ColumnFileReader<'r, 'i> {
	pub fn new(reader: &'r mut BufferedReader<'i>, indentation_char: u16, column_separator: u16) -> Self {
		debug_assert!(indentation_char != CR);
		debug_assert!(indentation_char != LF);
		debug_assert!(column_separator != CR);
		debug_assert!(column_separator != LF);
		ColumnFileReader {
			reader,
			indentation_char,
			column_separator,
			buffer: vec![0u16; 1 << 14],
			buffer_pos: 0,
			buffer_limit: 0,
			line_number: 1,
			bof: true,
			eol: false,
			eof: false,
			mark_idx: 0,
			marked_buffer_positions: vec![0; 3],
			marked_line_numbers: vec![0; 3],
			marked_bofs: vec![false; 3],
			marked_eols: vec![false; 3],
			marked_eofs: vec![false; 3],
		}
	}

	/// Try to read the next column with the expected content, consuming it on success; the
	/// position is left unchanged on mismatch.
	pub fn next_col_string(&mut self, expected: &JStr) -> JResult<bool> {
		Ok(!matches!(self.read(false, false, true, Some(expected))?, Read::NoMatch))
	}

	/// Read and consume a column without unescaping; `None` at the end of the line.
	pub fn next_col(&mut self) -> JResult<Option<JStr>> {
		self.next_col_boolean(false)
	}

	/// Read and consume a column, optionally unescaping it (`Tiny2Util.unescape`, which unwinds
	/// a `RuntimeException` on a bad escape).
	pub fn next_col_boolean(&mut self, unescape: bool) -> JResult<Option<JStr>> {
		self.read_str(unescape, true, true)
	}

	/// Read a column without consuming it.
	pub fn peek_col(&mut self, unescape: bool) -> JResult<Option<JStr>> {
		self.read_str(unescape, false, true)
	}

	/// Read and consume all remaining columns of the line (separators included).
	pub fn next_cols(&mut self, unescape: bool) -> JResult<Option<JStr>> {
		self.read_str(unescape, true, false)
	}

	/// Read all remaining columns of the line without consuming them.
	pub fn peek_cols(&mut self, unescape: bool) -> JResult<Option<JStr>> {
		self.read_str(unescape, false, false)
	}

	fn read_str(&mut self, unescape: bool, consume: bool, stop_at_next_col: bool) -> JResult<Option<JStr>> {
		match self.read(unescape, consume, stop_at_next_col, None)? {
			Read::Str(s) => Ok(s),
			// NO_MATCH is only returned when `expected` is non-null
			Read::NoMatch => unreachable!("NO_MATCH without expected"),
		}
	}

	fn read(
		&mut self,
		unescape: bool,
		mut consume: bool,
		stop_at_next_col: bool,
		expected: Option<&JStr>,
	) -> JResult<Read> {
		if self.eol {
			return Ok(if expected.is_none() { Read::Str(None) } else { Read::NoMatch });
		}

		let expected_length = match expected {
			Some(e) => e.as_utf16().len() as i32,
			None => -1,
		};

		// Check if the buffer needs to be filled and if we hit EOF while doing so
		if expected_length > 0 && self.buffer_pos + expected_length >= self.buffer_limit {
			if !self.fill_buffer(expected_length, !consume, false)? {
				return Ok(Read::NoMatch);
			}
		}

		let mut end = self.buffer_pos;
		let mut first_escaped: i32 = -1;
		let mut content_chars_read: i32 = 0;
		let mut modified_buffer_pos: i32 = -1;
		let mut read_anything = false;
		let mut filled = true;
		let mut is_column_separator = false;

		let start = loop {
			if end < self.buffer_limit {
				let c = self.buffer[end as usize];
				is_column_separator = c == self.column_separator;
				read_anything = true;

				if let Some(expected) = expected {
					if (content_chars_read < expected_length
						&& c != expected.as_utf16()[content_chars_read as usize])
						|| content_chars_read > expected_length
					{
						return Ok(Read::NoMatch);
					}
				}

				if c == LF || c == CR || (is_column_separator && stop_at_next_col) {
					// stop reading
					modified_buffer_pos = end;

					if !is_column_separator && (consume || expected.is_some()) {
						self.eol = true;
					}

					break self.buffer_pos;
				}

				if unescape && c == BACKSLASH && first_escaped < 0 {
					first_escaped = self.buffer_pos;
				}

				content_chars_read += 1;
				end += 1;
			} else {
				// buffer drained, refill
				let old_start = self.buffer_pos;
				filled = self.fill_buffer(end - self.buffer_pos + 1, !consume, consume)?;
				let pos_shift = self.buffer_pos - old_start;
				debug_assert!(pos_shift <= 0);
				end += pos_shift;
				if first_escaped >= 0 {
					first_escaped += pos_shift;
				}

				if !filled {
					break self.buffer_pos;
				}
			}
		};

		let ret: Option<JStr>;

		if let Some(expected) = expected {
			consume = true;
			ret = Some(expected.clone());
		} else {
			let content_length = end - start;
			let content = start as usize..(start + content_length) as usize;

			if content_length == 0 {
				ret = if read_anything { Some(JStr::from("")) } else { None };
			} else if first_escaped >= 0 {
				ret = Some(tiny2_util::unescape(&JStr::from_utf16(&self.buffer[content])));
			} else {
				ret = Some(JStr::from_utf16(&self.buffer[content]));
			}
		}

		if consume {
			if read_anything {
				self.bof = false;
			}

			if modified_buffer_pos != -1 {
				self.buffer_pos = modified_buffer_pos;

				// skip the column separator
				if is_column_separator && self.fill_buffer(1, false, false)? {
					self.buffer_pos += 1;
				}
			}

			if !filled {
				self.eol = true;
				self.eof = true;
			}

			if self.eol && !self.eof {
				// manually check for EOF
				let chars_to_read = if self.buffer[self.buffer_pos as usize] == CR { 2 } else { 1 };

				if end >= self.buffer_limit - chars_to_read {
					self.fill_buffer(chars_to_read, false, true)?;
				}
			}
		}

		Ok(Read::Str(ret))
	}

	/// Read and consume a column and convert it to an integer; -1 at the end of the line.
	/// A non-number → `IOException("invalid number in line <n>: <col>")`.
	pub fn next_int_col(&mut self) -> JResult<i32> {
		let str = match self.next_col_boolean(false)? {
			Some(s) => s,
			None => return Ok(-1),
		};

		match java_try(|| Ok(Integer::parse_int(&str))) {
			Ok(v) => Ok(v),
			Err(e) if e.is_instance_of(&NUMBER_FORMAT_EXCEPTION) => Err(JavaThrowable::new(
				&IO_EXCEPTION,
				format!("invalid number in line {}: {}", self.line_number, str),
			)),
			Err(e) => e.rethrow(),
		}
	}

	/// Advance to the next line with exactly `indent` leading indentation chars (indent 0 also
	/// skips empty lines); false (stopping at that line) otherwise or at EOF.
	pub fn next_line(&mut self, indent: i32) -> JResult<bool> {
		loop {
			if self.buffer_pos < self.buffer_limit {
				let c = self.buffer[self.buffer_pos as usize];

				if c == LF {
					if indent == 0 {
						// skip empty lines if indent is 0
						if !self.fill_buffer(2, false, true)? {
							return Ok(false);
						}

						let next = self.buffer[(self.buffer_pos + 1) as usize];

						if next == LF || next == CR {
							// nothing on the next line
							self.buffer_pos += 1;
							self.line_number += 1;
							self.bof = false;
							continue;
						}
					}

					break;
				} else {
					self.buffer_pos += 1;
					self.bof = false;
				}
			} else if !self.fill_buffer(1, false, true)? {
				return Ok(false);
			}
		}

		if !self.fill_buffer(indent + 1, false, true)? {
			return Ok(false);
		}

		for i in 1..=indent {
			if self.buffer[(self.buffer_pos + i) as usize] != self.indentation_char {
				return Ok(false);
			}
		}

		self.buffer_pos += indent + 1;
		self.line_number += 1;
		self.bof = false;
		self.eol = false;

		Ok(true)
	}

	pub fn has_extra_indents(&mut self) -> JResult<bool> {
		Ok(self.fill_buffer(1, false, false)? && self.buffer[self.buffer_pos as usize] == self.indentation_char)
	}

	pub fn get_line_number(&self) -> i32 {
		self.line_number
	}

	/// Whether EOL has been encountered in the current line.
	pub fn is_at_eol(&self) -> bool {
		self.eol
	}

	/// Whether the reader is still at the start of the file.
	pub fn is_at_bof(&self) -> bool {
		self.bof
	}

	/// Whether EOF has been encountered.
	pub fn is_at_eof(&self) -> bool {
		self.eof
	}

	/// Marks the present position; returns the 1-based index of the mark.
	pub fn mark(&mut self) -> i32 {
		if self.mark_idx == 0 && self.buffer_pos > 0 {
			// save memory
			let available = self.buffer_limit - self.buffer_pos;
			self.buffer.copy_within(self.buffer_pos as usize..self.buffer_limit as usize, 0);
			self.buffer_pos = 0;
			self.buffer_limit = available;
		}

		if self.mark_idx as usize == self.marked_buffer_positions.len() {
			let new_len = self.marked_buffer_positions.len() * 2;
			self.marked_buffer_positions.resize(new_len, 0);
			self.marked_line_numbers.resize(new_len, 0);
			self.marked_bofs.resize(new_len, false);
			self.marked_eols.resize(new_len, false);
			self.marked_eofs.resize(new_len, false);
		}

		let idx = self.mark_idx as usize;
		self.marked_buffer_positions[idx] = self.buffer_pos;
		self.marked_line_numbers[idx] = self.line_number;
		self.marked_bofs[idx] = self.bof;
		self.marked_eols[idx] = self.eol;
		self.marked_eofs[idx] = self.eof;

		self.mark_idx += 1;
		self.mark_idx
	}

	/// Discard the last mark (unwinds `IllegalStateException` "no mark to discard" without one).
	pub fn discard_mark(&mut self) {
		self.discard_mark_int(self.mark_idx);
	}

	fn discard_mark_int(&mut self, index: i32) {
		if self.mark_idx == 0 {
			throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "no mark to discard"));
		}
		if index < 1 || index > self.mark_idx {
			throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "index out of bounds"));
		}

		let mut i = self.mark_idx;
		while i >= index {
			self.marked_buffer_positions[(i - 1) as usize] = 0;
			self.marked_line_numbers[(i - 1) as usize] = 0;
			i -= 1;
		}

		self.mark_idx = index - 1;
	}

	/// Reset to the last mark; returns its index.
	pub fn reset(&mut self) -> i32 {
		self.reset_int(self.mark_idx);
		self.mark_idx
	}

	/// Reset to the mark with the given index (negative: relative to the last one; 0 resets
	/// to the first mark and discards all marks).
	pub fn reset_int(&mut self, mut index_to_reset_to: i32) {
		if self.mark_idx == 0 {
			throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "no mark to reset to"));
		}
		if index_to_reset_to < -self.mark_idx || index_to_reset_to > self.mark_idx {
			throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "index out of bounds"));
		}

		if index_to_reset_to < 0 {
			index_to_reset_to += self.mark_idx;
		}

		let array_idx = if index_to_reset_to == 0 { index_to_reset_to } else { index_to_reset_to - 1 } as usize;

		self.buffer_pos = self.marked_buffer_positions[array_idx];
		self.line_number = self.marked_line_numbers[array_idx];
		self.bof = self.marked_bofs[array_idx];
		self.eol = self.marked_eols[array_idx];
		self.eof = self.marked_eofs[array_idx];

		if index_to_reset_to == 0 {
			self.discard_mark_int(1);
		}

		self.mark_idx = index_to_reset_to;
	}

	fn fill_buffer(&mut self, count: i32, prevent_compaction: bool, mark_eof: bool) -> JResult<bool> {
		let available = self.buffer_limit - self.buffer_pos;
		let req = count - available;
		if req <= 0 {
			return Ok(true);
		}

		let len = self.buffer.len() as i32;
		if self.buffer_pos + count > len {
			// not enough remaining buffer space
			if self.mark_idx > 0 || prevent_compaction {
				// can't compact -> grow
				self.buffer.resize((self.buffer_pos + count).max(len * 2) as usize, 0);
			} else {
				// compact and grow as needed
				let (pos, avail) = (self.buffer_pos as usize, available as usize);
				if count > len {
					// too small, reallocate buffer
					let mut new_buffer = vec![0u16; count.max(len * 2) as usize];
					new_buffer[..avail].copy_from_slice(&self.buffer[pos..pos + avail]);
					self.buffer = new_buffer;
				} else {
					// large enough, compact
					self.buffer.copy_within(pos..pos + avail, 0);
				}

				self.buffer_pos = 0;
				self.buffer_limit = available;
			}
		}

		let req_limit = self.buffer_limit + req;

		loop {
			let off = self.buffer_limit;
			let n = self.buffer.len() as i32 - off;
			let read = self.reader.read_char_arr_int_int(&mut self.buffer, off, n)?;

			if read < 0 {
				if mark_eof {
					self.eol = true;
					self.eof = true;
				}

				return Ok(false);
			}

			self.buffer_limit += read;

			if self.buffer_limit >= req_limit {
				break;
			}
		}

		Ok(true)
	}
}

impl Closeable for ColumnFileReader<'_, '_> {
	fn close(&mut self) -> JResult<()> {
		self.reader.close()
	}
}

#[cfg(test)]
mod tests {
	//! Fixture traces: each case drives a `ColumnFileReader` with a sequence of calls and
	//! records `<op> -> <result> | <line>[ eol][ bof][ eof]` after each. The expected texts were
	//! produced by the real mapping-io 0.8.0 `ColumnFileReader` over a `StringReader` (Java
	//! driver of the same op language; exceptions printed as `EX <class>: <message>`).
	//! Input markers: `<LF> <CR> <TAB>`, `<BIG>` = 20000 `x`, `<X:n>` = n `x`.
	use super::*;
	use jadx_java::java::exceptions::java_try;

	fn esc(s: &Option<JStr>) -> String {
		let Some(s) = s else { return "null".to_string() };
		let mut b = String::from("\"");
		for c in s.to_string().chars() {
			match c {
				'\n' => b.push_str("\\n"),
				'\r' => b.push_str("\\r"),
				'\t' => b.push_str("\\t"),
				'\\' => b.push_str("\\\\"),
				'\0' => b.push_str("\\0"),
				c => b.push(c),
			}
		}
		b.push('"');
		b
	}

	fn expand(input: &str) -> String {
		let mut s = input
			.replace("<LF>", "\n")
			.replace("<CR>", "\r")
			.replace("<TAB>", "\t")
			.replace("<BIG>", &"x".repeat(20000));
		while let Some(i) = s.find("<X:") {
			let j = i + s[i..].find('>').unwrap();
			let n: usize = s[i + 3..j].parse().unwrap();
			s.replace_range(i..=j, &"x".repeat(n));
		}
		s
	}

	fn len(s: Option<JStr>) -> String {
		s.map_or("null".to_string(), |s| s.as_utf16().len().to_string())
	}

	fn run(ind: u16, sep: u16, ops: &str, input: &str) -> String {
		let mut br = BufferedReader::from_jstr(&JStr::from(expand(input)));
		let mut r = ColumnFileReader::new(&mut br, ind, sep);
		let mut out = String::new();
		for op in ops.split(' ') {
			let res = java_try(|| {
				Ok(match op {
					"col" => esc(&r.next_col()?),
					"colU" => esc(&r.next_col_boolean(true)?),
					"cols" => esc(&r.next_cols(false)?),
					"colsU" => esc(&r.next_cols(true)?),
					"peek" => esc(&r.peek_col(false)?),
					"peekU" => esc(&r.peek_col(true)?),
					"peeks" => esc(&r.peek_cols(false)?),
					"int" => r.next_int_col()?.to_string(),
					"extra" => r.has_extra_indents()?.to_string(),
					"mark" => r.mark().to_string(),
					"discard" => {
						r.discard_mark();
						"ok".to_string()
					}
					"reset" => r.reset().to_string(),
					"len" => len(r.next_col()?),
					"lens" => len(r.next_cols(false)?),
					_ if op.starts_with("exp:") => r.next_col_string(&JStr::from(&op[4..]))?.to_string(),
					_ if op.starts_with("line:") => r.next_line(op[5..].parse().unwrap())?.to_string(),
					_ if op.starts_with("reset:") => {
						r.reset_int(op[6..].parse().unwrap());
						"ok".to_string()
					}
					_ => panic!("unknown op {op}"),
				})
			});
			let res = match res {
				Ok(s) => s,
				Err(e) => format!("EX {}: {}", e.class.name, e.get_message().map_or("null".to_string(), |m| m.to_string())),
			};
			out.push_str(&format!(
				"{op} -> {res} | {}{}{}{}\n",
				r.get_line_number(),
				if r.is_at_eol() { " eol" } else { "" },
				if r.is_at_bof() { " bof" } else { "" },
				if r.is_at_eof() { " eof" } else { "" },
			));
		}
		out
	}

	fn check(ind: u16, sep: u16, ops: &str, input: &str, expected: &str) {
		assert_eq!(run(ind, sep, ops, input), expected);
	}

	#[test]
	fn trace_big() {
		check(9, 9, "len col line:0 col col", r#"<BIG><TAB>y<LF>z"#, r#"len -> 20000 | 1
col -> "y" | 1 eol
line:0 -> true | 2
col -> "z" | 2 eol eof
col -> null | 2 eol eof
"#);
	}

	#[test]
	fn trace_bigcols() {
		check(9, 9, "mark lens line:0 col reset lens col", r#"<BIG><TAB>y<LF>z"#, r#"mark -> 1 | 1 bof
lens -> 20002 | 1 eol
line:0 -> true | 2
col -> "z" | 2 eol eof
reset -> 1 | 1 bof
lens -> 20002 | 1 eol
col -> null | 1 eol
"#);
	}

	#[test]
	fn trace_bnd1() {
		check(9, 9, "len line:0 col col", r#"<X:16383><CR><LF>a<TAB>b"#, r#"len -> 16383 | 1 eol
line:0 -> true | 2
col -> "a" | 2
col -> "b" | 2 eol eof
"#);
	}

	#[test]
	fn trace_bnd2() {
		check(9, 9, "len mark exp:abcdef col reset exp:abcdeg exp:abcdef col col", r#"<X:16380><TAB>abcdef<TAB>g"#, r#"len -> 16380 | 1
mark -> 1 | 1
exp:abcdef -> true | 1
col -> "g" | 1 eol eof
reset -> 1 | 1
exp:abcdeg -> false | 1
exp:abcdef -> true | 1
col -> "g" | 1 eol eof
col -> null | 1 eol eof
"#);
	}

	#[test]
	fn trace_bnd3() {
		check(9, 9, "len colU line:0 col", r#"<X:16382><TAB>a\tb<LF>c"#, r#"len -> 16382 | 1
colU -> "a\tb" | 1 eol
line:0 -> true | 2
col -> "c" | 2 eol eof
"#);
	}

	#[test]
	fn trace_bnd4() {
		check(9, 9, "line:0 len line:0 peek col", r#"<LF><X:16384><LF><LF>z"#, r#"line:0 -> true | 2
len -> 16384 | 2 eol
line:0 -> true | 4
peek -> "z" | 4
col -> "z" | 4 eol eof
"#);
	}

	#[test]
	fn trace_bnd5() {
		check(9, 9, "len line:1 extra col", r#"<X:16383><LF><TAB><TAB>w"#, r#"len -> 16383 | 1 eol
line:1 -> true | 2
extra -> true | 2
col -> "" | 2
"#);
	}

	#[test]
	fn trace_crlf() {
		check(9, 9, "col col col line:0 col col line:0 col line:0 col", r#"a<TAB>b<CR><LF><CR><LF><LF>c<TAB>d<CR><LF>"#, r#"col -> "a" | 1
col -> "b" | 1 eol
col -> null | 1 eol
line:0 -> true | 4
col -> "c" | 4
col -> "d" | 4 eol
line:0 -> false | 4 eol eof
col -> null | 4 eol eof
line:0 -> false | 4 eol eof
col -> null | 4 eol eof
"#);
	}

	#[test]
	fn trace_crmid() {
		check(9, 9, "col col col line:0 col", r#"a<CR>b<TAB>c<LF>d"#, r#"col -> "a" | 1 eol
col -> null | 1 eol
col -> null | 1 eol
line:0 -> true | 2
col -> "d" | 2 eol eof
"#);
	}

	#[test]
	fn trace_empty() {
		check(9, 9, "col cols line:0 col int extra mark reset", r#""#, r#"col -> null | 1 eol bof eof
cols -> null | 1 eol bof eof
line:0 -> false | 1 eol bof eof
col -> null | 1 eol bof eof
int -> -1 | 1 eol bof eof
extra -> false | 1 eol bof eof
mark -> 1 | 1 eol bof eof
reset -> 1 | 1 eol bof eof
"#);
	}

	#[test]
	fn trace_emptycols() {
		check(9, 9, "col col col col col line:0 line:0", r#"<TAB><TAB>x<TAB><LF>"#, r#"col -> "" | 1
col -> "" | 1
col -> "x" | 1
col -> "" | 1 eol
col -> null | 1 eol
line:0 -> false | 1 eol eof
line:0 -> false | 1 eol eof
"#);
	}

	#[test]
	fn trace_enigma() {
		check(9, 32, "exp:CLASS col col line:1 exp:FIELD col col col line:1 exp:METHOD col col col line:2 exp:ARG int col line:1 exp:COMMENT cols line:0 line:0", r#"CLASS a b<LF><TAB>FIELD c d I<LF><TAB>METHOD e f (I)V<LF><TAB><TAB>ARG 1 x<LF><TAB>COMMENT hello  world<LF>"#, r#"exp:CLASS -> true | 1
col -> "a" | 1
col -> "b" | 1 eol
line:1 -> true | 2
exp:FIELD -> true | 2
col -> "c" | 2
col -> "d" | 2
col -> "I" | 2 eol
line:1 -> true | 3
exp:METHOD -> true | 3
col -> "e" | 3
col -> "f" | 3
col -> "(I)V" | 3 eol
line:2 -> true | 4
exp:ARG -> true | 4
int -> 1 | 4
col -> "x" | 4 eol
line:1 -> true | 5
exp:COMMENT -> true | 5
cols -> "hello  world" | 5 eol
line:0 -> false | 5 eol eof
line:0 -> false | 5 eol eof
"#);
	}

	#[test]
	fn trace_escapes() {
		check(9, 9, "colU colU col colU line:0 colU line:0 colsU line:0 colU", r#"a\tb<TAB>c\\d<TAB>raw\n<TAB>bad\x<LF>end\<LF>x\0y<TAB>z\r<LF>q\"#, r#"colU -> "a\tb" | 1
colU -> "c\\d" | 1
col -> "raw\\n" | 1
colU -> EX java.lang.RuntimeException: invalid escape character: \x | 1 eol
line:0 -> true | 2
colU -> EX java.lang.RuntimeException: incomplete escape sequence at the end | 2 eol
line:0 -> true | 3
colsU -> "x\0y\tz\r" | 3 eol
line:0 -> true | 4
colU -> EX java.lang.RuntimeException: incomplete escape sequence at the end | 4 eol eof
"#);
	}

	#[test]
	fn trace_expect() {
		check(9, 9, "exp:abd exp:abc exp:abc exp:abc col exp:abc exp:ab col line:0 exp:q exp:q exp:", r#"abc<TAB>abcd<TAB>ab<LF>q"#, r#"exp:abd -> false | 1 bof
exp:abc -> true | 1
exp:abc -> false | 1
exp:abc -> false | 1
col -> "abcd" | 1
exp:abc -> false | 1
exp:ab -> true | 1 eol
col -> null | 1 eol
line:0 -> true | 2
exp:q -> true | 2 eol eof
exp:q -> false | 2 eol eof
exp: -> false | 2 eol eof
"#);
	}

	#[test]
	fn trace_indents() {
		check(9, 9, "col line:1 col line:1 extra col line:2 line:0 col", r#"a<LF>  b<LF><TAB><TAB>c<LF><TAB>d"#, r#"col -> "a" | 1 eol
line:1 -> false | 1 eol
col -> null | 1 eol
line:1 -> false | 1 eol
extra -> false | 1 eol
col -> null | 1 eol
line:2 -> false | 1 eol
line:0 -> true | 2
col -> "  b" | 2 eol
"#);
	}

	#[test]
	fn trace_ints() {
		check(9, 9, "int int int int int int line:0 int", r#"12<TAB>x1<TAB><TAB>-5<TAB>99999999999<LF> 3"#, r#"int -> 12 | 1
int -> EX java.io.IOException: invalid number in line 1: x1 | 1
int -> EX java.io.IOException: invalid number in line 1:  | 1
int -> -5 | 1
int -> EX java.io.IOException: invalid number in line 1: 99999999999 | 1 eol
int -> -1 | 1 eol
line:0 -> true | 2
int -> EX java.io.IOException: invalid number in line 2:  3 | 2 eol eof
"#);
	}

	#[test]
	fn trace_leading() {
		check(9, 9, "line:0 col line:0 col line:1 col line:0 col", r#"<LF><LF>a<LF><LF><TAB>b<LF><TAB><TAB>c"#, r#"line:0 -> true | 3
col -> "a" | 3 eol
line:0 -> true | 5
col -> "" | 5
line:1 -> true | 6
col -> "" | 6
line:0 -> false | 6 eol eof
col -> null | 6 eol eof
"#);
	}

	#[test]
	fn trace_marks() {
		check(9, 9, "discard reset mark col line:0 mark col reset col reset:0 col line:0 discard reset mark mark mark mark col reset:-1 col reset:-3 col reset:5 discard discard col", r#"a<TAB>b<LF>c<TAB>d<LF>e<TAB>f"#, r#"discard -> EX java.lang.IllegalStateException: no mark to discard | 1 bof
reset -> EX java.lang.IllegalStateException: no mark to reset to | 1 bof
mark -> 1 | 1 bof
col -> "a" | 1
line:0 -> true | 2
mark -> 2 | 2
col -> "c" | 2
reset -> 2 | 2
col -> "c" | 2
reset:0 -> ok | 1 bof
col -> "a" | 1
line:0 -> true | 2
discard -> EX java.lang.IllegalStateException: no mark to discard | 2
reset -> EX java.lang.IllegalStateException: no mark to reset to | 2
mark -> 1 | 2
mark -> 2 | 2
mark -> 3 | 2
mark -> 4 | 2
col -> "c" | 2
reset:-1 -> ok | 2
col -> "c" | 2
reset:-3 -> ok | 2
col -> "c" | 2
reset:5 -> EX java.lang.IllegalStateException: no mark to reset to | 2
discard -> EX java.lang.IllegalStateException: no mark to discard | 2
discard -> EX java.lang.IllegalStateException: no mark to discard | 2
col -> "d" | 2 eol
"#);
	}

	#[test]
	fn trace_peek() {
		check(9, 9, "peek peekU peeks col peeks cols col line:0 peek col col peek", r#"foo<TAB>bar baz<TAB>q<LF>x"#, r#"peek -> "foo" | 1 bof
peekU -> "foo" | 1 bof
peeks -> "foo\tbar baz\tq" | 1 bof
col -> "foo" | 1
peeks -> "bar baz\tq" | 1
cols -> "bar baz\tq" | 1 eol
col -> null | 1 eol
line:0 -> true | 2
peek -> "x" | 2
col -> "x" | 2 eol eof
col -> null | 2 eol eof
peek -> null | 2 eol eof
"#);
	}

	#[test]
	fn trace_tiny2() {
		check(9, 9, "exp:tiny exp:2 int int col col col line:0 exp:c col col line:1 extra exp:m col col col line:2 exp:p int col col col line:2 line:1 line:0 exp:c col col col line:0 col", r#"tiny<TAB>2<TAB>0<TAB>official<TAB>named<LF>c<TAB>a<TAB>Foo<LF><TAB>m<TAB>(I)V<TAB>a<TAB>run<LF><TAB><TAB>p<TAB>1<TAB><TAB>x<LF>c<TAB>b<TAB>Bar"#, r#"exp:tiny -> true | 1
exp:2 -> true | 1
int -> 0 | 1
int -> EX java.io.IOException: invalid number in line 1: official | 1
col -> "named" | 1 eol
col -> null | 1 eol
col -> null | 1 eol
line:0 -> true | 2
exp:c -> true | 2
col -> "a" | 2
col -> "Foo" | 2 eol
line:1 -> true | 3
extra -> false | 3
exp:m -> true | 3
col -> "(I)V" | 3
col -> "a" | 3
col -> "run" | 3 eol
line:2 -> true | 4
exp:p -> true | 4
int -> 1 | 4
col -> "" | 4
col -> "x" | 4 eol
col -> null | 4 eol
line:2 -> false | 4 eol
line:1 -> false | 4 eol
line:0 -> true | 5
exp:c -> true | 5
col -> "b" | 5
col -> "Bar" | 5 eol eof
col -> null | 5 eol eof
line:0 -> false | 5 eol eof
col -> null | 5 eol eof
"#);
	}

	#[test]
	fn trace_trailtab() {
		check(9, 9, "col col col line:0 col col", r#"a<TAB><LF>b<TAB>"#, r#"col -> "a" | 1
col -> "" | 1 eol
col -> null | 1 eol
line:0 -> true | 2
col -> "b" | 2
col -> null | 2 eol eof
"#);
	}

}
