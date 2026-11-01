// Ported from jadx-cli/src/main/java/jadx/cli/tools/ConvertArscFile.java

// NOTE (guide gap): the shared core has no `java::io` / `java::nio::file` yet. Following the
// convention of the already-ported `file_utils.rs` / `text_res_map_file.rs`: `java.nio.file.Path`
// -> `PathBuf` / `&Path`, `InputStream` -> `jadx_java::java::io::InputStream` (assumed shape, as in
// `i_zip_entry.rs`), `java.io.File` -> `jadx_java::java::io::File`. `Files.newInputStream` has no
// shared-core equivalent and is a `todo!`.
//
// `LOG` (slf4j) is `tracing`, per PORTING.md (`log.info` -> `tracing::info!`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::android::text_res_map_file;
use jadx_core::core::utils::files::file_utils::expand_dirs;
use jadx_core::core::xmlgen::i_res_table_parser::IResTableParser;
use jadx_core::core::xmlgen::res_table_binary_parser::ResTableBinaryParser;
use jadx_java::java::exceptions::{java_try, JResult};
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::io::{File, FileInputStream, InputStream};
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr};
use jadx_zip::zip::zip_reader::ZipReader;

/// Java `private static int rewritesCount;`
///
/// JAVA: static mutable state. PORTING.md says "field on `RootNode`", but `mergeResMaps` (the
/// writer) has no root and this is a standalone CLI tool whose `RootNode` is "not really needed";
/// kept as a process-wide static (single-threaded use, `Relaxed` is enough). Guide gap, see report.
static REWRITES_COUNT: AtomicI32 = AtomicI32::new(0);

/// Java `public class ConvertArscFile`: utility class for convert '.arsc' to simple text file with
/// mapping id to resource name.
///
/// TYPES.tsv: scope `value`, equality `identity`. No instance fields and only static members, so
/// every member is a free function in this module; the struct is kept only as the type's name.
pub struct ConvertArscFile;

/// Java `public static void usage()`.
pub fn usage() {
	tracing::info!("<res-map file> <input .arsc/android.jar files or dir>");
	tracing::info!("");
	tracing::info!("Note: If res-map already exists - it will be merged and updated");
}

/// Java `public static void main(String[] args) throws IOException`.
pub fn main(args: &[JStr]) -> JResult<()> {
	if args.len() < 2 {
		usage();
		std::process::exit(1);
	}
	// JAVA: Stream.of(args).map(Paths::get).collect(Collectors.toList());
	let mut input_paths: JList<PathBuf> = JList::new();
	for arg in args {
		input_paths.add(PathBuf::from(arg.to_string_lossy()));
	}
	let res_map_file: PathBuf = input_paths.remove_at(0);
	let input_res_files: JList<PathBuf> = filter_and_sort(&expand_dirs(&input_paths));
	let mut res_map: HashMap<i32, JStr>;
	// JAVA: Files.isReadable(resMapFile) — approximated by "can be opened for reading" (no
	// java::nio::file in the shared core).
	if std::fs::File::open(&res_map_file).is_ok() {
		res_map = text_res_map_file::read_path(&res_map_file);
	} else {
		res_map = HashMap::new();
	}
	tracing::info!("Input entries count: {}", res_map.len());

	#[allow(deprecated)] // JAVA: new RootNode(JadxArgs) is @Deprecated, used as-is
	let mut root: RootNode = RootNode::new_jadx_args(JadxArgs::new()); // not really needed
	let zip_reader: ZipReader = ZipReader::new();
	REWRITES_COUNT.store(0, Ordering::Relaxed);
	for res_file in input_res_files.iter() {
		let mut res_table_parser: ResTableBinaryParser = ResTableBinaryParser::new_root_node_boolean(&root, true);
		if file_name_string(res_file).ends_with(&JStr::from(".jar")) {
			// Load resources.arsc from android.jar
			// JAVA: try (ZipContent zip = zipReader.open(resFile.toFile())) { ... }
			let mut zip = zip_reader.open(&File::from_path(res_file.as_path()))?;
			let body: JResult<bool> = java_try(|| {
				let entry = zip.search_entry(&JStr::from("resources.arsc"));
				let Some(entry) = entry else {
					tracing::error!("Failed to load \"resources.arsc\" from {}", res_file.display());
					// JAVA: continue; (after the try-with-resources closes `zip`)
					return Ok(true);
				};
				// JAVA: try (InputStream inputStream = entry.getInputStream()) { resTableParser.decode(inputStream); }
				let mut input_stream: Box<dyn InputStream> = entry.get().get_input_stream();
				let decoded: JResult<()> = res_table_parser.decode(&mut root, input_stream.as_mut());
				let closed: JResult<()> = input_stream.close();
				decoded?;
				closed?;
				Ok(false)
			});
			let closed: JResult<()> = zip.close();
			let skip: bool = body?;
			closed?;
			if skip {
				continue;
			}
		} else {
			// Load resources.arsc from extracted file
			// JAVA: try (InputStream inputStream = Files.newInputStream(resFile)) { resTableParser.decode(inputStream); }
			// DIVERGENCE: `Files.newInputStream` throws NoSuchFileException / AccessDeniedException
			// (path as message); `FileInputStream` throws FileNotFoundException("<path> (<reason>)").
			// Both are IOExceptions that propagate out of `main` unchanged.
			let mut input_stream = FileInputStream::new(&File::from_path(res_file.as_path()))?;
			let decoded: JResult<()> = res_table_parser.decode(&mut root, &mut input_stream);
			let closed: JResult<()> = InputStream::close(&mut input_stream);
			decoded?;
			closed?;
		}
		let single_res_map: HashMap<i32, JStr> =
			res_table_parser.get_res_storage().get_resources_names();
		merge_res_maps(&mut res_map, &single_res_map);
		tracing::info!(
			"{} entries count: {}, after merge: {}",
			res_file.file_name().expect("NPE: Path.getFileName()").to_string_lossy(),
			single_res_map.len(),
			res_map.len()
		);
	}
	tracing::info!("Output entries count: {}", res_map.len());
	tracing::info!("Total rewrites count: {}", REWRITES_COUNT.load(Ordering::Relaxed));
	text_res_map_file::write(&res_map_file, &res_map);
	// JAVA: resMapFile.toFile().length() — 0 if the file does not exist or on I/O error.
	let file_len: i64 = std::fs::metadata(&res_map_file).map(|m| m.len() as i64).unwrap_or(0);
	tracing::info!("Result file size: {} B", file_len);
	tracing::info!("done");
	Ok(())
}

/// Java `p.getFileName().toString()`; `getFileName()` is null for a root path (NPE).
fn file_name_string(p: &Path) -> JStr {
	JStr::from(p.file_name().expect("NPE: Path.getFileName()").to_string_lossy().as_ref())
}

/// Java `private static List<Path> filterAndSort(List<Path> inputPaths)`.
fn filter_and_sort(input_paths: &[PathBuf]) -> JList<PathBuf> {
	let mut list: Vec<PathBuf> = input_paths
		.iter()
		.filter(|p| {
			let file_name = file_name_string(p);
			file_name.ends_with(&JStr::from(".arsc")) || file_name.ends_with(&JStr::from(".jar"))
		})
		.cloned()
		.collect();
	// JAVA: .sorted() — natural order of UnixPath: byte-wise comparison of the path string (not
	// Rust's component-wise `PathBuf` order). Stable sort.
	list.sort_by(|a, b| a.as_os_str().as_encoded_bytes().cmp(b.as_os_str().as_encoded_bytes()));
	let mut result: JList<PathBuf> = JList::with_capacity(list.len());
	for p in list {
		result.add(p);
	}
	result
}

/// Java `private static void mergeResMaps(Map<Integer, String> mainResMap, Map<Integer, String> newResMap)`.
fn merge_res_maps(main_res_map: &mut HashMap<i32, JStr>, new_res_map: &HashMap<i32, JStr>) {
	for (id, name) in new_res_map.iter() {
		let id: i32 = *id;
		let prev_name: Option<JStr> = main_res_map.insert(id, name.clone());
		if let Some(prev_name) = prev_name {
			if *name != prev_name {
				tracing::debug!(
					"Rewrite id: {} from: '{}' to: '{}'",
					int_to_hex_string(id),
					prev_name.to_string_lossy(),
					name.to_string_lossy()
				);
				REWRITES_COUNT.fetch_add(1, Ordering::Relaxed);
			}
		}
	}
}
