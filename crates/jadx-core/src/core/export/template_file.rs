// Ported from jadx-core/src/main/java/jadx/core/export/TemplateFile.java

//! Simple template engine
//! Syntax for replace variable with value: '{{variable}}'
//! If value sanitizer is provided: value will be sanitized by default,
//! to skip sanitize add '!!' before variable name: '{{!!variable}}'
//!
//! GUIDE GAP: the shared core has no `java::io` yet (reported). This file assumes, with the JDK's
//! semantics, the signatures phase 4 must add to `crate::java::io` (shared with `file_utils.rs`,
//! `parser_stream.rs`, the gradle generators):
//! - `trait InputStream { fn available(&mut self) -> JResult<i32>; fn read(&mut self) -> JResult<i32>;
//!   fn close(&mut self) -> JResult<()>; }` (held as `Box<dyn InputStream>`)
//! - `trait OutputStream { fn write(&mut self, b: i32) -> JResult<()>;
//!   fn write_byte_arr(&mut self, b: &[i8]) -> JResult<()>; fn close(&mut self) -> JResult<()>; }`
//! - `BufferedInputStream::new(Box<dyn InputStream>) -> BufferedInputStream` (an `InputStream`;
//!   `close` closes the wrapped stream)
//! - `ByteArrayOutputStream::new()`, `.to_jstring() -> JStr` (`toString()`: default charset UTF-8,
//!   malformed input → U+FFFD), an `OutputStream`
//! - `FileOutputStream::new(&File) -> JResult<FileOutputStream>`, an `OutputStream`; `File`
//! - `get_bytes(&JStr, Charset) -> Vec<i8>`, `Charset::UTF_8` (`String.getBytes()`, default UTF-8)

use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{self, java_try, JResult, JavaThrowable, IO_EXCEPTION};
use crate::java::io::{
	get_bytes, BufferedInputStream, ByteArrayOutputStream, Charset, File, InputStream, OutputStream,
	FILE_NOT_FOUND_EXCEPTION,
};
use crate::java::util::{HashMap, JavaEnum};
use crate::java::{JStr, JStrBuilder, JavaBoxed};

#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
	NONE,
	START,
	VARIABLE,
	END,
}

impl JavaEnum for State {
	const VALUES: &'static [Self] = &[State::NONE, State::START, State::VARIABLE, State::END];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl State {
	#[allow(dead_code)]
	fn name(self) -> &'static str {
		match self {
			State::NONE => "NONE",
			State::START => "START",
			State::VARIABLE => "VARIABLE",
			State::END => "END",
		}
	}
}

struct ParserState {
	state: State,
	cur_variable: Option<JStrBuilder>,
	skip: bool,
}

impl ParserState {
	fn new() -> ParserState {
		ParserState { state: State::NONE, cur_variable: None, skip: false }
	}
}

pub struct TemplateFile {
	template_name: JStr,
	/// GUIDE GAP: OWNERSHIP.tsv says non-null `InputStream`; `Option` because try-with-resources in
	/// `process` consumes it (needs an overrides.tsv row).
	template: Option<Box<dyn InputStream>>,
	values: HashMap<JStr, JStr>,

	value_sanitizer: Option<Box<dyn Fn(JStr) -> JStr>>,
}

impl TemplateFile {
	/// `throws FileNotFoundException` (an `IOException`).
	pub fn from_resources(path: JStr) -> JResult<TemplateFile> {
		let res: Option<Box<dyn InputStream>> = todo!(
			"TemplateFile.java:44: TemplateFile.class.getResourceAsStream(path) needs a resource lookup API in crate::java::io (jadx-core/src/main/resources/export/*)"
		);
		#[allow(unreachable_code)]
		match res {
			None => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Resource not found: ").append(&path);
				Err(JavaThrowable::new(&FILE_NOT_FOUND_EXCEPTION, msg.build()))
			}
			Some(res) => Ok(TemplateFile::new(path, res)),
		}
	}

	fn new(name: JStr, in_: Box<dyn InputStream>) -> TemplateFile {
		TemplateFile { template_name: name, template: Some(in_), values: HashMap::new(), value_sanitizer: None }
	}

	/// `String.valueOf(value)`: `"null"` for null.
	pub fn add(&mut self, name: JStr, value: Option<JavaBoxed>) {
		let str_ = match value {
			Some(v) => v.to_jstring(),
			None => JStr::from("null"),
		};
		self.values.insert(name, str_);
	}

	pub fn build(&mut self) -> JResult<JStr> {
		let mut out = ByteArrayOutputStream::new();
		let r = java_try(|| {
			self.process_output_stream(&mut out)?;
			Ok(out.to_jstring())
		});
		let c = out.close();
		match r {
			Ok(s) => {
				c?;
				Ok(s)
			}
			// JAVA: an exception from close() is suppressed into the primary one
			Err(e) => e.rethrow(),
		}
	}

	pub fn save(&mut self, out_file: &File) -> JResult<()> {
		// JAVA: new FileOutputStream(outFile) (throws FileNotFoundException)
		let mut out: Box<dyn OutputStream> = todo!(
			"needs crate::java::io::FileOutputStream::new(&File) -> JResult<FileOutputStream> (an OutputStream) for {}",
			out_file.get_path()
		);
		#[allow(unreachable_code)]
		let r = java_try(|| self.process_output_stream(&mut out));
		let c = out.close();
		match r {
			Ok(()) => c,
			// JAVA: an exception from close() is suppressed into the primary one
			Err(e) => e.rethrow(),
		}
	}

	pub fn set_value_sanitizer(&mut self, value_sanitizer: Option<Box<dyn Fn(JStr) -> JStr>>) {
		self.value_sanitizer = value_sanitizer;
	}

	fn process_output_stream(&mut self, out: &mut dyn OutputStream) -> JResult<()> {
		let template = match self.template.take() {
			// JAVA: available() on the closed stream; its message may differ (guide gap: DIVERGENCES.md)
			None => return Err(JavaThrowable::new(&IO_EXCEPTION, "Template already processed")),
			Some(t) => t,
		};
		let mut template = template;
		if template.available()? == 0 {
			// JAVA: the stream is not closed on this path; keep it in the field
			self.template = Some(template);
			return Err(JavaThrowable::new(&IO_EXCEPTION, "Template already processed"));
		}
		let mut in_ = BufferedInputStream::new(template);
		let r = java_try(|| -> JResult<()> {
			let mut state = ParserState::new();
			loop {
				let ch = in_.read()?;
				if ch == -1 {
					break;
				}
				let str_ = self.process_parser_state_char(&mut state, ch as u16);
				if let Some(str_) = str_ {
					out.write_byte_arr(&get_bytes(&str_, Charset::UTF_8))?;
				} else if !state.skip {
					out.write(ch)?;
				}
			}
			Ok(())
		});
		let c = in_.close();
		match r {
			Ok(()) => c,
			// JAVA: an exception from close() is suppressed into the primary one
			Err(e) => e.rethrow(),
		}
	}

	fn process_parser_state_char(&self, parser: &mut ParserState, ch: u16) -> Option<JStr> {
		let state = parser.state;
		match ch {
			c if c == '{' as u16 => {
				match state {
					State::START => {
						parser.state = State::VARIABLE;
						parser.cur_variable = Some(JStrBuilder::new());
					}

					_ => {
						parser.state = State::START;
					}
				}
				parser.skip = true;
				return None;
			}

			c if c == '}' as u16 => match state {
				State::VARIABLE => {
					parser.state = State::END;
					parser.skip = true;
					return None;
				}

				State::END => {
					parser.state = State::NONE;
					let mut var_name =
						parser.cur_variable.as_ref().expect("NullPointerException: curVariable").build();
					parser.cur_variable = Some(JStrBuilder::new());
					let raw_value = var_name.starts_with(&JStr::from("!!"));
					if raw_value {
						var_name = var_name.substring_from(2);
					}
					return Some(self.process_var(var_name, raw_value));
				}
				_ => {}
			},

			_ => match state {
				State::VARIABLE => {
					parser.cur_variable.as_mut().expect("NullPointerException: curVariable").append_char(ch);
					parser.skip = true;
					return None;
				}

				State::START => {
					parser.state = State::NONE;
					let mut sb = JStrBuilder::new();
					sb.append_str("{");
					sb.append_char(ch);
					return Some(sb.build());
				}

				State::END => {
					// JAVA: "" + StringBuilder → "null" if null
					let cur = match parser.cur_variable.as_ref() {
						Some(b) => b.build(),
						None => JStr::from("null"),
					};
					let mut msg = JStrBuilder::new();
					msg.append_str("Expected variable end: '").append(&cur).append_str("' (missing second '}')");
					exceptions::throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
				}
				_ => {}
			},
		}
		parser.skip = false;
		None
	}

	fn process_var(&self, var_name: JStr, raw_value: bool) -> JStr {
		let str_ = self.values.get(&var_name).cloned();
		let str_ = match str_ {
			None => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Unknown variable: '")
					.append(&var_name)
					.append_str("' in template: ")
					.append(&self.template_name);
				exceptions::throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
			}
			Some(s) => s,
		};
		if !raw_value {
			let sanitizer = self.value_sanitizer.as_ref();
			if let Some(sanitizer) = sanitizer {
				return sanitizer(str_);
			}
		}
		str_
	}
}
