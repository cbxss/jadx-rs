//! Port of jadx-plugins/jadx-dex-input/src/test/java/jadx/plugins/input/dex/DexInputPluginTest.java
//!
//! `loadTestSmali` uses `SmaliTestUtils.compileSmaliFromResource` (smali assembler, a JVM library
//! the port does not have). The input is the DEX assembled from `samples/test.smali` by
//! `com.android.tools.smali.smali.Smali.assemble` 3.0.9 (same call and default `SmaliOptions` as
//! `SmaliTestUtils.compileSmali`), checked in as `tests/resources/samples/test.smali.dex`.

use std::path::PathBuf;
use std::time::Instant;

use jadx_dex_input::plugins::input::dex::dex_input_plugin::DexInputPlugin;
use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::access_flags_scope::AccessFlagsScope;
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_seq_consumer::ISeqConsumer;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::shared::Shared;

/// `ClassLoader.getSystemResource(res)` over `src/test/resources`.
fn resource(res: &str) -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources").join(res)
}

/// `System.out::println` for fields: `DexFieldData.toString()`.
struct PrintFields;

impl ISeqConsumer<Shared<dyn IFieldData>> for PrintFields {
	fn accept(&mut self, fld: Shared<dyn IFieldData>) {
		let f = fld.get_ref();
		println!("{}->{}:{}", f.get_parent_class_type(), f.get_name(), f.get_type());
	}
}

struct PrintMethods;

impl ISeqConsumer<Shared<dyn IMethodData>> for PrintMethods {
	fn accept(&mut self, mth: Shared<dyn IMethodData>) {
		println!("---");
		// DexMethodData.toString() -> getMethodRef().toString()
		let mth_ref = mth.get_ref().get_method_ref();
		println!("{}", mth_ref.get_ref().to_jstring());
		let code_reader = mth.get_ref().get_code_reader();
		if let Some(code_reader) = code_reader {
			code_reader.get().visit_instructions(&mut |insn: &mut dyn InsnData| {
				insn.decode();
				// DexInsnData.toString()
				println!("{}", insn.to_jstring());
			});
		}
		println!("---");
		println!("{}", mth.get_ref().disassemble_method());
		println!("---");
	}
}

fn process_file(sample: PathBuf) {
	println!("Input file: {}", std::path::absolute(&sample).unwrap().display());
	let start = Instant::now();
	let files = vec![sample];
	let result = DexInputPlugin::new().get_ref().load_files_list(&files);
	let mut count = 0;
	result.get().visit_classes(&mut |cls: Shared<dyn IClassData>| {
		let cls = cls.get_ref();
		println!();
		println!("Class: {}", cls.get_type());
		println!("AccessFlags: {}", access_flags::format(cls.get_access_flags(), AccessFlagsScope::CLASS));
		println!("SuperType: {:?}", cls.get_super_type().map(|s| s.to_string()));
		println!("Interfaces: {:?}", cls.get_interfaces_types().iter().map(|s| s.to_string()).collect::<Vec<_>>());
		println!(
			"Attributes: {:?}",
			cls.get_attributes().iter().map(|a| a.get_ref().to_attr_string().to_string()).collect::<Vec<_>>()
		);
		count += 1;

		cls.visit_fields_and_methods(&mut PrintFields, &mut PrintMethods);
		println!("----");
		println!("{}", cls.get_disassembled_code());
		println!("----");
	});
	assert!(count > 0, "expected count > 0, was {count}");
	result.get().close().unwrap();
	println!("Time: {}ms", start.elapsed().as_millis());
}

/// Java: DexInputPluginTest#loadSampleApk
#[test]
fn load_sample_apk() {
	process_file(resource("samples/app-with-fake-dex.apk"));
}

/// Java: DexInputPluginTest#loadHelloWorld
#[test]
fn load_hello_world() {
	process_file(resource("samples/hello.dex"));
}

/// Java: DexInputPluginTest#loadTestSmali
#[test]
fn load_test_smali() {
	process_file(resource("samples/test.smali.dex"));
}
