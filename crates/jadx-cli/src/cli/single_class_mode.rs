// Ported from jadx-cli/src/main/java/jadx/cli/SingleClassMode.java

// GUIDE GAP (reported): `java.io.File` has no row in TYPES.tsv and the shared core has no
// `java::io` yet. Like `save_code.rs` / `file_utils.rs`, this file assumes
// `jadx_java::java::io::File` with the JDK's shape: `File::new_string(&JStr)` (`new File(String)`),
// `File::new_file_string(&File, &JStr)` (`new File(File, String)`),
// `File::new_string_string(&JStr, &JStr)` (`new File(String, String)`) and
// `File::get_absolute_path(&self) -> JStr`.
//
// GUIDE GAP (reported): `ClassNode.decompile()` is a public entry point that checks out its own
// unit (Java: locks the top class), but there is no `Ctx` at this call site (CLI, no unit
// checked out). It is called here as `ClassNode::decompile(root: &mut RootNode, cls)`; phase 4
// must settle the real entry-point signature.

use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::core::dex::attributes::a_flag::AFlag;
use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::visitors::save_code;
use jadx_core::core::utils::exceptions::{jadx_args_validate_exception, jadx_runtime_exception};
use jadx_core::core::utils::files::file_utils;
use jadx_core::ir::ClassId;
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::io::File;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::cli::jadx_cli_args::JadxCLIArgs;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(SingleClassMode.class);`
// -> `tracing` macros.

// JAVA: `public class SingleClassMode` has only a static member (implicit default constructor,
// never instantiated), so it is a free function in this module.

/// Java `public static boolean process(JadxDecompiler jadx, JadxCLIArgs cliArgs)`.
pub fn process(jadx: &mut JadxDecompiler, cli_args: &JadxCLIArgs) -> bool {
	let single_class: Option<JStr> = cli_args.get_single_class().cloned();
	let single_class_output: Option<JStr> = cli_args.get_single_class_output().cloned();
	if single_class.is_none() && single_class_output.is_none() {
		return false;
	}
	let mut cls_for_process: Option<ClassId>;
	if let Some(single_class) = &single_class {
		cls_for_process = jadx.get_root_mut().resolve_class_string(single_class);
		if cls_for_process.is_none() {
			let root = jadx.get_root();
			cls_for_process = root
				.get_classes()
				.iter()
				.copied()
				.filter(|&cls| {
					ClassInfo::get_alias_full_name(root, ClassNode::get_class_info(root, cls)) == *single_class
				})
				.next();
		}
		let Some(found) = cls_for_process else {
			let mut msg = JStrBuilder::new();
			msg.append_str("Input class not found: ");
			msg.append(single_class);
			throw(jadx_args_validate_exception::new_string(Some(msg.build())))
		};
		let root = jadx.get_root();
		if root.arenas.classes[found].contains_a_flag(AFlag::DONT_GENERATE) {
			throw(jadx_args_validate_exception::new_string(Some(JStr::from(
				"Input class can't be saved by current jadx settings (marked as DONT_GENERATE)",
			))));
		}
		cls_for_process = Some(found);
		if ClassNode::is_inner(root, found) {
			let top = ClassNode::get_top_parent_class(root, found);
			cls_for_process = Some(top);
			tracing::warn!("Input class is inner, parent class will be saved: {}", ClassNode::get_full_name(root, top));
		}
	} else {
		// singleClassOutput is set
		// expect only one class to be loaded
		let root = jadx.get_root();
		let classes: Vec<ClassId> = root
			.get_classes()
			.iter()
			.copied()
			.filter(|&c| !ClassNode::is_inner(root, c) && !root.arenas.classes[c].contains_a_flag(AFlag::DONT_GENERATE))
			.collect();
		let size: i32 = classes.len() as i32;
		if size == 1 {
			cls_for_process = Some(classes[0]);
		} else {
			let mut msg = JStrBuilder::new();
			msg.append_str("Found ");
			msg.append_str(&size.to_string());
			msg.append_str(" classes, single class output can't be used");
			throw(jadx_args_validate_exception::new_string(Some(msg.build())))
		}
	}
	let cls_for_process: ClassId = cls_for_process.expect("NPE: clsForProcess");
	let code_info: Shared<dyn ICodeInfo>;
	match java_try(|| {
		jadx_java::jframe!("jadx.cli.SingleClassMode", "process", "SingleClassMode.java", 61; "decompile");
		Ok(jadx.get_root_mut().with_class_unit(cls_for_process, |cx| ClassNode::decompile(cx, cls_for_process)))
	}) {
		Ok(v) => code_info = v,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			throw(jadx_runtime_exception::new_string_throwable(
				Some(JStr::from("Class decompilation failed")),
				Some(e),
			))
		}
		Err(e) => throw(e),
	}
	let root = jadx.get_root();
	let file_ext: JStr = save_code::get_file_extension(root);
	let out: File;
	match &single_class_output {
		None => {
			let child = ClassInfo::get_alias_full_path(root, ClassNode::get_class_info(root, cls_for_process))
				.concat(&file_ext);
			match jadx.get_args().get_out_dir_src() {
				Some(parent) => out = File::new_file_string(parent, &child),
				// JAVA: `new File((File) null, child)` is `new File(child)` (JDK semantics)
				None => out = File::new_string(&child),
			}
		}
		Some(single_class_output) => {
			if single_class_output.ends_with(&file_ext) {
				// treat as file name
				out = File::new_string(single_class_output);
			} else {
				// treat as directory
				out = File::new_string_string(
					single_class_output,
					&ClassNode::get_short_name(root, cls_for_process).concat(&file_ext),
				);
			}
		}
	}
	let result_out: File = file_utils::prepare_file(&out);
	let cls_info = ClassNode::get_class_info(root, cls_for_process);
	if ClassInfo::has_alias(root, cls_info) {
		tracing::info!(
			"Saving class '{}' (alias: '{}') to file '{}'",
			ClassInfo::get_full_name(root, cls_info),
			ClassNode::get_full_name(root, cls_for_process),
			result_out.get_absolute_path()
		);
	} else {
		tracing::info!(
			"Saving class '{}' to file '{}'",
			ClassNode::get_full_name(root, cls_for_process),
			result_out.get_absolute_path()
		);
	}
	save_code::save_string_file(&code_info.get().get_code_str(), &result_out);
	true
}
