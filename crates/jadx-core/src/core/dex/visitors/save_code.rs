// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/SaveCode.java

// The shared core has no `java::io::PrintWriter`; `new PrintWriter(file, UTF_8).println(s)` is
// reproduced in a private helper at the end of this file with `io::get_bytes(.., UTF_8)` (unmappable
// chars -> '?', as the PrintWriter encoder does) + `System.lineSeparator()` + `Files.write`.

use crate::api::i_code_info::{self, ICodeInfo};
use crate::api::jadx_args::OutputFormatEnum;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::tasks::output_writer::{self, Job};
use crate::ir::{ClassId, Shared};
use crate::java::exceptions::{java_try, throw, JResult, JavaThrowable, EXCEPTION};
use crate::java::io::{self as jio, File};
use crate::java::nio::files;
use crate::java::{JStr, JStrBuilder, JStrUnits};

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(SaveCode.class);` -> `tracing`
// macros.

// JAVA: `private SaveCode() {}` — a static-only class with no instances, so it has no Rust
// counterpart; its free functions below are the whole class.

/// Java `public static void save(File dir, ClassNode cls, ICodeInfo code)`.
///
/// `root` is the `RootNode` that `cls.root()` returns (identity in Rust, see `IDexNode::root`).
/// `code` is `null` when Java passes null, which the method checks for.
pub fn save_file_class_node_i_code_info(
	root: &RootNode,
	dir: &File,
	cls: ClassId,
	code: Option<&Shared<dyn ICodeInfo>>,
) {
	// JAVA: cls.contains(AFlag.DONT_GENERATE) — inherited from NotificationAttrNode (the embedded
	// base), since ClassNode itself does not forward IAttributeNode yet.
	if root.arenas.classes[cls].notification_attr_node.contains_a_flag(AFlag::DONT_GENERATE) {
		return;
	}
	let code = match code {
		Some(code) => code,
		None => {
			// JAVA: "Code not generated for class " + cls.getFullName()
			let mut msg = JStrBuilder::new();
			msg.append_str("Code not generated for class ");
			msg.append(&ClassNode::get_full_name(root, cls));
			throw(jadx_runtime_exception::new_string(Some(msg.build())))
		}
	};
	// JAVA: code == ICodeInfo.EMPTY (identity)
	if code.ptr_eq(&i_code_info::empty()) {
		return;
	}
	code.get().with_code_pieces(&mut |pieces| save_code_pieces(root, dir, cls, pieces));
}

/// The rest of `save(File, ClassNode, ICodeInfo)`, with `code.getCodeStr()` in pieces.
fn save_code_pieces(root: &RootNode, dir: &File, cls: ClassId, code_str: &[JStrUnits<'_>]) {
	if code_str.iter().all(|p| p.is_empty()) {
		return;
	}
	let args = root.get_args();
	if args.is_skip_files_save() {
		return;
	}
	let cls_info = ClassNode::get_class_info(root, cls);
	let file_name = ClassInfo::get_alias_full_path(root, cls_info).concat(&get_file_extension(root));
	if !args.get_security().get().is_valid_entry_name(&file_name) {
		return;
	}
	save_pieces_file(code_str, &File::new_file_string(dir, &file_name));
}

/// Java `public static void save(ICodeInfo codeInfo, File file)`.
pub fn save_i_code_info_file(code_info: &Shared<dyn ICodeInfo>, file: &File) {
	code_info.get().with_code_pieces(&mut |pieces| save_pieces_file(pieces, file));
}

/// Java `public static void save(String code, File file)`.
///
/// With the `-j N > 1` output writer (PORTING.md 20c), `prepareFile` (`cutFileName` + mkdirs)
/// still runs here on the stage thread, outside the `try` as in Java; only the `try` body and its
/// catch become a queued job. The text is encoded here: the writer thread gets plain bytes, never
/// a string whose reference count this thread also updates (`jadx_java::jarc`). Without a writer,
/// and for a text too large to queue, everything runs inline.
pub fn save_string_file(code: &JStr, file: &File) {
	save_pieces_file(&[code.units()], file);
}

/// `save(String, File)` with the string in pieces (no surrogate pair split between two).
fn save_pieces_file(code: &[JStrUnits<'_>], file: &File) {
	let out_file = output_writer::prepare_file(file);
	if output_writer::is_active() {
		let len: usize = code.iter().map(|p| p.len()).sum();
		if len < output_writer::MAX_BYTES_IN_FLIGHT {
			let mut data = Vec::with_capacity(len + LINE_SEPARATOR.len());
			for &piece in code {
				jio::append_utf8(piece, &mut data);
			}
			data.extend_from_slice(LINE_SEPARATOR);
			output_writer::submit(Job::Text { file: out_file.to_path(), data });
			return;
		}
		output_writer::barrier();
	}
	save_string_file_body(code, &out_file);
}

/// The `try`/`catch` part of `save(String, File)`, after `prepareFile`.
fn save_string_file_body(code: &[JStrUnits<'_>], out_file: &File) {
	// JAVA: try (PrintWriter out = new PrintWriter(outFile, StandardCharsets.UTF_8)) { out.println(code); }
	// catch (Exception e) { LOG.error("Save file error", e); }
	match java_try(|| {
		// try-with-resources: PrintWriter.close() throws nothing that reaches here.
		print_writer_file_utf8_println(out_file, code)
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => log_save_error(&e),
		// not an Exception (an Error): unchecked, propagate
		Err(e) => throw(e),
	}
}

/// The `catch (Exception)` log of `save(String, File)` (also for a write that failed on the output
/// writer thread).
pub(crate) fn log_save_error(e: &JavaThrowable) {
	tracing::error!(error = %e, "Save file error");
}

/// Java `public static String getFileExtension(RootNode root)`.
pub fn get_file_extension(root: &RootNode) -> JStr {
	let output_format = root.get_args().get_output_format();
	match output_format {
		OutputFormatEnum::JAVA => JStr::from(".java"),

		OutputFormatEnum::JSON => JStr::from(".json"),

		// JAVA: default — unreachable while OutputFormatEnum has only JAVA and JSON
		#[allow(unreachable_patterns)]
		_ => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unknown output format: ");
			msg.append_str(output_format.name());
			throw(jadx_runtime_exception::new_string(Some(msg.build())))
		}
	}
}

// ---------------------------------------------------------------------------------------------
// PrintWriter emulation (the shared core has no java::io::PrintWriter)
// ---------------------------------------------------------------------------------------------

/// `try (PrintWriter out = new PrintWriter(file, StandardCharsets.UTF_8)) { out.println(s); }`:
/// unmappable chars (lone surrogates) encode as `?`; `println` appends `System.lineSeparator()`.
/// JAVA: the constructor throws FileNotFoundException on open failure and PrintWriter swallows
/// write errors; here `Files.write` reports both as an IOException. Either way the only caller
/// catches `Exception` and logs "Save file error", so the observable difference is only the
/// logged exception class/message.
fn print_writer_file_utf8_println(file: &File, s: &[JStrUnits<'_>]) -> JResult<()> {
	let path = file.to_path();
	files::write_chunks(&path, |write| {
		// Encoded piece by piece, so that a very large class is not in memory once more as bytes.
		let len: usize = s.iter().map(|p| p.len()).sum();
		let mut data: Vec<u8> = Vec::with_capacity(len.min(ENCODE_UNITS) + LINE_SEPARATOR.len());
		for units in s {
			let n = units.len();
			let mut start = 0;
			while start < n {
				if data.len() >= ENCODE_UNITS {
					write(&data)?;
					data.clear();
				}
				let mut end = n.min(start + ENCODE_UNITS);
				while end < n && (0xD800..0xDC00).contains(&units.at(end - 1)) {
					// keep a surrogate pair in one piece (the unit added may start one itself)
					end += 1;
				}
				jio::append_utf8(units.slice(start, end), &mut data);
				start = end;
			}
		}
		data.extend_from_slice(LINE_SEPARATOR);
		write(&data)
	})
	.map_err(|e| e.into_throwable(&path))
}

/// JAVA: System.lineSeparator()
const LINE_SEPARATOR: &[u8] = if cfg!(windows) { b"\r\n" } else { b"\n" };

/// UTF-16 units encoded per write in `print_writer_file_utf8_println`.
const ENCODE_UNITS: usize = 1 << 20;

#[cfg(test)]
mod tests {
	use super::*;

	/// Pieces of `ENCODE_UNITS` give the same file as encoding the whole string, also when a
	/// surrogate pair, a lone surrogate or the end of the text sits on a piece boundary.
	#[test]
	fn println_in_pieces_same_bytes() {
		let dir = std::env::temp_dir().join(format!("jadx-save-code-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let file = File::new(&JStr::from(dir.join("a.txt").to_str().unwrap()));
		for tail in [&[][..], &[0x61], &[0xD83D, 0xDE00], &[0xD83D], &[0xDE00, 0x4e2d], &[0xD83D, 0xD83D, 0xDE00, 0xe9]] {
			for before in 0..3 {
				let mut u: Vec<u16> = vec![0x78; ENCODE_UNITS - before];
				u.extend_from_slice(tail);
				let s = JStr::from_utf16(&u);
				print_writer_file_utf8_println(&file, &[s.units()]).unwrap();
				let mut expect: Vec<u8> = jio::get_bytes(&s, jio::Charset::UTF_8).into_iter().map(|b| b as u8).collect();
				expect.extend_from_slice(LINE_SEPARATOR);
				assert!(std::fs::read(dir.join("a.txt")).unwrap() == expect, "{tail:x?} {before}");
				// the same text as two pieces (cut away from any surrogate pair)
				let (a, b) = u.split_at(ENCODE_UNITS / 2);
				let pieces = [JStrUnits::Utf16(a), JStrUnits::Utf16(b)];
				print_writer_file_utf8_println(&file, &pieces).unwrap();
				assert!(std::fs::read(dir.join("a.txt")).unwrap() == expect, "{tail:x?} {before} pieces");
			}
		}
		let _ = std::fs::remove_dir_all(&dir);
	}
}
