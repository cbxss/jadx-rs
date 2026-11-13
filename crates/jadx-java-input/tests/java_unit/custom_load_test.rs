//! Port of jadx-plugins/jadx-java-input/src/test/java/jadx/plugins/input/java/CustomLoadTest.java

use std::path::PathBuf;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::java_class::JavaClass;
use jadx_core::api::java_node::JavaNode;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_java::java::file::files;
use jadx_java::java::io::{File, FileInputStream};
use jadx_java::java::{JList, JStr};
use jadx_java::shared::Shared;
use jadx_java_input::plugins::input::java::java_class_reader::JavaClassReader;
use jadx_java_input::plugins::input::java::java_input_plugin::JavaInputPlugin;

/// `@BeforeEach init()` / `@AfterEach close()`: the decompiler is closed on drop.
struct CustomLoadTest {
	jadx: Shared<JadxDecompiler>,
}

impl CustomLoadTest {
	fn init() -> CustomLoadTest {
		CustomLoadTest { jadx: JadxDecompiler::new_jadx_args(JadxArgs::new()) }
	}

	/// Java `public void loadDecompiler(ICodeLoader codeLoader)`: an exception fails the test
	/// (here: a panic).
	fn load_decompiler(&self, code_loader: Shared<dyn ICodeLoader>) {
		let mut jadx = self.jadx.get();
		jadx.add_custom_code_loader(code_loader);
		jadx.load();
	}

	/// Java `public Path getSample(String name)`: `ClassLoader.getSystemResource("samples/" + name)`
	/// over `src/test/resources`, here `tests/resources`.
	fn get_sample(&self, name: &str) -> PathBuf {
		let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources/samples").join(name);
		assert!(path.exists(), "Failed to load sample: {}", path.display());
		path
	}

	fn names(&self, classes: &[JavaClass]) -> Vec<String> {
		let jadx = self.jadx.get_ref();
		let root = jadx.get_root();
		classes.iter().map(|c| c.get_name(root).expect("class name").to_string()).collect()
	}

	fn code(&self, cls: &JavaClass) -> String {
		let mut jadx = self.jadx.get();
		cls.get_code(jadx.get_root_mut()).to_string()
	}

	fn classes_with_inners(&self) -> JList<JavaClass> {
		self.jadx.get().get_classes_with_inners()
	}
}

impl Drop for CustomLoadTest {
	fn drop(&mut self) {
		self.jadx.get().close();
	}
}

/// assertj `satisfiesOnlyOnce(cls -> assertThat(cls.getName()).isEqualTo(name))`.
fn assert_name_only_once(names: &[String], name: &str) {
	assert_eq!(names.iter().filter(|n| n.as_str() == name).count(), 1, "{:?} must contain {} exactly once", names, name);
}

fn file_input_stream(path: &PathBuf) -> FileInputStream {
	FileInputStream::new(&File::new(&JStr::from(path.to_str().expect("utf-8 path")))).expect("newInputStream")
}

/// Java: CustomLoadTest#loadFiles
#[test]
fn load_files() {
	let _serial = crate::decompiler_test_lock();
	let t = CustomLoadTest::init();
	let files: Vec<PathBuf> =
		["HelloWorld.class", "HelloWorld$HelloInner.class"].iter().map(|n| t.get_sample(n)).collect();
	let load_result = JavaInputPlugin::load_class_files_list(&files);
	t.load_decompiler(load_result);
	let classes = t.classes_with_inners();
	assert_eq!(classes.len(), 2);
	let names = t.names(&classes);
	assert_name_only_once(&names, "HelloWorld");
	assert_name_only_once(&names, "HelloInner");
}

/// Java: CustomLoadTest#loadFromInputStream
#[test]
fn load_from_input_stream() {
	let _serial = crate::decompiler_test_lock();
	let t = CustomLoadTest::init();
	let file_name = "HelloWorld$HelloInner.class";
	let mut in_ = file_input_stream(&t.get_sample(file_name));
	let load_result = JavaInputPlugin::load_from_input_stream(&mut in_, &JStr::from(file_name));
	t.load_decompiler(load_result);
	let classes = t.classes_with_inners();
	assert_eq!(classes.len(), 1);
	let names = t.names(&classes);
	assert_name_only_once(&names, "HelloWorld$HelloInner");

	println!("{}", t.code(&t.classes_with_inners()[0]));
}

/// Java: CustomLoadTest#loadSingleClass
#[test]
fn load_single_class() {
	let _serial = crate::decompiler_test_lock();
	let t = CustomLoadTest::init();
	let file_name = "HelloWorld.class";
	let content = files::read_all_bytes(&t.get_sample(file_name)).expect("readAllBytes");
	let load_result = JavaInputPlugin::load_single_class(content.into_boxed_slice(), &JStr::from(file_name));
	t.load_decompiler(load_result);
	let classes = t.classes_with_inners();
	assert_eq!(classes.len(), 1);
	let names = t.names(&classes);
	assert_name_only_once(&names, "HelloWorld");

	println!("{}", t.code(&t.classes_with_inners()[0]));
}

/// Java: CustomLoadTest#load
#[test]
fn load() {
	let _serial = crate::decompiler_test_lock();
	let t = CustomLoadTest::init();
	let load_result = JavaInputPlugin::load(|loader| {
		let mut inputs: JList<JavaClassReader> = JList::with_capacity(2);
		// JAVA: `catch (Exception e) { fail(e); }` -> a failure panics.
		let hello = "HelloWorld.class";
		let content = files::read_all_bytes(&t.get_sample(hello)).unwrap_or_else(|e| panic!("{}", e));
		inputs.add(loader.load_class(content.into_boxed_slice(), &JStr::from(hello)));

		let hello_inner = "HelloWorld$HelloInner.class";
		let mut in_ = file_input_stream(&t.get_sample(hello_inner));
		let loaded = loader.load_input_stream(&mut in_, &JStr::from(hello_inner)).unwrap_or_else(|e| panic!("{}", e));
		for r in loaded.into_items() {
			inputs.add(r);
		}
		inputs
	});
	t.load_decompiler(load_result);

	let classes = t.classes_with_inners();
	assert_eq!(classes.len(), 2);
	let names = t.names(&classes);
	assert_name_only_once(&names, "HelloWorld");
	// satisfiesOnlyOnce(cls -> { name == "HelloInner"; getCode().isEmpty() })
	let matching: Vec<&JavaClass> = classes
		.iter()
		.zip(names.iter())
		.filter(|(c, n)| n.as_str() == "HelloInner" && t.code(c).is_empty()) // no code for moved inner class
		.map(|(c, _)| c)
		.collect();
	assert_eq!(matching.len(), 1, "exactly one HelloInner with empty code");

	let top: Vec<JavaClass> = t.jadx.get().get_classes().to_vec();
	assert_eq!(top.len(), 1);
	assert_name_only_once(&t.names(&top), "HelloWorld");
	// satisfiesOnlyOnce(cls -> assertThat(cls.getInnerClasses()).hasSize(1).satisfiesOnlyOnce(inner -> name == "HelloInner"))
	let satisfying = top
		.iter()
		.filter(|cls| {
			let inners: Vec<JavaClass> = {
				let mut jadx = t.jadx.get();
				let list = cls.get_inner_classes(jadx.get_root_mut());
				let v = list.get_ref().iter().cloned().collect();
				v
			};
			inners.len() == 1 && t.names(&inners).iter().filter(|n| n.as_str() == "HelloInner").count() == 1
		})
		.count();
	assert_eq!(satisfying, 1);

	for cls in t.classes_with_inners().iter() {
		println!("{}", t.code(cls));
	}
}
