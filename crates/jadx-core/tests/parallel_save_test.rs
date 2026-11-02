//! Not a Java test (PORTING.md resolved question 20j): saving resources with the `-j N > 1`
//! output writer must leave exactly the `-j 1` output tree, including the `RES_TABLE` abort when
//! a sub-file needs a directory where an earlier resource wrote a file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::impl_::simple_code_info::SimpleCodeInfo;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::resource_file::create_resource_file_jadx_decompiler_string_resource_type;
use jadx_core::api::resource_type::ResourceType;
use jadx_core::api::utils::tasks::i_task_executor::ITaskExecutor;
use jadx_core::core::utils::tasks::task_executor::TaskExecutor;
use jadx_core::core::xmlgen::res_container::{self, ResContainer};
use jadx_core::core::xmlgen::resources_saver::ResourcesSaver;
use jadx_core::ir::Shared;
use jadx_core::java::io::File;
use jadx_core::java::JList;
use jadx_core::java::JStr;

const MIB: usize = 1 << 20;

fn text(s: &str) -> Shared<dyn ICodeInfo> {
	Shared::new(SimpleCodeInfo::new(JStr::from(s))).upcast(|a| a as _)
}

fn data(name: &str, len: usize, fill: i8) -> ResContainer {
	res_container::decoded_data(JStr::from(name), vec![fill; len].into_boxed_slice())
}

/// One `ResourcesSaver` task per container list, run by a `TaskExecutor` with `threads` threads.
fn save_all(out_dir: &Path, threads: i32, make: &dyn Fn() -> Vec<ResContainer>) {
	let decompiler = JadxDecompiler::new();
	let out = File::new(&JStr::from(out_dir.to_str().unwrap()));
	let mut tasks: Vec<Box<dyn FnOnce()>> = Vec::new();
	for (i, rc) in make().into_iter().enumerate() {
		let d = decompiler.get_ref();
		let res_file = create_resource_file_jadx_decompiler_string_resource_type(
			&decompiler,
			&d.get_args(),
			JStr::from(format!("res{}.arsc", i).as_str()),
			ResourceType::ARSC,
		)
		.expect("valid entry name");
		let saver = ResourcesSaver::new(&d, out.clone(), res_file);
		tasks.push(Box::new(move || saver.run_with_content(rc)));
	}
	let mut executor = TaskExecutor::new();
	executor.set_threads_count(threads);
	executor.add_parallel_tasks(tasks);
	executor.execute();
	executor.await_termination();
}

/// relative path -> None for a directory, Some(bytes) for a file.
fn tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
	fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
		for entry in std::fs::read_dir(dir).unwrap() {
			let path = entry.unwrap().path();
			let rel = path.strip_prefix(root).unwrap().to_path_buf();
			if path.is_dir() {
				out.insert(rel, None);
				walk(root, &path, out);
			} else {
				out.insert(rel, Some(std::fs::read(&path).unwrap()));
			}
		}
	}
	let mut out = BTreeMap::new();
	walk(root, root, &mut out);
	out
}

fn temp_dir(name: &str) -> PathBuf {
	let dir = std::env::temp_dir().join(format!("jadx-parallel-save-{}-{}", name, std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	dir
}

/// Run at `-j 1` and `-j 4` (after `setup` on each fresh dir) and compare the trees.
fn compare(name: &str, setup: &dyn Fn(&Path), make: &dyn Fn() -> Vec<ResContainer>) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
	let serial = temp_dir(&format!("{}-j1", name));
	let parallel = temp_dir(&format!("{}-j4", name));
	setup(&serial);
	setup(&parallel);
	save_all(&serial, 1, make);
	save_all(&parallel, 4, make);
	let t1 = tree(&serial);
	let t4 = tree(&parallel);
	assert_eq!(t1.keys().collect::<Vec<_>>(), t4.keys().collect::<Vec<_>>(), "{}: file names differ", name);
	assert!(t1 == t4, "{}: file kinds or contents differ", name);
	let _ = std::fs::remove_dir_all(&serial);
	let _ = std::fs::remove_dir_all(&parallel);
	t1
}

fn table(sub_files: Vec<ResContainer>) -> ResContainer {
	res_container::resource_table(JStr::from("resources.arsc"), JList::from(sub_files), text("<resources/>"))
}

fn other_resource() -> ResContainer {
	res_container::text_resource(JStr::from("res/xml/other.xml"), text("<other/>"))
}

#[test]
fn file_dir_collision_aborts_res_table() {
	let t = compare("collision", &|_| {}, &|| {
		vec![
			table(vec![data("res/raw/a", 3, 1), data("res/raw/a/b", 3, 2), data("res/raw/c", 3, 3)]),
			other_resource(),
		]
	});
	assert!(t.get(Path::new("res/raw/a")).is_some_and(|f| f.is_some()));
	assert!(!t.contains_key(Path::new("res/raw/a/b")));
	assert!(!t.contains_key(Path::new("res/raw/c")));
	assert!(t.contains_key(Path::new("res/xml/other.xml")));
}

#[test]
fn failing_public_xml_skips_sub_files() {
	let t = compare(
		"public-xml",
		&|dir| {
			std::fs::create_dir_all(dir.join("res")).unwrap();
			std::fs::write(dir.join("res/values"), b"blocker").unwrap();
		},
		&|| vec![table(vec![data("res/raw/a", 3, 1)]), other_resource()],
	);
	assert_eq!(t.get(Path::new("res/values")), Some(&Some(b"blocker".to_vec())));
	assert!(!t.contains_key(Path::new("res/raw")));
	assert!(t.contains_key(Path::new("res/xml/other.xml")));
}

#[test]
fn collision_after_queue_padded_past_bound() {
	let t = compare("padded", &|_| {}, &|| {
		vec![
			table(vec![
				data("res/raw/p1", 6 * MIB, 1),
				data("res/raw/p2", 6 * MIB, 2),
				data("res/raw/p3", 6 * MIB, 3),
				data("res/raw/big", 20 * MIB, 4),
				data("res/raw/a", 3, 5),
				data("res/raw/a/b", 3, 6),
				data("res/raw/c", 3, 7),
			]),
			other_resource(),
		]
	});
	assert!(t.contains_key(Path::new("res/raw/big")));
	assert!(!t.contains_key(Path::new("res/raw/a/b")));
	assert!(!t.contains_key(Path::new("res/raw/c")));
}
