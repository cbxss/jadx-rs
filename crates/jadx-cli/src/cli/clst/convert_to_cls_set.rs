// Ported from jadx-cli/src/main/java/jadx/cli/clst/ConvertToClsSet.java

// GUIDE GAP (reported): `Integer.parseInt(args[0])` has no shared-core helper yet
// (`crate::java::lang::Integer::parse_int`, same gap as `utils.rs` / `file_signature.rs`). It is a
// `todo!` here; it runs outside Java's try block, so its NumberFormatException escapes `main`.
//
// GUIDE GAP (reported): `ClsSet(RootNode root)` stores the root (`OWNERSHIP.tsv` ClsSet.root is
// `/*&RootNode param*/`). Called as `ClsSet::new(root: &RootNode)`; whether `ClsSet` keeps a borrow
// or takes `root` per method is decided by `cls_set.rs`.
//
// GUIDE GAP (reported): `JadxDecompiler implements Closeable`; `close()` is called as
// `decompiler.close(&mut self)` after the body, like `jadx_cli.rs` does.

use std::path::PathBuf;

use jadx_core::api::args::use_source_name_as_class_name_alias::UseSourceNameAsClassNameAlias;
use jadx_core::api::jadx_args::{JadxArgs, RenameEnum};
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::core::clsp::cls_set::ClsSet;
use jadx_core::core::utils::files::file_utils::to_files;
use jadx_java::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JList, JStr};
use jadx_java::shared::Shared;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(ConvertToClsSet.class);`
// -> `tracing` macros.

/// Java `public class ConvertToClsSet`: utility class for convert dex or jar to jadx classes set
/// (.jcst).
///
/// TYPES.tsv: scope `value`, equality `identity`. No instance fields and only static members, so
/// every member is a free function in this module; the struct is kept only as the type's name
/// (same as `ConvertArscFile`).
pub struct ConvertToClsSet;

/// Java `public static void usage()`.
pub fn usage() {
	tracing::info!("<android API level (number)> <output .jcst file> <several input dex or jar files> ");
	tracing::info!(
		"Arguments to update core.jcst: <android API level (number)> <jadx root>/jadx-core/src/main/resources/clst/core.jcst <sdk_root>/platforms/android-<api level>/android.jar<sdk_root>/platforms/android-<api level>/optional/android.car.jar <sdk_root>/platforms/android-<api level>/optional/org.apache.http.legacy.jar"
	);
}

/// Java `public static void main(String[] args)`.
pub fn main(args: &[JStr]) {
	if args.len() != 5 {
		usage();
		std::process::exit(1);
	}
	// JAVA: int androidApiLevel = Integer.parseInt(args[0]); (outside the try block)
	let android_api_level: i32 = todo!(
		"ConvertToClsSet.java:44: needs crate::java::lang::Integer::parse_int(args[0]) (Integer.parseInt, throws NumberFormatException)"
	);
	// JAVA: List<Path> inputPaths = Stream.of(args).skip(1).map(Paths::get).collect(Collectors.toList());
	let mut input_paths: JList<PathBuf> = JList::new();
	for arg in &args[1..] {
		input_paths.add(PathBuf::from(arg.to_string_lossy()));
	}
	// JAVA: Path output = inputPaths.remove(0);
	let output: PathBuf = input_paths.remove_at(0);

	// JAVA: JadxArgs jadxArgs = new JadxArgs();
	let mut jadx_args: JadxArgs = JadxArgs::new();
	// JAVA: jadxArgs.setInputFiles(FileUtils.toFiles(inputPaths));
	jadx_args.set_input_files(to_files(&input_paths));

	// disable not needed passes executed at prepare stage
	jadx_args.set_deobfuscation_on(false);
	jadx_args.set_rename_flags(EnumSet::<RenameEnum>::none_of());
	jadx_args.set_use_source_name_as_class_name_alias(UseSourceNameAsClassNameAlias::NEVER);
	jadx_args.set_move_inner_classes(false);
	jadx_args.set_inline_anonymous_classes(false);
	jadx_args.set_inline_methods(false);

	// don't require/load class set file
	jadx_args.set_load_jadx_cls_set_file(false);

	// JAVA: try (JadxDecompiler decompiler = new JadxDecompiler(jadxArgs)) { ... }
	//       catch (Exception e) { LOG.error("Failed with error", e); }
	let r: JResult<()> = java_try(|| {
		let decompiler: Shared<JadxDecompiler> = JadxDecompiler::new_jadx_args(jadx_args);
		let body: JResult<()> = java_try(|| {
			let mut decompiler = decompiler.get();
			decompiler.load();
			let root = decompiler.get_root_mut();
			let mut set: ClsSet = ClsSet::new(root);
			set.set_android_api_level(android_api_level);
			set.load_from(root);
			set.save_path(root, &output)?;

			tracing::info!("Output: {}", output.display());
			tracing::info!("done");
			Ok(())
		});
		// try-with-resources: close runs on both normal and exceptional exit.
		decompiler.get().close();
		body
	});
	match r {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let msg: String = e.get_message().map(|m| m.to_string_lossy()).unwrap_or_else(|| "null".to_string());
			tracing::error!("Failed with error: {}: {}", e.class.name, msg);
		}
		// catch (Exception e) does not catch Errors: they propagate out of main.
		Err(e) => throw(e),
	}
}
