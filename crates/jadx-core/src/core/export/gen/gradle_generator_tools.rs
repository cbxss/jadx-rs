// Ported from jadx-core/src/main/java/jadx/core/export/gen/GradleGeneratorTools.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::files::file_utils;
use crate::java::JStr;

/// Java `public static String guessProjectName(RootNode root)`.
/// Static method of a value class -> free function. `root.getArgs()` is `RootNode.args`
/// (final, value field) read through its getter; `getInputFiles()` returns the internal
/// `List<File>` -> `&[File]`.
pub fn guess_project_name(root: &RootNode) -> JStr {
	let args = root.get_args();
	let input_files = args.get_input_files();
	if input_files.len() == 1 {
		return file_utils::get_path_base_name(&input_files[0].to_path());
	}
	// default
	JStr::from("PROJECT_NAME")
}
