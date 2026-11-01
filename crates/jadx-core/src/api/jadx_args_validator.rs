// Ported from jadx-core/src/main/java/jadx/api/JadxArgsValidator.java

use crate::api::jadx_args::{self, JadxArgs};
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::core::utils::exceptions::jadx_args_validate_exception;
use crate::java::exceptions;
use crate::java::io::File;
use crate::java::{JStr, JStrBuilder};

// Java: `private static final Logger LOG = LoggerFactory.getLogger(JadxArgsValidator.class);`
// -> `tracing` macros.

/// `public static void validate(JadxDecompiler jadx)`.
pub fn validate(jadx: &mut JadxDecompiler) {
	{
		let args: &JadxArgs = jadx.get_args();
		check_input_files(jadx, args);
	}
	validate_out_dirs(jadx.get_args_mut());

	if tracing::enabled!(tracing::Level::DEBUG) {
		tracing::debug!("Effective jadx args: {}", jadx.get_args().to_jstring());
	}
}

fn check_input_files(jadx: &JadxDecompiler, args: &JadxArgs) {
	let input_files: &[File] = args.get_input_files();
	if input_files.is_empty() && jadx.get_custom_code_loaders().is_empty() {
		exceptions::throw(jadx_args_validate_exception::new_string(Some(JStr::from("Please specify input file"))));
	}
	for file in input_files {
		check_file(file);
	}
}

fn validate_out_dirs(args: &mut JadxArgs) {
	let out_dir: Option<File> = args.get_out_dir().cloned();
	let src_dir: Option<File> = args.get_out_dir_src().cloned();
	let res_dir: Option<File> = args.get_out_dir_res().cloned();
	if out_dir.is_none() {
		let out_dir: File = if let Some(src_dir) = &src_dir {
			src_dir.clone()
		} else if let Some(res_dir) = &res_dir {
			res_dir.clone()
		} else {
			make_dir_from_input(args)
		};
		args.set_out_dir(Some(out_dir));
	}
	if src_dir.is_none() {
		let parent = args.get_out_dir().cloned().expect("NPE: args.getOutDir()");
		args.set_out_dir_src(Some(File::new_file_string(&parent, &jadx_args::DEFAULT_SRC_DIR)));
	}
	if res_dir.is_none() {
		let parent = args.get_out_dir().cloned().expect("NPE: args.getOutDir()");
		args.set_out_dir_res(Some(File::new_file_string(&parent, &jadx_args::DEFAULT_RES_DIR)));
	}

	check_dir(args.get_out_dir(), "Output");
	check_dir(args.get_out_dir_src(), "Source output");
	check_dir(args.get_out_dir_res(), "Resources output");
}

fn make_dir_from_input(args: &JadxArgs) -> File {
	let out_dir_name: JStr;
	let input_files: &[File] = args.get_input_files();
	if input_files.is_empty() {
		out_dir_name = jadx_args::DEFAULT_OUT_DIR.clone();
	} else {
		let file: &File = &input_files[0];
		let name: JStr = file.get_name();
		let pos: i32 = name.last_index_of_char(b'.' as u16);
		if pos != -1 {
			out_dir_name = name.substring(0, pos);
		} else {
			let mut sb = JStrBuilder::new();
			sb.append(&name);
			sb.append_char(b'-' as u16);
			sb.append(&jadx_args::DEFAULT_OUT_DIR);
			out_dir_name = sb.build();
		}
	}
	tracing::info!("output directory: {}", out_dir_name);
	File::new(&out_dir_name)
}

fn check_file(file: &File) {
	if !file.exists() {
		let mut sb = JStrBuilder::new();
		sb.append_str("File not found ");
		sb.append(&file.get_absolute_path());
		exceptions::throw(jadx_args_validate_exception::new_string(Some(sb.build())));
	}
}

fn check_dir(dir: Option<&File>, desc: &str) {
	if let Some(dir) = dir {
		if dir.exists() && !dir.is_directory() {
			let mut sb = JStrBuilder::new();
			sb.append_str(desc);
			sb.append_str(" directory exists as file ");
			sb.append(&dir.to_jstring());
			exceptions::throw(jadx_args_validate_exception::new_string(Some(sb.build())));
		}
	}
}

// Java: `private JadxArgsValidator() {}` — utility class, no instances; nothing to port.
