// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/SaveCode.java

// GUIDE GAP (reported): the shared core has no `java::io` (`File`, `PrintWriter`) and no
// `java::nio::charset` (`StandardCharsets.UTF_8`). Each missing JDK operation is isolated in a
// private helper at the end of this file ("Missing shared-core JDK operations"), so the ported
// control flow, catch arms and messages stay in place. Phase 4 swaps in the shared-core call.

use crate::api::i_code_info::{self, ICodeInfo};
use crate::api::jadx_args::OutputFormatEnum;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::files::file_utils::prepare_file;
use crate::ir::{ClassId, Shared};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::io::{File, PrintWriter};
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
	if root.arenas.classes[cls].contains_a_flag(AFlag::DONT_GENERATE) {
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
	save_string_file(&code_str, &new_file_string(dir, &file_name));
}

/// Java `public static void save(ICodeInfo codeInfo, File file)`.
pub fn save_i_code_info_file(code_info: &Shared<dyn ICodeInfo>, file: &File) {
	save_string_file(&code_info.get().get_code_str(), file);
}

/// Java `public static void save(String code, File file)`.
pub fn save_string_file(code: &JStr, file: &File) {
	let out_file = prepare_file(file);
	// JAVA: try (PrintWriter out = new PrintWriter(outFile, StandardCharsets.UTF_8)) { out.println(code); }
	// catch (Exception e) { LOG.error("Save file error", e); }
	match java_try(|| {
		let mut out = print_writer_file_utf8(&out_file)?;
		print_writer_println(&mut out, code);
		// try-with-resources: PrintWriter.close() throws nothing that reaches here.
		Ok(())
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
// Missing shared-core JDK operations (isolated; see the GUIDE GAP note at the top)
// ---------------------------------------------------------------------------------------------

/// `new File(parent, child)` (`java.io.File(File parent, String child)`).
fn new_file_string(parent: &File, child: &JStr) -> File {
	let _ = (parent, child);
	todo!("SaveCode.java:46: needs crate::java::io::File::new_file_string(&File, &JStr) (new File(File parent, String child))")
}

/// `new PrintWriter(File, Charset)` with `StandardCharsets.UTF_8`; throws `FileNotFoundException`.
fn print_writer_file_utf8(file: &File) -> JResult<PrintWriter> {
	let _ = file;
	todo!("SaveCode.java:55: needs crate::java::io::PrintWriter::new_file_charset(&File, UTF_8) (throws FileNotFoundException)")
}

/// `PrintWriter.println(String)`.
fn print_writer_println(out: &mut PrintWriter, s: &JStr) {
	let _ = (out, s);
	todo!("SaveCode.java:56: needs crate::java::io::PrintWriter::println(&JStr)")
}
