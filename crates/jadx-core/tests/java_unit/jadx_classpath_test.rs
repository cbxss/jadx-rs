//! Port of jadx-core/src/test/java/jadx/tests/functional/JadxClasspathTest.java

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::instructions::args::arg_type::{is_cast_needed, object, OBJECT, STRING};
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::java::JStr;

const JAVA_LANG_EXCEPTION: &str = "java.lang.Exception";
const JAVA_LANG_THROWABLE: &str = "java.lang.Throwable";

/// Java `@BeforeEach initClsp()` (`clsp` is reached via `root.get_clsp()`).
#[allow(deprecated)]
fn init_clsp() -> RootNode {
	let mut root = RootNode::new_jadx_args(JadxArgs::new());
	root.load_classes(&[]);
	root.init_class_path();
	root
}

/// Java: jadx.tests.functional.JadxClasspathTest#test
#[test]
fn test() {
	let root = init_clsp();
	let clsp = root.get_clsp();
	let exc = JStr::from(JAVA_LANG_EXCEPTION);
	let thr = JStr::from(JAVA_LANG_THROWABLE);
	let obj_exc = object(&exc);
	let obj_thr = object(&thr);

	assert!(clsp.is_implements(&exc, &thr));
	assert!(!clsp.is_implements(&thr, &exc));

	assert!(!is_cast_needed(&root, &obj_exc, &obj_thr));
	assert!(is_cast_needed(&root, &obj_thr, &obj_exc));

	assert!(is_cast_needed(&root, &OBJECT, &STRING));
}
