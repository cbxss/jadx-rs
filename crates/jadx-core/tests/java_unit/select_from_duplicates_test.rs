//! Port of jadx-core/src/test/java/jadx/core/dex/nodes/utils/SelectFromDuplicatesTest.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::core::dex::info::class_info;
use jadx_core::core::dex::nodes::class_node::{add_synthetic_class_root_node_class_info_int, ClassNode};
use jadx_core::core::dex::nodes::utils::select_from_duplicates;
use jadx_core::ir::ClassId;
use jadx_core::java::file::File;
use jadx_core::java::lang::System;
use jadx_core::java::list::JList;
use jadx_core::java::util::Random;
use jadx_core::java::JStr;
use jadx_java::shared::Shared;

/// Java `TestUtils.getFileForSample(name)`: resource copied into tests/resources (same path).
fn get_file_for_sample(name: &str) -> File {
	let path = format!("{}/tests/resources/{}", env!("CARGO_MANIFEST_DIR"), name);
	File::new(&JStr::from(path.as_str()))
}

/// Java `@BeforeEach init()`; the returned decompiler owns `root`.
fn init() -> Shared<JadxDecompiler> {
	jadx_dex_input::register_services();
	let mut args = JadxArgs::new();
	args.add_input_file(get_file_for_sample("test-samples/hello.dex"));
	let decompiler = JadxDecompiler::new_jadx_args(args);
	decompiler.get().load();
	decompiler
}

/// Java: jadx.core.dex.nodes.utils.SelectFromDuplicatesTest#testSelectBySource
#[test]
fn test_select_by_source() {
	let _serial = crate::decompiler_test_lock();
	let decompiler = init();
	select_by_sources(&decompiler, 0, false, &["classes.dex", "classes2.dex"]);
	select_by_sources(&decompiler, 2, false, &["classes10.dex", "classes20.dex", "classes2.dex"]);
}

/// Java: jadx.core.dex.nodes.utils.SelectFromDuplicatesTest#testSelectBySourceShuffled
/// (`@RepeatedTest(10)`: each repetition gets a fresh `@BeforeEach` root)
#[test]
fn test_select_by_source_shuffled() {
	let _serial = crate::decompiler_test_lock();
	for _repetition in 0..10 {
		let decompiler = init();
		select_first_by_shuffle_sources(&decompiler, &["classes.dex", "classes2.dex", "classes4.dex"]);
		select_first_by_shuffle_sources(&decompiler, &["classes2.dex", "classes10.dex", "classes20.dex"]);
		select_first_by_shuffle_sources(
			&decompiler,
			&["classes10.dex", "classes1.dex", "classes01.dex", "classes000.dex", "classes02.dex"],
		);
	}
}

fn select_first_by_shuffle_sources(decompiler: &Shared<JadxDecompiler>, sources: &[&str]) {
	select_by_sources(decompiler, 0, true, sources);
}

fn select_by_sources(decompiler: &Shared<JadxDecompiler>, selected_pos: usize, shuffle: bool, sources: &[&str]) {
	let mut dec = decompiler.get();
	let root = dec.get_root_mut();
	let mut cls_list: JList<ClassId> = JList::new();
	for src in sources {
		cls_list.add(build_class_node_by_source(root, src));
	}
	let expected = cls_list[selected_pos];
	if shuffle {
		// Java `Collections.shuffle(list, rnd)`
		let mut rnd = Random::new(System::current_time_millis().wrapping_add(System::nano_time()));
		let mut v: Vec<ClassId> = cls_list.iter().copied().collect();
		let mut i = v.len();
		while i > 1 {
			let j = rnd.next_int_bound(i as i32) as usize;
			v.swap(i - 1, j);
			i -= 1;
		}
		cls_list = JList::from(v);
	}
	let selected_cls = select_from_duplicates::process(root, &cls_list);
	let names = |c: ClassId| ClassNode::get_input_file_name(root, c).map(|s| s.to_string());
	assert_eq!(
		selected_cls,
		Some(expected),
		"Expect {:?} ({:?}), but got {:?} ({:?}) from list: {:?}",
		expected,
		names(expected),
		selected_cls,
		selected_cls.map(names),
		cls_list.iter().map(|&c| names(c)).collect::<Vec<_>>()
	);
}

fn build_class_node_by_source(root: &mut jadx_core::core::dex::nodes::root_node::RootNode, cls_source: &str) -> ClassId {
	let cls_info = class_info::from_name(root, &JStr::from(format!("ClassFromSource:{}", cls_source).as_str()));
	let cls = add_synthetic_class_root_node_class_info_int(root, cls_info, 0);
	ClassNode::set_input_file_name(root, cls, JStr::from(cls_source));
	cls
}
