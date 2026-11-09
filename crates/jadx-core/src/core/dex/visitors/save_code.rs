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
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::io::{self as jio, Charset, File};
use crate::java::nio::files;
use crate::java::{JStr, JStrBuilder};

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
	let code_str = code.get().get_code_str();
	if code_str.is_empty() {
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
	save_string_file(&code_str, &File::new_file_string(dir, &file_name));
}

/// Java `public static void save(ICodeInfo codeInfo, File file)`.
pub fn save_i_code_info_file(code_info: &Shared<dyn ICodeInfo>, file: &File) {
	save_string_file(&code_info.get().get_code_str(), file);
}

/// Java `public static void save(String code, File file)`.
///
/// With the `-j N > 1` output writer (PORTING.md 20c), `prepareFile` (`cutFileName` + mkdirs)
/// still runs here on the stage thread, outside the `try` as in Java; only the `try` body and its
/// catch become a queued job (`save_string_file_body`). Without a writer both run inline.
pub fn save_string_file(code: &JStr, file: &File) {
	let out_file = output_writer::prepare_file(file);
	output_writer::submit(Job::Text { file: out_file, code: code.clone() });
}

/// The `try`/`catch` part of `save(String, File)`, after `prepareFile` (an output-writer job body).
pub(crate) fn save_string_file_body(code: &JStr, out_file: &File) {
	// JAVA: try (PrintWriter out = new PrintWriter(outFile, StandardCharsets.UTF_8)) { out.println(code); }
	// catch (Exception e) { LOG.error("Save file error", e); }
	match java_try(|| {
		// try-with-resources: PrintWriter.close() throws nothing that reaches here.
		print_writer_file_utf8_println(out_file, code)
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			tracing::error!(error = %e, "Save file error");
		}
		// not an Exception (an Error): unchecked, propagate
		Err(e) => throw(e),
	}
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
fn print_writer_file_utf8_println(file: &File, s: &JStr) -> JResult<()> {
	// JAVA: System.lineSeparator()
	let line_separator: &[u8] = if cfg!(windows) { b"\r\n" } else { b"\n" };
	// PORTING.md 31 a M2: room for the separator up front (no realloc + copy of the whole file).
	let mut bytes = jio::get_bytes_reserve(s, Charset::UTF_8, line_separator.len());
	bytes.extend(line_separator.iter().map(|&b| b as i8));
	files::write(&file.to_path(), &bytes)
}
