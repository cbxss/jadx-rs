//! `java.util.Properties` (PORTING.md v2.3 "External libraries"): the subset jadx calls
//! (`new`, `load(InputStream)`, `getProperty(key)`, `getProperty(key, default)`, `setProperty`).
//! `load` is a port of JDK 17+ `Properties.load0` / `LineReader.readLine` / `loadConvert`
//! (bytes decoded as ISO-8859-1, `#`/`!` comments, `=`/`:`/whitespace separators, `\` line
//! continuations, `\uXXXX` and `\t \r \n \f` escapes). Re-exported as `java::util::Properties`.
//! Hand-written shared core.

use super::exceptions::{throw, JResult, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION};
use super::io::InputStream;
use super::jstr::JStr;
use super::util::HashMap;

/// `java.util.Properties` (a `Hashtable<Object, Object>` holding only strings here). No
/// `defaults` table: jadx never constructs one.
#[derive(Debug, Clone, Default)]
pub struct Properties {
	map: HashMap<JStr, JStr>,
}

impl Properties {
	/// `new Properties()`.
	pub fn new() -> Properties {
		Properties { map: HashMap::new() }
	}

	/// `getProperty(String key)`: `null` when absent.
	pub fn get_property(&self, key: &JStr) -> Option<JStr> {
		self.map.get(key).cloned()
	}

	/// `getProperty(String key, String defaultValue)`.
	pub fn get_property_or(&self, key: &JStr, default_value: &JStr) -> JStr {
		match self.get_property(key) {
			Some(v) => v,
			None => default_value.clone(),
		}
	}

	/// `setProperty(String key, String value)`: returns the previous value.
	pub fn set_property(&mut self, key: JStr, value: JStr) -> Option<JStr> {
		self.map.insert(key, value)
	}

	/// `size()`.
	pub fn size(&self) -> i32 {
		self.map.len() as i32
	}

	/// `load(InputStream inStream) throws IOException`. A malformed `\uxxxx` escape throws an
	/// (unchecked) `IllegalArgumentException("Malformed \\uxxxx encoding.")` as in Java.
	pub fn load(&mut self, in_stream: &mut dyn InputStream) -> JResult<()> {
		let mut lr = LineReader::new(in_stream);
		self.load0(&mut lr)
	}

	fn load0(&mut self, lr: &mut LineReader<'_>) -> JResult<()> {
		loop {
			let limit = lr.read_line()?;
			if limit < 0 {
				break;
			}
			let limit = limit as usize;
			let line_buf = &lr.line_buf;
			let mut key_len = 0usize;
			let mut value_start = limit;
			let mut has_sep = false;
			let mut preceding_backslash = false;
			while key_len < limit {
				let c = line_buf[key_len];
				// need check if escaped.
				if (c == b'=' as u16 || c == b':' as u16) && !preceding_backslash {
					value_start = key_len + 1;
					has_sep = true;
					break;
				} else if (c == b' ' as u16 || c == b'\t' as u16 || c == 0x0c) && !preceding_backslash {
					value_start = key_len + 1;
					break;
				}
				if c == b'\\' as u16 {
					preceding_backslash = !preceding_backslash;
				} else {
					preceding_backslash = false;
				}
				key_len += 1;
			}
			while value_start < limit {
				let c = line_buf[value_start];
				if c != b' ' as u16 && c != b'\t' as u16 && c != 0x0c {
					if !has_sep && (c == b'=' as u16 || c == b':' as u16) {
						has_sep = true;
					} else {
						break;
					}
				}
				value_start += 1;
			}
			let key = load_convert(line_buf, 0, key_len);
			let value = load_convert(line_buf, value_start, limit - value_start);
			self.map.insert(key, value);
		}
		Ok(())
	}
}

/// JDK `Properties.LineReader` over an `InputStream` (8192-byte buffer, as in the JDK).
struct LineReader<'a> {
	in_byte_buf: Vec<i8>,
	line_buf: Vec<u16>,
	in_limit: i32,
	in_off: i32,
	in_stream: &'a mut dyn InputStream,
}

impl<'a> LineReader<'a> {
	fn new(in_stream: &'a mut dyn InputStream) -> LineReader<'a> {
		LineReader { in_byte_buf: vec![0; 8192], line_buf: Vec::with_capacity(1024), in_limit: 0, in_off: 0, in_stream }
	}

	fn fill(&mut self) -> JResult<i32> {
		self.in_stream.read_byte_arr(&mut self.in_byte_buf)
	}

	/// Reads one logical line into `line_buf`; returns its length, or `-1` at end of input.
	fn read_line(&mut self) -> JResult<i32> {
		self.line_buf.clear();
		let mut off = self.in_off;
		let mut limit = self.in_limit;

		let mut skip_white_space = true;
		let mut appended_line_begin = false;
		let mut preceding_backslash = false;

		loop {
			if off >= limit {
				limit = self.fill()?;
				self.in_limit = limit;
				if limit <= 0 {
					let len = self.line_buf.len() as i32;
					if len == 0 {
						return Ok(-1);
					}
					return Ok(if preceding_backslash { len - 1 } else { len });
				}
				off = 0;
			}

			// (char)(byte & 0xFF) is equivalent to calling a ISO8859-1 decoder.
			let c = (self.in_byte_buf[off as usize] as u8) as u16;
			off += 1;

			if skip_white_space {
				if c == b' ' as u16 || c == b'\t' as u16 || c == 0x0c {
					continue;
				}
				if !appended_line_begin && (c == b'\r' as u16 || c == b'\n' as u16) {
					continue;
				}
				skip_white_space = false;
				appended_line_begin = false;
			}
			if self.line_buf.is_empty() {
				// Still on a new logical line
				if c == b'#' as u16 || c == b'!' as u16 {
					// Comment, quickly consume the rest of the line
					'comment_loop: loop {
						while off < limit {
							let b = self.in_byte_buf[off as usize];
							off += 1;
							if b == b'\r' as i8 || b == b'\n' as i8 {
								break 'comment_loop;
							}
						}
						if off == limit {
							limit = self.fill()?;
							self.in_limit = limit;
							if limit <= 0 {
								// EOF
								return Ok(-1);
							}
							off = 0;
						}
					}
					skip_white_space = true;
					continue;
				}
			}

			if c != b'\n' as u16 && c != b'\r' as u16 {
				self.line_buf.push(c);
				// flip the preceding backslash flag
				preceding_backslash = if c == b'\\' as u16 { !preceding_backslash } else { false };
			} else {
				// reached EOL
				if self.line_buf.is_empty() {
					skip_white_space = true;
					continue;
				}
				if off >= limit {
					limit = self.fill()?;
					self.in_limit = limit;
					off = 0;
					if limit <= 0 {
						// EOF
						let len = self.line_buf.len() as i32;
						return Ok(if preceding_backslash { len - 1 } else { len });
					}
				}
				if preceding_backslash {
					// backslash at EOL is not part of the line
					self.line_buf.pop();
					// skip leading whitespace characters in the following line
					skip_white_space = true;
					appended_line_begin = true;
					preceding_backslash = false;
					// take care not to include any subsequent \n
					if c == b'\r' as u16 && self.in_byte_buf[off as usize] == b'\n' as i8 {
						off += 1;
					}
				} else {
					self.in_off = off;
					return Ok(self.line_buf.len() as i32);
				}
			}
		}
	}
}

/// JDK `Properties.loadConvert`: decodes escapes in `in_[off..off + len]`.
fn load_convert(in_: &[u16], mut off: usize, len: usize) -> JStr {
	let end = off + len;
	let start = off;
	if !in_[off..end].contains(&(b'\\' as u16)) {
		// No backslash
		return JStr::from_utf16(&in_[start..end]);
	}
	let mut out: Vec<u16> = Vec::with_capacity(len);
	while off < end {
		let mut a_char = in_[off];
		off += 1;
		if a_char == b'\\' as u16 {
			// No need to bounds check since LineReader::readLine excludes
			// unescaped \s at the end of the line
			a_char = in_[off];
			off += 1;
			if a_char == b'u' as u16 {
				// Read the xxxx
				if off + 4 > end {
					malformed();
				}
				let mut value: i32 = 0;
				for _ in 0..4 {
					a_char = in_[off];
					off += 1;
					value = match a_char {
						0x30..=0x39 => (value << 4) + a_char as i32 - 0x30,
						0x61..=0x66 => (value << 4) + 10 + a_char as i32 - 0x61,
						0x41..=0x46 => (value << 4) + 10 + a_char as i32 - 0x41,
						_ => malformed(),
					};
				}
				out.push(value as u16);
			} else {
				if a_char == b't' as u16 {
					a_char = b'\t' as u16;
				} else if a_char == b'r' as u16 {
					a_char = b'\r' as u16;
				} else if a_char == b'n' as u16 {
					a_char = b'\n' as u16;
				} else if a_char == b'f' as u16 {
					a_char = 0x0c;
				}
				out.push(a_char);
			}
		} else {
			out.push(a_char);
		}
	}
	JStr::from_utf16(&out)
}

fn malformed() -> ! {
	throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Malformed \\uxxxx encoding."))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::java::io::ByteArrayInputStream;

	fn load(src: &[u8]) -> Properties {
		let mut p = Properties::new();
		let mut is = ByteArrayInputStream::new(src.iter().map(|&b| b as i8).collect());
		p.load(&mut is).unwrap();
		p
	}

	fn get(p: &Properties, k: &str) -> Option<String> {
		p.get_property(&JStr::from(k)).map(|v| v.to_string_lossy())
	}

	// Expectations checked against JDK 25 `Properties.load`.
	#[test]
	fn jdk_grammar() {
		let p = load(
			b"# comment\n! also comment\n  a = 1\nb:2\nc 3\nd\\\n    continued\ne=\\u0041\\t\\n\\x\nf\\=g=h\n\
			\x20\x20\n\
			i\\ j=k\r\nlong = x\\\r\n   y\r\nempty\nlat=\xe9\n",
		);
		assert_eq!(get(&p, "a").as_deref(), Some("1"));
		assert_eq!(get(&p, "b").as_deref(), Some("2"));
		assert_eq!(get(&p, "c").as_deref(), Some("3"));
		assert_eq!(get(&p, "dcontinued").as_deref(), Some(""));
		assert_eq!(get(&p, "e").as_deref(), Some("A\t\nx"));
		assert_eq!(get(&p, "f=g").as_deref(), Some("h"));
		assert_eq!(get(&p, "i j").as_deref(), Some("k"));
		assert_eq!(get(&p, "long").as_deref(), Some("xy"));
		assert_eq!(get(&p, "empty").as_deref(), Some(""));
		assert_eq!(get(&p, "lat").as_deref(), Some("\u{e9}"));
		assert_eq!(p.size(), 10);
		assert_eq!(get(&p, "missing"), None);
		assert_eq!(p.get_property_or(&JStr::from("missing"), &JStr::from("dev")).to_string_lossy(), "dev");
	}

	#[test]
	fn build_info_template_and_eof_cases() {
		let p = load(b"jadx-version=dev\njadx-bundle-type=\n");
		assert_eq!(get(&p, "jadx-version").as_deref(), Some("dev"));
		assert_eq!(get(&p, "jadx-bundle-type").as_deref(), Some(""));
		// trailing backslash at EOF is dropped; key "a  b" separators: first ws ends key, then '='
		let p = load(b"x=1\\");
		assert_eq!(get(&p, "x").as_deref(), Some("1"));
		let p = load(b"k  =  v  ");
		assert_eq!(get(&p, "k").as_deref(), Some("v  "));
		// a continuation that empties the logical line makes a following '#' a comment
		let p = load(b"\\\n#c\nz=1");
		assert_eq!(get(&p, "#c"), None);
		assert_eq!(get(&p, "z").as_deref(), Some("1"));
		assert_eq!(p.size(), 1);
		// later keys overwrite
		let p = load(b"a=1\na=2\n#x");
		assert_eq!(get(&p, "a").as_deref(), Some("2"));
	}

	#[test]
	fn malformed_unicode_throws_iae() {
		let r = crate::java::exceptions::java_try(|| {
			load(b"a=\\u12");
			Ok(())
		});
		let e = r.unwrap_err();
		assert!(e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION));
		assert_eq!(e.get_message().unwrap().to_string_lossy(), "Malformed \\uxxxx encoding.");
	}
}
