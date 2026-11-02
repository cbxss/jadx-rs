//! Port of jadx-plugins/jadx-rename-mappings/src/test/java/jadx/plugins/mappings/TestInnerClassRename.java
//!
//! Java loads `base.smali` and `inner.smali` through jadx-smali-input (not ported). The input here
//! is the DEX assembled from those two files by `com.android.tools.smali.smali.Main assemble` 3.0.9,
//! checked in as `tests/resources/inner-cls-rename/inner-cls-rename.dex`.

use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::java_class::JavaClass;
use jadx_core::api::java_node::JavaNode;
use jadx_java::java::file::File;
use jadx_java::java::JStr;

use crate::base_rename_mappings_test::BaseRenameMappingsTest;

/// Java: TestInnerClassRename#test
#[test]
fn test() {
	let mut t = BaseRenameMappingsTest::set_up("inner-cls-rename");
	t.test_res_dir = "inner-cls-rename".to_string();
	let dex = t.load_resource_file("inner-cls-rename.dex");
	t.jadx_args.get_input_files_mut().add(File::new(&JStr::from(dex.to_str().unwrap())));
	let mapping = t.load_resource_file("enigma.mapping");
	t.jadx_args.set_user_renames_mappings_path(Some(mapping));
	let args = std::mem::replace(&mut t.jadx_args, jadx_core::api::jadx_args::JadxArgs::new());
	let jadx = JadxDecompiler::new_jadx_args(args);
	{
		let mut d = jadx.get();
		d.load();
		let classes: Vec<JavaClass> = d.get_classes().to_vec();
		let root = d.get_root_mut();
		t.print_classes_code(root, &classes);
		assert_eq!(classes.len(), 1);
		let base_cls = &classes[0];
		assert_eq!(base_cls.get_name(root).map(|s| s.to_string()).as_deref(), Some("BaseCls"));
		let inner_classes = base_cls.get_inner_classes(root);
		let inner_classes: Vec<JavaClass> = inner_classes.get_ref().iter().cloned().collect();
		assert_eq!(inner_classes.len(), 1);
		assert_eq!(inner_classes[0].get_name(root).map(|s| s.to_string()).as_deref(), Some("RenamedInner"));
		let code = base_cls.get_code(root).to_string();
		assert!(code.contains("class RenamedInner {"), "code:\n{code}");
	}
	jadx.get().close();
}
